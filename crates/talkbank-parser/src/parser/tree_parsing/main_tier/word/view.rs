//! Source-owned deterministic lowering for ordinary words.

use crate::CstFailure;
use crate::generated_views::{
    AsRawNode, PlusNode, SourceBound, SourceMember, SourceSelectedMember, SourceSlice,
    StandaloneWordNode, WordBodyNode, standalone_word, word_body,
};
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::BoundKind;
use crate::parser::typed_cst::{ReportedCstFailure, report_admission};
use talkbank_model::ErrorSink;
use talkbank_model::content::word::{
    ConflictingWordSuffixes, PrefixCategory, WordPosTag, WordSuffix, WrittenWordBodyBuilder,
};

use super::outcome::LoweredWord;
use super::pieces::{Piece, push_piece};
use super::{finish_word, language, tokens};

const WORD: &str = "standalone_word";
const BODY: &str = "word_body";

pub(super) fn lower_word<'tree>(
    typed: SourceBound<'tree, '_, StandaloneWordNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<LoweredWord, ReportedCstFailure> {
    let raw = typed.raw_node();
    let source = typed.source();
    let projection = (|| -> Result<_, CstFailure> {
        let view = crate::generated_views::standalone_word::SourceView::of(typed)
            .map_err(crate::CstFailure::from)?;
        if view.walk().verdict() == crate::generated_views::Verdict::Disagrees && !raw.has_error() {
            return Err(CstFailure::DeterministicRuleMismatch { rule: WORD });
        }
        surface_view_displaced(view.walk(), WORD, errors);
        let fields = view.body();
        let category = match fields.part0() {
            Some(standalone_word::Choice0::Alternative0(prefix)) => written_selected(prefix, WORD)?
                .and_then(|prefix| tokens::word_category(prefix, errors)),
            Some(standalone_word::Choice0::Alternative1(zero)) => {
                written_selected::<crate::generated_views::ZeroNode>(zero, WORD)?
                    .map(|_| PrefixCategory::Omission)
            }
            Some(standalone_word::Choice0::Absent) | None => None,
        };
        let word_body = written(fields.word_body(), WORD)?;
        let form = match fields.part2() {
            Some(standalone_word::Choice1::Alternative0(form)) => {
                written_selected(form, WORD)?.and_then(|marker| tokens::form_marker(marker, errors))
            }
            Some(standalone_word::Choice1::Alternative1(form)) => written_selected(form, WORD)?
                .and_then(|marker| tokens::repeated_form_marker(marker, errors)),
            Some(standalone_word::Choice1::Absent) | None => None,
        };
        let language = written(fields.part3(), WORD)?
            .and_then(|tag| language::parse_language_suffix(tag, errors).into_option());
        let suffix: Result<Option<WordSuffix>, ConflictingWordSuffixes> =
            WordSuffix::from_markers(form, language);
        let pos = written(fields.part4(), WORD)?;
        Ok((category, word_body, suffix, pos))
    })();
    let (category, word_body, suffix, pos) = report_admission(projection, raw, source, errors)?;
    let mut items = WrittenWordBodyBuilder::default();
    let body_result = word_body
        .map(|word_body| lower_body(word_body, errors, &mut items))
        .transpose();
    let part_of_speech: Option<WordPosTag> = match pos {
        Some(tag) => match tokens::part_of_speech(tag, errors) {
            Some(tag) => Some(tag),
            None => return Ok(LoweredWord::rejected()),
        },
        None => None,
    };
    body_result?;
    Ok(finish_word(
        typed,
        items,
        category,
        suffix,
        part_of_speech,
        errors,
    ))
}

/// A written member carries readable source. Native placeholders and
/// absent optional positions supply no word piece.
fn written<'tree, 'source, T>(
    member: SourceMember<'tree, 'source>,
    rule: &'static str,
) -> Result<Option<SourceBound<'tree, 'source, T>>, CstFailure>
where
    T: BoundKind<'tree>,
{
    match member {
        SourceMember::Present(node) => written_node(node, rule).map(Some),
        SourceMember::Missing(_) | SourceMember::Absent => Ok(None),
    }
}

fn written_selected<'tree, 'source, T>(
    member: SourceSelectedMember<'tree, 'source>,
    rule: &'static str,
) -> Result<Option<SourceBound<'tree, 'source, T>>, CstFailure>
where
    T: BoundKind<'tree>,
{
    match member {
        SourceSelectedMember::Present(node) => written_node(node, rule).map(Some),
        SourceSelectedMember::Missing(_) => Ok(None),
    }
}

fn written_node<'tree, 'source, T>(
    node: SourceSlice<'tree, 'source>,
    rule: &'static str,
) -> Result<SourceBound<'tree, 'source, T>, CstFailure>
where
    T: BoundKind<'tree>,
{
    node.typed::<T>()
        .ok_or(CstFailure::DeterministicRuleMismatch { rule })
}

fn lower_body<'tree>(
    body: SourceBound<'tree, '_, WordBodyNode<'tree>>,
    errors: &impl ErrorSink,
    items: &mut WrittenWordBodyBuilder,
) -> Result<(), ReportedCstFailure> {
    let view = report_admission(
        (|| -> Result<_, CstFailure> {
            let view = crate::generated_views::word_body::SourceView::of(body)
                .map_err(crate::CstFailure::from)?;
            if view.walk().verdict() == crate::generated_views::Verdict::Disagrees
                && !body.raw_node().has_error()
            {
                return Err(CstFailure::DeterministicRuleMismatch { rule: BODY });
            }
            surface_view_displaced(view.walk(), BODY, errors);
            Ok(view)
        })(),
        body.raw_node(),
        body.source(),
        errors,
    )?;
    macro_rules! piece {
        ($kind:ident, $node:expr) => {
            piece!($kind, $node, written_selected)
        };
        ($kind:ident, $node:expr, $read:ident) => {{
            let selected = $node;
            let node = report_admission(
                $read(selected, BODY),
                body.raw_node(),
                body.source(),
                errors,
            )?;
            if let Some(node) = node {
                push_piece(Piece::$kind(node), errors, items)?;
            }
        }};
    }
    macro_rules! lexical_head {
        ($choice:ident, $head:expr) => {
            match $head {
                word_body::$choice::Alternative0(node) => piece!(Segment, node),
                word_body::$choice::Alternative1(node) => piece!(Shortening, node),
                word_body::$choice::Alternative2(node) => piece!(Stress, node),
                word_body::$choice::Absent => {}
            }
        };
    }
    macro_rules! marker_head {
        ($choice:ident, $head:expr) => {
            match $head {
                word_body::$choice::Alternative0(node) => piece!(Overlap, node),
                word_body::$choice::Alternative1(node) => piece!(CaElement, node),
                word_body::$choice::Alternative2(node) => piece!(CaDelimiter, node),
                word_body::$choice::Alternative3(node) => {
                    piece!(UnderlineBegin, node)
                }
                word_body::$choice::Alternative4(node) => {
                    piece!(SyllablePause, node)
                }
                word_body::$choice::Alternative5(node) => piece!(Underscore, node),
                word_body::$choice::Absent => {}
            }
        };
    }
    macro_rules! body_piece {
        ($choice:ident, $value:expr $(, $group_choice:ident)?) => {
            match $value {
                word_body::$choice::Alternative0(node) => piece!(Segment, node),
                word_body::$choice::Alternative1(node) => piece!(Shortening, node),
                word_body::$choice::Alternative2(node) => piece!(Stress, node),
                word_body::$choice::Alternative3(node) => piece!(Lengthening, node),
                word_body::$choice::Alternative4(node) => piece!(Overlap, node),
                word_body::$choice::Alternative5(node) => piece!(CaElement, node),
                word_body::$choice::Alternative6(node) => piece!(CaDelimiter, node),
                word_body::$choice::Alternative7(node) => piece!(UnderlineBegin, node),
                word_body::$choice::Alternative8(node) => piece!(UnderlineEnd, node),
                word_body::$choice::Alternative9(node) => piece!(SyllablePause, node),
                word_body::$choice::Alternative10(node) => piece!(Tilde, node),
                word_body::$choice::Alternative11(node) => piece!(Underscore, node),
                $(word_body::$choice::Alternative12(join) => {
                    piece!(Plus, join.part0(), written);
                    for marker in join.part1().iter() {
                        piece!(Plus, marker, written);
                    }
                    body_piece!($group_choice, join.part2());
                })?
                word_body::$choice::Absent => {},
            }
        };
    }
    let last = match view.body() {
        word_body::Choice0::Alternative0(group) => {
            lexical_head!(Choice1, group.part0());
            for part in group.part1().iter() {
                body_piece!(Choice2, part, Choice3);
            }
            group.part2()
        }
        word_body::Choice0::Alternative1(group) => {
            marker_head!(Choice4, group.part0());
            for part in group.part1().iter() {
                marker_head!(Choice5, part);
            }
            lexical_head!(Choice6, group.part2());
            for part in group.part3().iter() {
                body_piece!(Choice7, part, Choice8);
            }
            group.part4()
        }
        word_body::Choice0::Absent => SourceMember::Absent,
    };
    if let Some(markers) = report_admission(
        written::<crate::generated_views::TrailingCompoundMarkersNode>(last, BODY),
        body.raw_node(),
        body.source(),
        errors,
    )? {
        lower_trailing_markers(markers, errors, items)?;
    }
    Ok(())
}

fn lower_trailing_markers<'tree, 'source>(
    markers: SourceBound<
        'tree,
        'source,
        crate::generated_views::TrailingCompoundMarkersNode<'tree>,
    >,
    errors: &impl ErrorSink,
    items: &mut WrittenWordBodyBuilder,
) -> Result<(), ReportedCstFailure> {
    const RULE: &str = "trailing_compound_markers";
    let view = report_admission(
        (|| -> Result<_, CstFailure> {
            let view = crate::generated_views::trailing_compound_markers::SourceView::of(markers)
                .map_err(crate::CstFailure::from)?;
            surface_view_displaced(view.walk(), RULE, errors);
            Ok(view)
        })(),
        markers.raw_node(),
        markers.source(),
        errors,
    )?;
    let body = view.body();
    let read = |slot: SourceMember<'tree, 'source>| {
        report_admission(
            written::<PlusNode>(slot, RULE),
            markers.raw_node(),
            markers.source(),
            errors,
        )
    };
    for marker in std::iter::once(body.part0()).chain(body.part1().iter()) {
        if let Some(marker) = read(marker)? {
            push_piece(Piece::Plus(marker), errors, items)?;
        }
    }
    Ok(())
}
