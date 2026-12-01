//! `ContentStructure` seen from OUTSIDE `talkbank-model`, through a real parse.
//!
//! Two things are pinned here, and neither can be checked from inside the
//! defining crate.
//!
//! **That the classification is reachable at all.** It was `pub(crate)` until
//! v0.11.0, so every downstream walker re-derived the container set by hand,
//! and two of them broke within a day of v0.10.0 adding `AnnotatedRetrace`,
//! both compiling clean. A test inside `talkbank-model` sees the type either
//! way and would have stayed green throughout; only a consumer notices. Same
//! reasoning as `closed_newtype_consumer_view`.
//!
//! **That the annotation axis is answerable for every spelling.** It used not
//! to be: an annotated group kept its annotations, an annotated retrace had
//! them dropped by the classifier, and an annotated event became a
//! payload-free `Other`. A downstream crate that wanted "does this item carry
//! annotations" therefore hand-rolled a 22-arm match, which is the duplication
//! this type exists to prevent.
//!
//! POLICY, not an invariant a signature can carry: WHICH items count as
//! carrying annotations is a modelling decision, so it is pinned rather than
//! left to a reader.

use talkbank_model::model::{
    AngleAnnotations, ContentStructure, GroupRef, LeafContent, RetraceRef, WordRef,
};
use talkbank_parser_tests::from_source::SingleSpeaker;

use talkbank_parser_tests::test_error::TestError;

#[derive(Debug, PartialEq, Eq)]
enum Shape {
    Word,
    AnnotatedWord,
    ReplacedWord,
    Retrace,
    AnnotatedRetrace,
    Group,
    AnnotatedGroup,
    Quotation,
    AnnotatedQuotation,
    Pho,
    Sin,
    SpokenLeaf,
    NotationLeaf,
}

/// Classify a native fixture only after its complete diagnostic admission.
fn classify(fragment: &str) -> Result<Vec<(Shape, usize)>, TestError> {
    let main = SingleSpeaker::english(fragment).main_tier(&[])?;
    Ok(main
        .content
        .content
        .iter()
        .map(|item| {
            let structure = item.structure();
            if let ContentStructure::Retrace(retrace) = structure {
                assert!(
                    !retrace.inner().content.content.is_empty(),
                    "retraced source remains reachable"
                );
            }
            let label = match structure {
                ContentStructure::Word(WordRef::Bare(_)) => Shape::Word,
                ContentStructure::Word(WordRef::Annotated(_)) => Shape::AnnotatedWord,
                ContentStructure::Word(WordRef::Replaced(_)) => Shape::ReplacedWord,
                ContentStructure::Retrace(RetraceRef::Bare(_)) => Shape::Retrace,
                ContentStructure::Retrace(RetraceRef::Annotated(_)) => Shape::AnnotatedRetrace,
                ContentStructure::Group(GroupRef::Angle(group)) => match group.annotations {
                    AngleAnnotations::Missing => Shape::Group,
                    AngleAnnotations::Present(_) => Shape::AnnotatedGroup,
                },
                // The two spellings stay DISTINGUISHABLE, as a FIELD rather
                // than a variant. That is the point of the struct shape: a
                // caller that wants the difference asks for it, and a caller
                // asking only "is this a quotation" cannot write half the
                // answer, because there is no second arm to omit.
                ContentStructure::Group(GroupRef::Quotation(quotation)) => {
                    if quotation.annotations.is_empty() {
                        Shape::Quotation
                    } else {
                        Shape::AnnotatedQuotation
                    }
                }
                ContentStructure::Group(GroupRef::Pho(_)) => Shape::Pho,
                ContentStructure::Group(GroupRef::Sin(_)) => Shape::Sin,
                ContentStructure::Leaf(leaf) => match leaf.content {
                    LeafContent::Pause | LeafContent::Spoken | LeafContent::Interposed(_) => {
                        Shape::SpokenLeaf
                    }
                    LeafContent::Notation
                    | LeafContent::Unreadable(_)
                    | LeafContent::OverlapPoint(_)
                    | LeafContent::UnderlineBegin(_)
                    | LeafContent::UnderlineEnd(_) => Shape::NotationLeaf,
                },
            };
            (label, structure.scoped_annotations().len())
        })
        .collect())
}

/// Every annotated spelling reports its own annotations, none reports another's.
/// Guards: Content views preserve annotation ownership across each spelling
/// Kind: policy
/// Not a type: SingleSpeaker admits exact native findings before yielding its method fixture.
///   ContentStructure and the local closed Shape projection retain distinct word, group, retrace
///   and leaf categories. Both RetraceRef spellings expose their inner node within that same
///   completed observation. Seven exact word, event, replacement, group and retrace byte strings
///   must produce their specified shape and scoped-annotation count, while both retrace forms
///   expose retained inner content.
/// State: Native fixtures are built from explicit in-memory main-tier bytes with exact admitted
///   diagnostics. No filesystem or external process is required.
/// Concurrency: Every parsed fixture and closed shape result is invocation-owned.
#[test]
fn the_annotation_axis_is_answerable_for_every_spelling() -> Result<(), TestError> {
    // An annotated WORD.
    assert_eq!(
        classify("*CHI:\tdog [* p:w] .")?,
        vec![(Shape::AnnotatedWord, 1)]
    );
    // An annotated RETRACE. This is the one the classifier used to drop: it
    // reached the node through `&annotated.inner` and the annotations went
    // nowhere, so the count here was 0 and no caller could recover it.
    assert_eq!(
        classify("*CHI:\tdog [/] [* p:w] dog .")?,
        vec![(Shape::AnnotatedRetrace, 1), (Shape::Word, 0),]
    );
    // An annotated EVENT. It is SPOKEN and it carries annotations; the
    // predecessor made those one axis and reported only the second.
    assert_eq!(
        classify("*CHI:\t&=laughs [* p:w] .")?,
        vec![(Shape::SpokenLeaf, 1)]
    );
    // A REPLACED word. `dog [: cat] [* p:w]` carries scoped annotations of its
    // own, which two rendering paths and the alignment units already read; the
    // first cut of this accessor returned an empty slice for it, so the fix for
    // Shape C shipped with Shape C in it, and no test covered the spelling.
    assert_eq!(
        classify("*CHI:\tdog [: cat] [* p:w] .")?,
        vec![(Shape::ReplacedWord, 1)]
    );
    // An annotated GROUP, which always kept them; pinned so the four stay
    // consistent rather than only the one that happened to work.
    assert_eq!(
        classify("*CHI:\t<the dog> [* p:w] .")?,
        vec![(Shape::AnnotatedGroup, 1)]
    );
    assert_eq!(classify("*CHI:\tdog .")?, vec![(Shape::Word, 0)]);
    assert_eq!(
        classify("*CHI:\tdog [/] dog .")?,
        vec![(Shape::Retrace, 0), (Shape::Word, 0)]
    );

    Ok(())
}
