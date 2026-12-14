//! Word timing tier (%wor) parser
//!
//! Parses %wor tiers which contain word-level timing annotations.
//!
//! The grammar gives %wor its own `wor_tier_body` rule containing a flat
//! whitespace-separated sequence of `wor_word_item` (standalone words),
//! `bullet` (timing), and tag-marker separators. Words and bullets are
//! siblings; the parser pairs each word with its following bullet.
//!
//! The tier owns its generated envelope and selects the body once. Source
//! geometry and model lowering use that same body. In recovery the broad
//! reading preserves the newline boundary and the original tier. A clean tier
//! consumes a kind- and range-admitted body to lower words, timing bullets,
//! marker separators and the optional terminator.
//!
//! The first item starts a nonempty list. A separator introduces each later
//! item. The list may end with a terminator, and a tier may also contain a
//! terminator by itself. Both item positions lower through one typed choice.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>

mod lowering;
mod source;

pub(crate) use source::{LoweredWorTier, WorDisposition, parse_wor_tier};

use crate::parser::typed_cst::BoundKind;
use lowering::{WorItemRejected, WorLowering};

use crate::CstFailure;
use crate::generated_views::{
    AsRawNode, BulletNode, SourceBound, SourceMember, SourceSelectedMember, SourceSlice,
    TerminatorChoice, WorWordItemNode, wor_tier_body,
};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::main_tier::structure::terminator::terminator_from_choice;
use crate::parser::tree_parsing::main_tier::word::convert_word_node;
use crate::parser::typed_cst::{required_view_member, selected_view_member, selected_view_slice};
use talkbank_model::model::dependent_tier::wor::{WorSeparator, WorTier};
use talkbank_model::model::{Bullet, Terminator};
use talkbank_model::{ErrorSink, ParseOutcome};
use tree_sitter::TreeCursor;

const RULE: &str = "wor_tier_body";

enum WorBodyFailure {
    Projection(CstFailure),
    ItemRejected,
}

impl From<CstFailure> for WorBodyFailure {
    fn from(fault: CstFailure) -> Self {
        Self::Projection(fault)
    }
}

impl From<WorItemRejected> for WorBodyFailure {
    fn from(_: WorItemRejected) -> Self {
        Self::ItemRejected
    }
}

fn lower_body<'tree>(
    span: talkbank_model::Span,
    view: &wor_tier_body::SourceView<'tree, '_>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<WorTier, WorBodyFailure> {
    let body = view.body();
    let language_code = match body.language_code() {
        Some(group) => {
            let token = required_view_member::<crate::generated_views::LangcodeNode>(
                group.langcode(),
                RULE,
                "language_code",
            )?;
            crate::tokens::parse_langcode_token(token.text())
        }
        None => None,
    };
    let (items, terminator) = match body.part1() {
        Some(wor_tier_body::Choice0::Alternative0(list)) => {
            let capacity = view.walk().children().len().div_ceil(2);
            let mut items = push_wor_item(
                read_wor_item(list.part0().into())?,
                errors,
                WorLowering::new(capacity),
                cursor,
            )?;
            for pair in list.part1().iter() {
                items = push_wor_item(read_wor_item(pair.part1().into())?, errors, items, cursor)?;
            }
            let ending = match list.part2().map(|tail| tail.part1()) {
                Some(member) => wor_terminator(member)?,
                None => None,
            };
            (items, ending)
        }
        Some(wor_tier_body::Choice0::Alternative1(member)) => (
            WorLowering::new(0),
            Some(wor_terminator_from_slice(selected_view_slice(
                member, RULE,
            )?)?),
        ),
        Some(wor_tier_body::Choice0::Absent) => {
            return Err(CstFailure::DeterministicRuleMismatch { rule: RULE }.into());
        }
        None => (WorLowering::new(0), None),
    };
    Ok(WorTier::new(span, items.finish())
        .with_terminator(terminator)
        .with_language_code(language_code))
}

fn wor_terminator(member: SourceMember<'_, '_>) -> Result<Option<Terminator>, CstFailure> {
    match member {
        SourceMember::Present(node) => wor_terminator_from_slice(node).map(Some),
        SourceMember::Missing(_) => Err(CstFailure::RecoveryInsideHealthyTier { rule: RULE }),
        SourceMember::Absent => Ok(None),
    }
}

fn wor_terminator_from_slice(node: SourceSlice<'_, '_>) -> Result<Terminator, CstFailure> {
    let choice = node
        .typed::<TerminatorChoice>()
        .ok_or(CstFailure::DeterministicRuleMismatch { rule: RULE })?;
    Ok(terminator_from_choice(&choice))
}

/// One `%wor` item, read from either grammar position that holds one.
#[derive(Clone, Copy)]
enum WorSourceItem<'tree, 'source> {
    Word(SourceBound<'tree, 'source, WorWordItemNode<'tree>>),
    Bullet(SourceBound<'tree, 'source, BulletNode<'tree>>),
    /// A comma, tag or vocative marker, with the span of its grammar token.
    Separator {
        marker: WorSeparator,
        location: talkbank_model::Span,
    },
}

/// Retain the typed marker with the span of its concrete grammar token.
fn separator<'tree, T: BoundKind<'tree>>(
    node: SourceBound<'tree, '_, T>,
    marker: WorSeparator,
) -> WorSourceItem<'tree, 'static> {
    WorSourceItem::Separator {
        marker,
        location: span_of(node.raw_node()),
    }
}

/// The positions for the first and later items express the same ordered
/// grammar choice. Collapse both type families before timing association.
enum ItemMember<'tree, 'source> {
    Word(SourceSelectedMember<'tree, 'source>),
    Bullet(SourceSelectedMember<'tree, 'source>),
    Comma(SourceSelectedMember<'tree, 'source>),
    Tag(SourceSelectedMember<'tree, 'source>),
    Vocative(SourceSelectedMember<'tree, 'source>),
    Absent,
}

macro_rules! wor_item_choice {
    ($choice:ident) => {
        impl<'tree, 'source> From<wor_tier_body::$choice<SourceSlice<'tree, 'source>>>
            for ItemMember<'tree, 'source>
        {
            fn from(choice: wor_tier_body::$choice<SourceSlice<'tree, 'source>>) -> Self {
                use wor_tier_body::$choice as Choice;
                match choice {
                    Choice::Alternative0(member) => Self::Word(member),
                    Choice::Alternative1(member) => Self::Bullet(member),
                    Choice::Alternative2(member) => Self::Comma(member),
                    Choice::Alternative3(member) => Self::Tag(member),
                    Choice::Alternative4(member) => Self::Vocative(member),
                    Choice::Absent => Self::Absent,
                }
            }
        }
    };
}
wor_item_choice!(Choice1);
wor_item_choice!(Choice2);

fn read_wor_item<'tree, 'source>(
    member: ItemMember<'tree, 'source>,
) -> Result<WorSourceItem<'tree, 'source>, CstFailure> {
    match member {
        ItemMember::Word(word) => Ok(WorSourceItem::Word(selected_view_member(word, RULE)?)),
        ItemMember::Bullet(bullet) => {
            Ok(WorSourceItem::Bullet(selected_view_member(bullet, RULE)?))
        }
        ItemMember::Comma(comma) => Ok(separator(
            selected_view_member::<crate::generated_views::CommaNode>(comma, RULE)?,
            WorSeparator::Comma,
        )),
        ItemMember::Tag(tag) => Ok(separator(
            selected_view_member::<crate::generated_views::TagMarkerNode>(tag, RULE)?,
            WorSeparator::Tag,
        )),
        ItemMember::Vocative(vocative) => Ok(separator(
            selected_view_member::<crate::generated_views::VocativeMarkerNode>(vocative, RULE)?,
            WorSeparator::Vocative,
        )),
        ItemMember::Absent => Err(CstFailure::DeterministicRuleMismatch { rule: RULE }),
    }
}

/// Decode one source item into the pending association phase.
///
/// A bullet consumes the immediately preceding untimed word. Completed items
/// cannot receive another bullet. A rejected item refuses the whole tier
/// instead of constructing a partial timing model. The file owner then
/// retains original source; fragments return explicit rejection.
fn push_wor_item<'tree>(
    item: WorSourceItem<'tree, '_>,
    errors: &impl ErrorSink,
    items: WorLowering,
    cursor: &mut TreeCursor<'tree>,
) -> Result<WorLowering, WorItemRejected> {
    match item {
        WorSourceItem::Word(word) => push_wor_word(word, errors, items, cursor),
        WorSourceItem::Bullet(bullet_node) => {
            let bullet = parse_inline_bullet(bullet_node, errors, cursor).ok_or(WorItemRejected)?;
            items.attach(bullet).inspect_err(|_| {
                errors.report(talkbank_model::ParseError::at_span(
                    talkbank_model::ErrorCode::UnparsableContent,
                    span_of(bullet_node.raw_node()),
                    "WOR timing bullet requires an immediately preceding untimed word",
                ));
            })
        }
        WorSourceItem::Separator { marker, location } => {
            Ok(items.push_separator(marker, location.into()))
        }
    }
}

fn push_wor_word<'tree>(
    word_item: SourceBound<'tree, '_, WorWordItemNode<'tree>>,
    errors: &impl ErrorSink,
    items: WorLowering,
    cursor: &mut TreeCursor<'tree>,
) -> Result<WorLowering, WorItemRejected> {
    const RULE: &str = "wor_word_item";
    let projection = crate::generated_views::wor_word_item::SourceView::of(word_item, cursor)
        .map_err(CstFailure::from)
        .and_then(|view| {
            crate::parser::typed_cst::require_clean_view(view.walk(), RULE)?;
            required_view_member(view.body(), RULE, "content")
        });
    let word = crate::parser::typed_cst::report_admission(projection, word_item.raw_node(), errors)
        .map_err(|_| WorItemRejected)?;
    let lowered = convert_word_node(word, errors, cursor).map_err(|_| WorItemRejected)?;
    let ParseOutcome::Parsed(word) = lowered.into_untimed() else {
        return Err(WorItemRejected);
    };
    // A malformed form marker cannot become an untimed word.
    if let Some(diagnostic) = word
        .word()
        .form_type()
        .and_then(|form| form.recovery_diagnostic(word.word().location))
    {
        errors.report(diagnostic);
        return Err(WorItemRejected);
    }
    Ok(items.push_word(word))
}

/// Parse a `bullet` node into a `Bullet`.
///
/// The generated wrapper retains the structured timestamp fields.
fn parse_inline_bullet<'tree>(
    node: SourceBound<'tree, '_, BulletNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Option<Bullet> {
    use crate::parser::tree_parsing::media_bullet::BulletRejection;
    // Alignment cannot diagnose numeric overflow after its value was dropped.
    // Producer faults remain internal failures, separate from source rejection.
    // The bullet carries its own source span, so E362 about it is located
    // inside this `%wor` tier.
    match crate::parser::tree_parsing::media_bullet::parse_bullet_node(node, errors, cursor) {
        Ok(bullet) => Some(bullet),
        Err(BulletRejection::Producer(fault)) => {
            crate::parser::typed_cst::report_cst_failure(node.raw_node(), fault, errors);
            None
        }
        Err(why @ BulletRejection::TimeNotRepresentable { .. }) => {
            crate::parser::tree_parsing::media_bullet::report_bullet_rejection(
                node.raw_node(),
                &why,
                errors,
            );
            None
        }
        Err(BulletRejection::ContainsRecoveryNode | BulletRejection::TimeFieldAbsent { .. }) => {
            None
        }
    }
}
