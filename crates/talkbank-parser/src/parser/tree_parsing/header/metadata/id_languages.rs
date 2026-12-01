//! Typed `@ID` language components, including compact commas and opaque values.
//! Delimiters belong to the grammar; no comma-splitting decoder mirrors it here.
//! The CST's components, commas and whitespace are grouped here into the
//! model's comma-delimited [`IdLanguageItems`]; two codes with no comma
//! between them have no place in that shape and refuse the list. The
//! list's shape rule (every comma separates two codes; an empty item is
//! E510) belongs to [`IdLanguageItems::admit`], which the re2c backend
//! calls with the same items.

use crate::CstFailure;
use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, CommaNode, GenericIdLanguageNode, IdLanguageNode, IdLanguagesNode, LanguageCodeNode,
    Placement, SourceBound, SourceMember, TabNode, id_language::Choice0,
};
use crate::node_types::{ID_LANGUAGE, ID_LANGUAGES};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::required_view_member;
use talkbank_model::{
    ParseOutcome, Span,
    model::{IdLanguageItem, IdLanguageItems, IdLanguages, LanguageCode},
};

/// The items read so far, as the walk meets components and commas.
///
/// Refused once a component is refused or two codes stand in one item; the
/// walk goes on to report later faults but never certifies the surviving
/// subset as a list.
enum ItemWalk {
    /// Reading the first item.
    First(IdLanguageItem),
    /// Reading the item after `comma`, with every item before it.
    After {
        items: IdLanguageItems,
        comma: Span,
        current: IdLanguageItem,
    },
    Refused,
}

impl ItemWalk {
    /// The item being read, unless the walk was refused.
    fn current(&mut self) -> Option<&mut IdLanguageItem> {
        match self {
            Self::First(current) | Self::After { current, .. } => Some(current),
            Self::Refused => None,
        }
    }

    /// A component: a code fills the current item; a blank one leaves it.
    fn component(
        &mut self,
        code: ParseOutcome<Option<LanguageCode>>,
        node: tree_sitter::Node<'_>,
        source: &str,
        errors: &impl ErrorSink,
    ) {
        let Some(current) = self.current() else {
            return;
        };
        match (code, &*current) {
            (ParseOutcome::Parsed(None), _) => {}
            (ParseOutcome::Parsed(Some(code)), IdLanguageItem::Empty) => {
                *current = IdLanguageItem::Code(code);
            }
            // A second code with no comma before it.
            (ParseOutcome::Parsed(Some(_)), IdLanguageItem::Code(_)) => {
                report_recovery(node, source, errors);
                *self = Self::Refused;
            }
            (ParseOutcome::Rejected, _) => *self = Self::Refused,
        }
    }

    /// A comma closes the current item and opens the next.
    fn comma(&mut self, comma: Span) {
        *self = match std::mem::replace(self, Self::Refused) {
            Self::First(first) => Self::After {
                items: IdLanguageItems::new(first),
                comma,
                current: IdLanguageItem::Empty,
            },
            Self::After {
                mut items,
                comma: before,
                current,
            } => {
                items.push(before, current);
                Self::After {
                    items,
                    comma,
                    current: IdLanguageItem::Empty,
                }
            }
            Self::Refused => Self::Refused,
        };
    }

    /// A tab inside the field: refused (E316). A tab before anything has
    /// been read is whitespace after the separator's tab, which both
    /// parsers leave to the whitespace policy, as for every header.
    fn tab(&mut self, node: tree_sitter::Node<'_>, source: &str, errors: &impl ErrorSink) {
        if let Self::First(IdLanguageItem::Empty) = self {
            return;
        }
        report_tab(node, source, errors);
        self.refuse();
    }

    /// Refuse the list: a recovery node stands in it.
    fn refuse(&mut self) {
        *self = Self::Refused;
    }

    /// The list read, or refused.
    fn finish(self) -> ParseOutcome<IdLanguageItems> {
        match self {
            Self::First(first) => ParseOutcome::parsed(IdLanguageItems::new(first)),
            Self::After {
                mut items,
                comma,
                current,
            } => {
                items.push(comma, current);
                ParseOutcome::parsed(items)
            }
            Self::Refused => ParseOutcome::Rejected,
        }
    }
}

fn component<'tree>(
    typed: SourceBound<'tree, '_, IdLanguageNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<ParseOutcome<Option<LanguageCode>>, CstFailure> {
    let view = crate::generated_views::id_language::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    surface_view_displaced(view.walk(), ID_LANGUAGE, errors);
    if view
        .walk()
        .children()
        .iter()
        .any(|(_, p)| matches!(p, Placement::Listed(_)))
    {
        return Ok(ParseOutcome::Rejected);
    }
    let recovered = match view.body() {
        Choice0::Alternative0(member @ SourceMember::Present(_)) => {
            let code = required_view_member::<LanguageCodeNode>(member, ID_LANGUAGE, "content")?;
            return Ok(super::languages::parse_language_code(code, errors).map(Some));
        }
        Choice0::Alternative1(member @ SourceMember::Present(_)) => {
            let value =
                required_view_member::<GenericIdLanguageNode>(member, ID_LANGUAGE, "content")?;
            let text = value.text().trim();
            if text.is_empty() {
                return Ok(ParseOutcome::parsed(None));
            }
            if let Ok(code) = LanguageCode::new(text) {
                return Ok(ParseOutcome::parsed(Some(code)));
            }
            value.raw_node()
        }
        Choice0::Alternative0(SourceMember::Missing(child))
        | Choice0::Alternative1(SourceMember::Missing(child)) => child.raw_node(),
        Choice0::Alternative0(SourceMember::Absent)
        | Choice0::Alternative1(SourceMember::Absent)
        | Choice0::Absent => typed.raw_node(),
    };
    report_recovery(recovered, typed.source(), errors);
    Ok(ParseOutcome::Rejected)
}

/// E510 at a recovery node inside the language list: a list-shape fault,
/// reported under the code of the construct it broke. Reached by no authored
/// file (module doc of the ID parser); it stays for the states the slot types
/// admit.
fn report_recovery(node: tree_sitter::Node<'_>, source: &str, errors: &impl ErrorSink) {
    errors.report(ParseError::new(
        ErrorCode::EmptyIDLanguage,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), ID_LANGUAGES),
        "Malformed language component in @ID header",
    ));
}

/// E316 at a tab inside the language field: a tab marks only the start of
/// a line (CLAN CHECK 132), as in every other `@ID` field, whose grammar
/// pattern admits none. The language list's grammar takes a tab as its own
/// node, so the refusal is made here.
fn report_tab(node: tree_sitter::Node<'_>, source: &str, errors: &impl ErrorSink) {
    errors.report(ParseError::new(
        ErrorCode::UnparsableContent,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), "\t"),
        "A tab inside an @ID field; a tab marks only the start of a line",
    ));
}

pub(crate) fn parse_id_languages<'tree>(
    typed: SourceBound<'tree, '_, IdLanguagesNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<ParseOutcome<IdLanguages>, CstFailure> {
    let view = crate::generated_views::id_languages::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    let mut walk = ItemWalk::First(IdLanguageItem::Empty);
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Extra => {}
            Placement::Placed { .. } if !child.raw_node().is_missing() => {
                if let Some(value) = child.typed::<IdLanguageNode>() {
                    let code = component(value, errors)?;
                    walk.component(code, child.raw_node(), child.source(), errors);
                } else if child.typed::<CommaNode>().is_some() {
                    walk.comma(span_of(child.raw_node()));
                } else if child.typed::<TabNode>().is_some() {
                    walk.tab(child.raw_node(), child.source(), errors);
                }
            }
            Placement::Placed { .. } | Placement::Listed(_) => {
                report_recovery(child.raw_node(), child.source(), errors);
                walk.refuse();
            }
        }
    }
    Ok(walk.finish().map(|items| items.admit(errors)))
}
