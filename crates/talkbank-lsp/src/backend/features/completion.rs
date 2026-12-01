//! Completion candidates for speakers, headers, dependent tiers, annotations, and postcodes.
//!
//! Triggered by `*` (speaker codes from `@Participants`), `%` (standard
//! dependent-tier prefixes like `%mor:`, `%gra:`, `%pho:`, etc.), `+`
//! (postcodes from the CST), `@` (header names), and `[` (bracket
//! annotations like `[//]`, `[/]`, `[: ...]`, etc.).
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use talkbank_parser::node_types::{
    ACT_TIER_PREFIX, ADD_TIER_PREFIX, ALT_TIER_PREFIX, COD_TIER_PREFIX, COH_TIER_PREFIX,
    COM_TIER_PREFIX, DEF_TIER_PREFIX, ENG_TIER_PREFIX, ERR_TIER_PREFIX, EXP_TIER_PREFIX,
    FAC_TIER_PREFIX, FLO_TIER_PREFIX, GLS_TIER_PREFIX, GPX_TIER_PREFIX, GRA_TIER_PREFIX,
    INT_TIER_PREFIX, MAIN_TIER, MOD_TIER_PREFIX, MOR_TIER_PREFIX, ORT_TIER_PREFIX, PAR_TIER_PREFIX,
    PHO_TIER_PREFIX, POSTCODE, SIN_TIER_PREFIX, SIT_TIER_PREFIX, SPA_TIER_PREFIX, SPEAKER,
    TIM_TIER_PREFIX, WOR_TIER_PREFIX, X_TIER_PREFIX,
};
use tower_lsp::lsp_types::*;
use tree_sitter::Node;

use crate::backend::diagnostics::SyntaxAnalysis;
use crate::backend::utils;

mod candidates;
mod headers;
use candidates::{ANNOTATIONS, complete_bracket_annotation, complete_postcode, complete_tier_type};
use headers::complete_header;

/// Compute completion candidates from CST context at cursor position.
pub(crate) fn completion(
    syntax: &SyntaxAnalysis<'_>,
    position: Position,
) -> Option<CompletionResponse> {
    let chat_file = syntax.file();
    let tree = syntax.root_node();
    let document = syntax.source();
    let index = syntax.line_index();
    let cursor = index.line_cursor(position)?;
    let offset = cursor.offset();
    let line_start = cursor.start();
    let line_prefix = cursor.prefix();

    if line_prefix.starts_with('@')
        && let Some(site) = header_completion_site(tree, &index, cursor)
    {
        return Some(CompletionResponse::Array(complete_header(site)));
    }

    if let Some(site) = PrefixCompletionSite::draft(cursor) {
        let completions = if line_prefix.starts_with('*') {
            complete_speaker_code(&chat_file, site)
        } else if line_prefix.starts_with('%') {
            let items = complete_tier_type(site);
            if items.is_empty() { None } else { Some(items) }
        } else {
            None
        };
        if let Some(items) = completions {
            return Some(CompletionResponse::Array(items));
        }
    }

    let root = tree;
    let node = root.descendant_for_byte_range(offset, offset)?;

    // A recognized postcode is more specific than the unfinished-bracket
    // trigger. Replace its complete CST extent, not an editor-guessed word.
    if let Some(postcode) = find_ancestor_kind(node, POSTCODE) {
        return Some(CompletionResponse::Array(complete_postcode(node_range(
            postcode, &index,
        ))));
    }

    if let Some(relative_start) = line_prefix.rfind('[') {
        let start = line_start + relative_start;
        let draft = &document[start..offset];
        if ANNOTATIONS.iter().any(|(code, _)| code.starts_with(draft))
            && let Some(opening) = root.descendant_for_byte_range(start, start + 1)
            && find_ancestor_kind(opening, MAIN_TIER).is_some()
            && !has_complete_extent(opening, start, offset)
        {
            let range = Range::new(
                index.offset_to_position(start),
                index.offset_to_position(offset),
            );
            return Some(CompletionResponse::Array(complete_bracket_annotation(
                range,
            )));
        }
    }

    if let Some(speaker) = find_ancestor_kind(node, SPEAKER)
        && let Some(completions) = complete_speaker_code(
            &chat_file,
            PrefixCompletionSite::Token(node_range(speaker, &index)),
        )
    {
        return Some(CompletionResponse::Array(completions));
    }

    if let Some(prefix) = tier_prefix_node(node) {
        return Some(CompletionResponse::Array(complete_tier_type(
            PrefixCompletionSite::Token(node_range(prefix, &index)),
        )));
    }

    None
}

/// Recognized tokens retain their surrounding delimiters. A whole-line draft
/// instead receives a complete prefix, admitted by matching the offered text.
enum PrefixCompletionSite<'a> {
    Token(Range),
    Draft { range: Range, prefix: &'a str },
}

impl<'a> PrefixCompletionSite<'a> {
    fn draft(cursor: utils::LineCursor<'a>) -> Option<Self> {
        let line = cursor.complete()?;
        Some(Self::Draft {
            range: line.range(),
            prefix: line.text(),
        })
    }

    fn edit(&self, token: &str, draft: &str) -> Option<CompletionTextEdit> {
        let (range, text) = match self {
            Self::Token(range) => (*range, token),
            Self::Draft { range, prefix } if draft.starts_with(prefix) => (*range, draft),
            Self::Draft { .. } => return None,
        };
        Some(CompletionTextEdit::Edit(TextEdit {
            range,
            new_text: text.to_owned(),
        }))
    }
}

/// Headers with fields preserve them; fieldless names and drafts insert the
/// full offered template. Neither capability grants permission to edit a value.
#[derive(Clone, Copy)]
enum HeaderCompletionSite {
    Name(Range),
    Draft(Range),
}

fn header_name(template: &str) -> &str {
    template.trim_end_matches([':', '\t', ' '])
}

fn header_completion_site(
    tree: Node<'_>,
    index: &utils::LineIndex<'_>,
    cursor: utils::LineCursor<'_>,
) -> Option<HeaderCompletionSite> {
    let document = index.source();
    let line_start = cursor.start();
    let offset = cursor.offset();
    let token = tree.descendant_for_byte_range(line_start, line_start + 1)?;
    if token.start_byte() == line_start
        && token.child_count() == 0
        && !token.has_error()
        && !token.is_missing()
        && offset <= token.end_byte()
        && let Ok(text) = token.utf8_text(document.as_bytes())
        && headers::matches_name(text)
    {
        let has_fields = token.parent().is_some_and(|header| {
            let mut cursor = header.walk();
            header
                .named_children(&mut cursor)
                .any(|child| child.kind() == talkbank_parser::node_types::HEADER_SEP)
        });
        let range = node_range(token, index);
        return Some(if has_fields {
            HeaderCompletionSite::Name(range)
        } else {
            HeaderCompletionSite::Draft(range)
        });
    }

    // Only a complete unfinished line that matches an offered template is a
    // draft. This is completion-prefix matching, not CHAT header parsing.
    let line = cursor.complete()?;
    if !headers::matches_prefix(line.text()) {
        return None;
    }
    Some(HeaderCompletionSite::Draft(line.range()))
}

/// Do not treat a recognized complete construct as an unfinished prefix.
fn has_complete_extent(mut node: Node<'_>, start: usize, offset: usize) -> bool {
    while node.start_byte() == start {
        if !node.has_error() && node.end_byte() > offset {
            return true;
        }
        let Some(parent) = node.parent() else { break };
        node = parent;
    }
    false
}

/// Complete speaker codes after `*`
fn complete_speaker_code(
    chat_file: &(impl talkbank_model::model::ReadChatFile + ?Sized),
    site: PrefixCompletionSite<'_>,
) -> Option<Vec<CompletionItem>> {
    // Declaration evidence owns roles and identities. ID-only completion is
    // available when no declaration exists, never as recovery for a rejected
    // or competing declaration.
    let speaker_codes: Vec<_> = match chat_file.participant_declaration() {
        Ok(entries) => entries
            .iter()
            .map(|entry| {
                (
                    entry.speaker_code.as_str(),
                    entry.role().map(|role| role.as_str()),
                )
            })
            .collect(),
        Err(talkbank_model::model::ParticipantDeclarationError::Absent) => {
            let mut seen = std::collections::HashSet::new();
            chat_file
                .id_headers()
                .filter_map(|id| {
                    let speaker = id
                        .speaker
                        .written()
                        .filter(|speaker| seen.insert(*speaker))?;
                    Some((
                        speaker.as_str(),
                        id.role.written().map(|role| role.as_str()),
                    ))
                })
                .collect()
        }
        Err(
            talkbank_model::model::ParticipantDeclarationError::Rejected
            | talkbank_model::model::ParticipantDeclarationError::Repeated,
        ) => return None,
    };

    let items: Vec<CompletionItem> = speaker_codes
        .into_iter()
        .filter_map(|(code, role)| {
            Some(CompletionItem {
                label: code.to_owned(),
                kind: Some(CompletionItemKind::CLASS),
                detail: role.map(str::to_owned),
                documentation: Some(Documentation::String(match role {
                    Some(role) => format!("Speaker: {} ({})", code, role),
                    None => format!("Speaker: {} (role missing)", code),
                })),
                text_edit: Some(site.edit(code, &format!("*{code}:\t"))?),
                ..Default::default()
            })
        })
        .collect();

    if items.is_empty() { None } else { Some(items) }
}

/// Retain the recognized prefix extent for replacement; its colon is separate.
fn tier_prefix_node(node: Node<'_>) -> Option<Node<'_>> {
    let mut current = Some(node);
    while let Some(node) = current {
        match node.kind() {
            ACT_TIER_PREFIX | ADD_TIER_PREFIX | ALT_TIER_PREFIX | COD_TIER_PREFIX
            | COH_TIER_PREFIX | COM_TIER_PREFIX | DEF_TIER_PREFIX | ENG_TIER_PREFIX
            | ERR_TIER_PREFIX | EXP_TIER_PREFIX | FAC_TIER_PREFIX | FLO_TIER_PREFIX
            | GLS_TIER_PREFIX | GPX_TIER_PREFIX | GRA_TIER_PREFIX | INT_TIER_PREFIX
            | MOD_TIER_PREFIX | MOR_TIER_PREFIX | ORT_TIER_PREFIX | PAR_TIER_PREFIX
            | PHO_TIER_PREFIX | SIN_TIER_PREFIX | SIT_TIER_PREFIX | SPA_TIER_PREFIX
            | TIM_TIER_PREFIX | WOR_TIER_PREFIX | X_TIER_PREFIX => return Some(node),
            _ => {}
        }
        current = node.parent();
    }
    None
}

/// Convert a recognized token's complete extent using the document's UTF-16 index.
fn node_range(node: Node<'_>, index: &utils::LineIndex<'_>) -> Range {
    Range::new(
        index.offset_to_position(node.start_byte()),
        index.offset_to_position(node.end_byte()),
    )
}

/// Walk parent chain until a node with the requested `kind` is found.
fn find_ancestor_kind<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut current = Some(node);
    while let Some(node) = current {
        if node.kind() == kind {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

#[cfg(test)]
mod catalog_tests;
#[cfg(test)]
mod participants_tests;
#[cfg(test)]
mod source_tests;
