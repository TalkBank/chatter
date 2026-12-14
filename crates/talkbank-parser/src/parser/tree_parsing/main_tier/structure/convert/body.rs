//! Tier-body extraction for `main_tier` conversion.
//!
//! Driven by the generated typed visitor: one `extract_tier_body` call yields the
//! optional `linkers`, the optional `langcode`, the required `contents`, and the
//! required `utterance_end` as typed slots. This UNIFIES what used to be a
//! separate body walk (linkers / langcode / contents) and a separate end re-walk
//! (terminator / postcodes / bullet) into a single pass over [`AdmittedTierBodyChildren`].
//! Each slot is matched EXHAUSTIVELY over [`ReadableSlot`] so recovery nodes are
//! handled explicitly rather than silently dropped, and the recovery diagnostics
//! ("Malformed language code", "Missing terminator in tier_body", the tier-body
//! "unexpected child" message) retain their codes and wording while their
//! contexts use the owning parse source. The `contents` internals are parsed
//! by `parse_main_tier_contents`, whose typed pass attaches marks and orders the
//! ending: the terminator, postcodes and terminal bullet are its items now.
//! `utterance_end` is only the newline, admitted by
//! [`super::ending::parse_utterance_end`].
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Language_Switching>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Terminators>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, ContentsNode, LangcodeNode, LinkersNode, Placement, Recovery, SourceBound,
    SourceMember, TierBodyNode, UtteranceEndNode,
};
use crate::parser::tree_parsing::parser_helpers::surface_displaced_node;
use crate::parser::typed_cst::{CstFailure, ReportedCstFailure, report_admission};

use super::super::super::content::{
    ContentsPlace, DisplacedStretches, Past, Place, SlotLayout, TierContents, keep_displaced,
};
use super::super::contents::parse_main_tier_contents;
use super::ending::parse_utterance_end;
use super::linkers::parse_linkers;
use super::{TierBodyData, report_missing_child};
use crate::parser::node_span::span_of;
use talkbank_model::UtteranceContent;
use tree_sitter::TreeCursor;

/// Lower the placed head, contents and ending. Every direct ERROR shares the
/// selected positions' source and can be kept at its existing model boundary.
pub(super) fn parse_tier_body<'tree>(
    typed: SourceBound<'tree, '_, TierBodyNode<'tree>>,
    mut displaced: DisplacedStretches,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierBodyData, ReportedCstFailure> {
    const RULE: &str = "tier_body";
    let source = typed.source();
    let view = crate::generated_views::tier_body::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let view = report_admission(view, typed.raw_node(), errors)?;
    let fields = view.body();
    let project = |member| match member {
        SourceMember::Present(member) => Some(member),
        SourceMember::Missing(_) | SourceMember::Absent => None,
    };
    let bound = || {
        let kind_fault = CstFailure::DeterministicRuleMismatch { rule: RULE };
        let linkers = project(fields.linkers())
            .map(|node| node.typed::<LinkersNode>().ok_or(kind_fault))
            .transpose()?;
        let langcode = fields
            .language_code()
            .and_then(|group| project(group.langcode()))
            .map(|node| node.typed::<LangcodeNode>().ok_or(kind_fault))
            .transpose()?;
        let contents = project(fields.content())
            .map(|node| node.typed::<ContentsNode>().ok_or(kind_fault))
            .transpose()?;
        let ending = project(fields.ending())
            .map(|node| node.typed::<UtteranceEndNode>().ok_or(kind_fault))
            .transpose()?;
        Ok::<_, CstFailure>((linkers, langcode, contents, ending))
    };
    let (linked, language, contents, ending_node) =
        report_admission(bound(), typed.raw_node(), errors)?;
    let linkers_range = linked.map(|node| node.raw_node().byte_range());
    let precode_range = language.map(|node| node.raw_node().byte_range());
    let head = match (&linkers_range, &precode_range) {
        (Some(linkers), Some(precode)) => Some(linkers.start..precode.end),
        (Some(only), None) | (None, Some(only)) => Some(only.clone()),
        (None, None) => None,
    };
    let contents_place = contents.map_or(ContentsPlace::Absent, |contents| {
        ContentsPlace::At(contents.raw_node().byte_range())
    });
    let ending_node = ending_node.map(|ending| (ending, ending.raw_node()));
    let ending_raw = ending_node.map(|(_, node)| node);
    // The ending is inside `contents` now, so anything after the contents is
    // past everything written on the line (only the newline follows).
    let tail_start = contents
        .map(|node| node.raw_node().end_byte())
        .or_else(|| ending_raw.map(|node| node.start_byte()));
    let layout = SlotLayout::new(head, contents_place, tail_start);

    let linkers = linked
        .map(|node| parse_linkers(node, errors, cursor))
        .transpose()
        .map(|linkers| linkers.unwrap_or_default());
    let language_code = language.and_then(|node| decode_language_precode(node, errors));
    let contents = match contents {
        Some(node) => parse_main_tier_contents(node, errors, cursor),
        None => Ok(TierContents::empty()),
    };
    let mut direct_error = false;
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Listed(Recovery::Error) => {
                direct_error = true;
                let node = child.raw_node();
                keep_displaced(
                    node,
                    layout.place_of(node.byte_range()),
                    child.source(),
                    errors,
                    &mut displaced,
                );
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), RULE, errors);
            }
            Placement::Extra | Placement::Placed { .. } => {}
        }
    }
    let mut ending_node = ending_node;
    let ending = match ending_node.take() {
        Some((ending, _)) => parse_utterance_end(ending, errors, cursor),
        None => {
            if !direct_error {
                report_missing_child(
                    typed.source_slice(),
                    errors,
                    ErrorCode::MissingTerminator,
                    "Missing terminator in tier_body",
                );
            }
            Ok(())
        }
    };
    let linkers = report_admission(linkers, typed.raw_node(), errors);
    let contents = report_admission(contents, typed.raw_node(), errors);
    let ending = report_admission(ending, typed.raw_node(), errors);
    let mut linkers = linkers?;
    let mut language_code = language_code;
    // A stretch ahead of the linkers or the precode means a slot after it
    // does not open the tier, so it is not a linker or a precode: with the
    // stretch it is one unreadable run, from the stretch to the end of the
    // last slot it precedes, kept first (`0 [- spa] .`). A slot that ends
    // before the stretch still opens the tier and is kept.
    let ahead = displaced.take_ahead();
    let first_ahead = ahead.first().and_then(|first| first.location.span());
    // The end of each head slot that follows the first stretch ahead.
    let follows = |slot: &Option<std::ops::Range<usize>>| {
        let first = first_ahead?;
        slot.as_ref()
            .filter(|slot| slot.start >= first.start())
            .map(|slot| slot.end)
    };
    let (linkers_end, precode_end) = (follows(&linkers_range), follows(&precode_range));
    let run = first_ahead.and_then(|first| {
        let end = linkers_end.max(precode_end)?;
        let run = talkbank_model::Span::new(first.start(), end);
        talkbank_model::UnreadableContent::new(run, source.get(run.to_range())?)
    });
    match run {
        // The run holds every stretch ahead and the slots after them.
        Some(run) => {
            if linkers_end.is_some() {
                linkers.clear();
            }
            if precode_end.is_some() {
                language_code = None;
            }
            displaced.push(run, Place::BeforeContents);
        }
        // No head slot follows a stretch: the stretches simply come first.
        None => {
            for stretch in ahead {
                displaced.push(stretch, Place::BeforeContents);
            }
        }
    }
    let contents = contents?;
    ending?;
    let (content, past) = displaced.around(contents.content, UtteranceContent::Unreadable);
    let mut ending = contents.ending;
    let mut bullet = contents.bullet;
    let unreadable_ending = unreadable_ending(
        past,
        contents.trailing,
        ending_raw.as_slice(),
        source,
        &mut ending,
        &mut bullet,
    );

    Ok(TierBodyData {
        linkers,
        language_code,
        content,
        ending,
        bullet,
        unreadable_ending,
    })
}

/// The tier's unreadable ending: the bytes from the first stretch past
/// the tier body's tail, or the first ERROR inside the tier's `utterance_end`
/// (now only the newline), to the last byte written on the line, kept as
/// written. `extra` holds stretches the pass refused after the ending. Every
/// ending slot read at or after that start is taken out of `ending`, since the
/// run holds its bytes; the stretches were each reported where they were
/// classified.
pub(in crate::parser) fn unreadable_ending(
    past: Past,
    extra: Vec<talkbank_model::UnreadableContent>,
    ending: &[tree_sitter::Node<'_>],
    source: &str,
    tail: &mut talkbank_model::model::TierEnding,
    bullet_slot: &mut Option<talkbank_model::model::BulletState>,
) -> Option<talkbank_model::UnreadableContent> {
    let past = past.into_stretches();
    let all: Vec<&talkbank_model::UnreadableContent> = past.iter().chain(extra.iter()).collect();
    let spans = || all.iter().filter_map(|stretch| stretch.location.span());
    // An unparsed bullet already keeps its own bytes, an ERROR in it too.
    let bullet = bullet_slot
        .as_ref()
        .and_then(|bullet| bullet.location().span());
    let outside_bullet = |at: &usize| bullet.is_none_or(|span| !span.to_range().contains(at));
    let start = spans()
        .map(|span| span.start())
        .chain(
            ending
                .iter()
                .flat_map(|node| error_starts(*node))
                .filter(outside_bullet),
        )
        .min()?;
    let end = spans()
        .map(|span| span.end())
        .chain(ending.iter().map(tree_sitter::Node::end_byte))
        .max()?;
    let raw = source.get(start..end)?;
    let text = raw.trim();
    let start = start + (raw.len() - raw.trim_start().len());
    let run = talkbank_model::UnreadableContent::new(
        talkbank_model::Span::new(start, start + text.len()),
        text,
    )?;
    // A slot is kept only if it ends before the run: one that reaches into
    // it (a bullet whose tail the grammar could not read) has its bytes
    // there. Located by its parser; an unlocated slot cannot be in the run.
    let before =
        |location: talkbank_model::Location| location.span().is_none_or(|span| span.end() <= start);
    use talkbank_model::model::TierEnding;
    *tail = match std::mem::take(tail) {
        TierEnding::Unterminated => TierEnding::Unterminated,
        TierEnding::Terminated(ending) => {
            let (terminator, postcodes) = ending.into_parts();
            // A terminator inside the run takes its postcodes with it.
            if !before(terminator.location()) {
                TierEnding::Unterminated
            } else {
                let kept = postcodes
                    .into_iter()
                    .filter(|postcode| before(postcode.location))
                    .collect();
                TierEnding::terminated_with(terminator, kept)
            }
        }
    };
    *bullet_slot = bullet_slot
        .take()
        .filter(|bullet| before(bullet.location()));
    Some(run)
}

/// Where each outermost ERROR inside `node` starts. Only subtrees whose
/// `has_error` is set are entered.
fn error_starts(node: tree_sitter::Node<'_>) -> Vec<usize> {
    // The common case, an ending with no recovery in it, allocates nothing.
    if !node.has_error() {
        return Vec::new();
    }
    let mut pending = vec![node];
    let mut starts = Vec::new();
    while let Some(node) = pending.pop() {
        if node.is_error() {
            starts.push(node.start_byte());
            continue;
        }
        let mut cursor = node.walk();
        pending.extend(
            node.children(&mut cursor)
                .filter(tree_sitter::Node::has_error),
        );
    }
    starts
}

/// The outcome of decoding a tier's optional `[- code]` precode. A parsed
/// precode carries its code and its location together; a malformed one has
/// already been reported at its token and yields no code. There is no state
/// in which a code exists without the token that carried it.
/// Decode the `[- code]` token at its own admitted source location.
pub(in crate::parser) fn decode_language_precode<'tree>(
    token: SourceBound<'tree, '_, LangcodeNode<'tree>>,
    errors: &impl ErrorSink,
) -> Option<talkbank_model::model::LanguagePrecode> {
    // The `langcode` node spans the whole `[- code]` precode (opening `[` at
    // `.start`); a parsed precode carries it for diagnostics.
    let node = token.raw_node();
    let span = span_of(node);

    // Valid token: return the parsed code directly (already typed, no
    // String round-trip). Anything else falls through to the "Malformed
    // language code" diagnostic and no code, byte-identical to the prior
    // flag-then-check.
    if let Some(lc) = crate::tokens::parse_langcode_token(token.text()) {
        return Some(talkbank_model::model::LanguagePrecode::new(span, lc));
    }

    errors.report(ParseError::new(
        ErrorCode::StructuralOrderError,
        DiagnosticLocation::new(span),
        "Malformed language code".to_string(),
    ));
    None
}
