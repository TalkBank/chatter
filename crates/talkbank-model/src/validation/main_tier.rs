//! Structural validation rules for main tiers.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Delimiters>

// A CHAT speaker prefix is followed by a literal TAB, so the tabs in the
// examples below are the format being described, not indentation. Corrupting
// them to spaces would make the doc show invalid CHAT.
#![allow(clippy::tabs_in_doc_comments)]
// Design rule 3, enforced by the compiler rather than by prose: a `_` arm over
// a content enum means a future variant compiles clean and answers wrong.
// Added per file as each is cleaned; `audit_content_catch_alls` lists the rest.
#![deny(clippy::wildcard_enum_match_arm)]
mod bullet_scope;
mod word_recursion;

pub(crate) use bullet_scope::check_leading_bullets;
pub(crate) use word_recursion::validate_content_at_every_depth;

use crate::model::{
    AnnotatedContentAnnotations, BracketedContent, ContentStructure, Descend, GroupRef,
    LeafContent, MainTier,
};
use crate::{ErrorCode, ErrorSink, ParseError};

/// Reject pauses that occur inside phonological groups (`‹...›`).
///
/// Pauses like `(.)` or `(1.5)` should not appear inside phonological groups.
/// This is a structural constraint of CHAT format.
///
/// Example violations:
/// - `‹hɛ (.) loʊ›` - ERROR: pause inside phonological group
///
/// Valid:
/// - `‹hɛloʊ›` - OK: no pauses
/// - `‹gʊd baɪ›` - OK: no pauses
pub(crate) fn check_no_pauses_in_pho_groups(main_tier: &MainTier, errors: &impl ErrorSink) {
    for content_item in &main_tier.content.content {
        check_pho_subtree(content_item.structure(), errors);
    }
}

/// Postorder evidence lets each enclosing group consume the same subtree fact.
#[derive(Clone, Copy)]
enum PausePresence {
    Absent,
    Present,
}

fn check_pho_subtree(structure: ContentStructure<'_>, errors: &impl ErrorSink) -> PausePresence {
    let mut pauses = match structure {
        ContentStructure::Leaf(leaf) => match leaf.content {
            LeafContent::Pause => PausePresence::Present,
            LeafContent::Spoken
            | LeafContent::Interposed(_)
            | LeafContent::OverlapPoint(_)
            | LeafContent::Notation
            | LeafContent::Unreadable(_)
            | LeafContent::UnderlineBegin(_)
            | LeafContent::UnderlineEnd(_) => PausePresence::Absent,
        },
        ContentStructure::Word(_) | ContentStructure::Retrace(_) | ContentStructure::Group(_) => {
            PausePresence::Absent
        }
    };
    if let Some(content) = structure.enclosed() {
        for child in &content.content {
            // Do not short-circuit: inner groups must receive their own finding.
            if matches!(
                check_pho_subtree(child.structure(), errors),
                PausePresence::Present
            ) {
                pauses = PausePresence::Present;
            }
        }
    }
    if let (ContentStructure::Group(GroupRef::Pho(group)), PausePresence::Present) =
        (structure, pauses)
    {
        errors.report(
            ParseError::at_location(
                ErrorCode::PauseInPhoGroup,
                group.location,
                "Pause cannot appear inside phonological group ‹...›",
            )
            .with_suggestion("Move the pause outside the phonological group, or remove it"),
        );
    }
    pauses
}

/// Report every UNRECOGNISED scoped annotation, on any construct, at any depth.
///
/// # Why a traversal and not a trait impl
///
/// It was `impl<T: Validate> Validate for Annotated<T>`, which reached a
/// construct's annotations only when its PAYLOAD implemented `Validate`.
/// `Word` does; `Group`, `Event`, `Action` and `Quotation` do not. So whether
/// an unrecognised annotation was reported depended on a property of something
/// else entirely, which is a policy nobody chose and nothing stated.
///
/// It went unseen because the default backend refuses those inputs at parse
/// time and never builds the node. Under `--parser=re2c`, which does build it,
/// 0.16.0's unrecognised-annotation fix reached the word and turned the other
/// five hosts SILENT: `<hello world> [qq] .`, `&=laughs [qq] .`, `0 [qq] .`,
/// `“hello” [qq] .` and `hello (.) [qq] .` all validated clean where v0.15.0
/// reported E321. A backend that answers "valid" on input the authority
/// refuses is useless as the specification oracle it exists to be.
///
/// [`ContentStructure::scoped_annotations`] answers for every variant already,
/// so asking the owner removes the coupling rather than adding four `Validate`
/// impls with nothing else to say.
///
/// The same visit of each node reports a group that holds only freecodes
/// (E370), so one traversal of the tier serves both rules.
pub(crate) fn report_unknown_annotations(main_tier: &MainTier, errors: &impl ErrorSink) {
    for content_item in &main_tier.content.content {
        content_item.structure().walk(&mut |item| {
            let annotations = item.scoped_annotations();
            if !annotations.is_empty() {
                // Every item records where it is, its annotations included;
                // only a constructed or imported one has no place, and is
                // reported against the tier.
                let location = item.location().or(main_tier.location);
                AnnotatedContentAnnotations::report_unknown_markers(annotations, location, errors);
            }
            report_if_group_holds_only_freecodes(item, errors);
            Descend::Into
        });
    }
}

/// Reject nested quotations inside a quotation span.
///
/// Quotations (`"..."`) should not contain other quotations. This checks both
/// main tier content and recursively through bracketed content.
///
/// Example violations:
/// - `"I said "hello" there"` - ERROR: nested quotation
///
/// Valid:
/// - `"I said hello there"` - OK: no nesting
/// - `he said "hello" and "goodbye"` - OK: separate quotations, not nested
pub(crate) fn check_no_nested_quotations(main_tier: &MainTier, errors: &impl ErrorSink) {
    for content_item in &main_tier.content.content {
        report_nested_quotations(content_item.structure(), main_tier, errors);
    }
}

/// Reject a group that holds freecodes and nothing else (E370).
///
/// A freecode (`[^ text]`) is a note at the place it is written and may
/// stand anywhere in a group, first included: `<[^ pw1] you> [!]`. It is
/// not material, so `<[^ pw1]> [!]`, `“[^ pw1]”`, `‹[^ pw1]›` and
/// `〔[^ pw1]〕` enclose nothing for the group to mark, quote or code.
/// Every group kind is one case here: angle, quotation, phonological and
/// sign. A retraced group is not: the retrace rules already refuse one
/// with no words in it (E378), and reporting it here would say so twice.
/// Called for every node of [`report_unknown_annotations`]'s walk.
fn report_if_group_holds_only_freecodes(item: ContentStructure<'_>, errors: &impl ErrorSink) {
    let group = match item {
        ContentStructure::Group(group) => group,
        ContentStructure::Word(_) | ContentStructure::Retrace(_) | ContentStructure::Leaf(_) => {
            return;
        }
    };
    if let Some(code) = group.content().only_freecodes() {
        errors.report(
            ParseError::at_location(
                ErrorCode::StructuralOrderError,
                code.location,
                "A group must hold something besides freecodes",
            )
            .with_suggestion(
                "Put the material the freecode is about inside the group, \
                 or write the freecode without the group",
            ),
        );
    }
}

/// Report every quotation, at ANY depth, that encloses a further quotation.
///
/// # Why this descends instead of matching one variant
///
/// It was `if let UtteranceContent::Quotation(q) = content_item`, at the top
/// level only. That is the same defect [`has_nested_quotation`] documents one
/// level down, in the OTHER half of the same relation, and it outlived that
/// fix.
///
/// A quotation carrying a retrace marker does not lower to
/// `UtteranceContent::Quotation`; it lowers to a RETRACE wrapping the
/// quotation. So the `if let` never matched and the rule silently stopped
/// applying, on the default backend only:
///
/// ```text
/// *CHI:	“a “b” c” .              reported E372
/// *CHI:	“a “b” c” [//] hello .    reported NOTHING, and re2c reported E372
/// ```
///
/// The rule holds between two quotations, so it has to descend on BOTH sides:
/// to the one that encloses and to the one enclosed. Both halves classify
/// through [`ContentStructure`] now, so neither can be hidden by a wrapper
/// again. The E372 examples `the-outer-quotation-is-itself-inside-a-container.cha`
/// and `the-inner-quotation-carries-its-own-annotation.cha` are the two directions.
fn report_nested_quotations(
    structure: ContentStructure<'_>,
    main_tier: &MainTier,
    errors: &impl ErrorSink,
) {
    structure.walk(&mut |item| match item {
        ContentStructure::Group(group @ GroupRef::Quotation(_)) => {
            if encloses_a_quotation(group.content()) {
                errors.report(
                    ParseError::at_location(
                        ErrorCode::NestedQuotation,
                        main_tier.location,
                        "Quotations cannot be nested inside other quotations",
                    )
                    .with_suggestion("Use separate quotations or reformulate without nesting"),
                );
            }
            // SKIP, not `Into`, and this is the whole reason `walk` carries a
            // three-state answer: the predicate above already covers every
            // depth beneath this quotation, so descending as well would report
            // the same nesting once per level of it.
            Descend::Skip
        }
        ContentStructure::Word(_)
        | ContentStructure::Retrace(_)
        | ContentStructure::Group(_)
        | ContentStructure::Leaf(_) => Descend::Into,
    });
}

/// Recursively detect whether any nested item is a quotation, at ANY depth.
///
/// # Why this is not a hand-written match any more
///
/// It was, and it recursed into `AnnotatedGroup` and nothing else, sending
/// every other container to `_ => {}`. So a quotation inside a retrace, a
/// phonological group, a sign group, or another quotation was invisible:
///
/// ```text
/// *CHI:	“I said “hello” there” .      reported E372
/// *CHI:	“a <“b”> [/] c” .             reported NOTHING
/// ```
///
/// The model for the second is quotation -> retrace -> quotation, which is the
/// nesting this rule exists to reject. Classifying through [`ContentStructure`]
/// means the predicate descends wherever the rest of the crate descends, and
/// `GroupRef` is what lets it still tell a QUOTATION from any other container,
/// which a bare `&BracketedContent` could not.
fn encloses_a_quotation(content: &BracketedContent) -> bool {
    let mut found = false;
    for item in &content.content {
        item.structure().walk(&mut |item| match item {
            ContentStructure::Group(GroupRef::Quotation(_)) => {
                found = true;
                Descend::Stop
            }
            ContentStructure::Word(_)
            | ContentStructure::Retrace(_)
            | ContentStructure::Group(_)
            | ContentStructure::Leaf(_) => Descend::Into,
        });
        if found {
            break;
        }
    }
    found
}
