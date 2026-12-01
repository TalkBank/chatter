//! Splice protocol contracts over immutable reference CHAT sources.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::{Span, WriteChat, model::SemanticEq};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};
use talkbank_transform::splice::{
    EditProvenance, EditTarget, GateError, Replacement, SkipReason, SpliceEdit, SpliceError,
    TransformName, admit_edits, apply_edits, apply_edits_verified, mapped_edit_sites,
    verify_splice,
};

fn identity_edit(source: &str, span: Span) -> SpliceEdit {
    SpliceEdit::new(
        EditTarget::Replace(span),
        Replacement::new(
            source
                .get(span.start()..span.end())
                .expect("source-owned main-tier span"),
        ),
        EditProvenance::Transform(TransformName::new(format!("identity-at-{}", span.start()))),
    )
}

/// Guards: Splice mapping preserves source scope UTF-8 geometry and verified output
/// Kind: contract
/// Not a type: Admission constructors retain real producer evidence. Edits consume authority and
///   require readmission. Computed projection timeline and split capabilities stay tied to their
///   actual source owner. No fixture can invent a successful admitted model. Unadmitted external
///   coordinates and actual canonical multibyte spans require bounds empty-range cross-turn overlap
///   refusals and independent verification of extra or missing output bytes. The consuming mapped
///   plan then carries accepted geometry.
/// State: [committed-source-bytes]
/// Concurrency: [reference-corpus-oncelock]
#[test]
fn reference_splice_mapping_preserves_source_and_refuses_coordinate_corruption() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut edits_seen = 0;
    let mut unicode_refusals = 0;
    let mut normalized_changes = 0;
    let mut crossing_refusals = 0;
    let mut within_tier_boundaries = 0;
    for fixture in corpus.fixtures() {
        let source = fixture.source();
        let file = fixture
            .parsed_tree_sitter(&parser)
            .expect("reference parses");
        for utterance in file.utterances() {
            if let Some(last) = utterance.dependent_tiers.last() {
                let span = Span::new(
                    utterance.main.location.span().expect("located").start(),
                    last.tier.location().span().expect("located").end(),
                );
                let accepted = admit_edits(&**file, vec![identity_edit(source, span)]);
                assert!(
                    accepted.skipped().is_empty(),
                    "multiple tiers of the same utterance remain one scope"
                );
                assert_eq!(accepted.admitted().len(), 1);
                within_tier_boundaries += 1;
            }
        }
        let mut rows = file.utterances();
        if let (Some(first), Some(second)) = (rows.next(), rows.next()) {
            let crossing = identity_edit(
                source,
                Span::new(
                    first.main.location.span().expect("located").start(),
                    second.main.location.span().expect("located").end(),
                ),
            );
            let refused = admit_edits(&**file, vec![crossing]);
            assert!(
                refused.admitted().is_empty(),
                "a clean start cannot license a cross-utterance replacement"
            );
            assert_eq!(refused.skipped().len(), 1);
            assert_eq!(refused.skipped()[0].reason, SkipReason::OutsideAnyUtterance);
            crossing_refusals += 1;
        }
        let mut proposed: Vec<_> = file
            .utterances()
            .map(|u| identity_edit(source, u.main.location.span().expect("located")))
            .collect();
        proposed.reverse();
        let admission = admit_edits(&**file, proposed);
        assert!(
            admission.skipped().is_empty(),
            "reference main tiers have clean parser provenance"
        );
        assert_eq!(admission.admitted().len(), file.utterances().count());
        let mapped = mapped_edit_sites(source, admission.admitted())
            .expect("source-derived nonoverlapping spans");
        assert_eq!(mapped.len(), admission.admitted().len());
        for ((site, utterance), proposed) in mapped
            .iter()
            .zip(file.utterances())
            .zip(admission.admitted().iter().rev())
        {
            assert_eq!(
                site.original(),
                utterance.main.location.span().expect("located"),
                "mapping restores source order"
            );
            assert_eq!(
                site.spliced(),
                site.original(),
                "identity edits have zero displacement"
            );
            assert_eq!(
                site.replacement().as_str(),
                &source[site.original().start()..site.original().end()]
            );
            assert_eq!(site.provenance(), proposed.provenance());
        }
        let output = apply_edits_verified(source, admission.admitted()).expect("verified splice");
        assert_eq!(
            output, source,
            "identity edits preserve every byte, including outside all main tiers"
        );
        verify_splice(source, &output, admission.admitted()).expect("external output verification");
        let reparsed =
            strict_parse(parser.parse_chat_file(&output)).expect("spliced reference parses");
        assert!(file.semantic_eq(&reparsed));
        assert_eq!(
            apply_edits_verified(source, &[]).expect("no-op splice"),
            source
        );

        // External proposals have not yet earned source-coordinate admission.
        // A zero-width replacement is not an insertion; the target enum must
        // preserve that distinction even when the resulting bytes would match.
        enum Refusal {
            Empty,
            Bounds,
        }
        let len = source.len();
        for (target, refusal) in [
            (EditTarget::Replace(Span::at(len)), Refusal::Empty),
            (
                EditTarget::Replace(Span::new(len, len + 1)),
                Refusal::Bounds,
            ),
            (EditTarget::InsertAt(len + 1), Refusal::Bounds),
        ] {
            let edit = SpliceEdit::new(
                target,
                Replacement::new(""),
                EditProvenance::Transform(TransformName::new("unadmitted-coordinate")),
            );
            for error in [
                mapped_edit_sites(source, std::slice::from_ref(&edit))
                    .expect_err("invalid target cannot acquire mapped coordinates"),
                apply_edits(source, std::slice::from_ref(&edit))
                    .expect_err("invalid target cannot produce output"),
            ] {
                match (&refusal, error) {
                    (Refusal::Empty, SpliceError::EmptyReplaceRange { span }) => {
                        assert_eq!(span, Span::at(len));
                    }
                    (Refusal::Bounds, SpliceError::OutOfBounds { len: actual, .. }) => {
                        assert_eq!(actual, len);
                    }
                    (_, error) => panic!("wrong coordinate refusal: {error}"),
                }
            }
        }
        for offset in [0, len] {
            let insertion = SpliceEdit::new(
                EditTarget::InsertAt(offset),
                Replacement::new(""),
                EditProvenance::Transform(TransformName::new("boundary-insertion")),
            );
            assert_eq!(
                apply_edits(source, &[insertion]).expect("explicit boundary insertion"),
                source
            );
        }

        let normalized: Vec<_> = file
            .utterances()
            .map(|u| {
                let span = u.main.location.span().expect("located");
                let original = &source[span.start()..span.end()];
                let mut replacement = u.main.to_chat_string();
                // The model serializes tier content, not source line framing.
                // Preserve the actual span's ending without interpreting CHAT text.
                if original.ends_with("\r\n") {
                    replacement.push_str("\r\n");
                } else if original.ends_with('\n') {
                    replacement.push('\n');
                }
                SpliceEdit::new(
                    EditTarget::Replace(span),
                    Replacement::new(replacement),
                    EditProvenance::Transform(TransformName::new("canonical-main-tier")),
                )
            })
            .collect();
        let normalization = admit_edits(&**file, normalized);
        assert!(normalization.skipped().is_empty());
        let normalized = normalization
            .into_admitted()
            .map(source)
            .expect("canonical normalization mapping")
            .apply_verified()
            .expect("canonical main-tier splice");
        assert_eq!(normalized.plan().source(), source);
        let normalized_model =
            strict_parse(parser.parse_chat_file(&normalized)).expect("canonical splice parses");
        assert!(
            file.semantic_eq(&normalized_model),
            "canonical splice semantics: {}",
            fixture.path().display()
        );
        for site in normalized.plan().sites() {
            assert_eq!(
                &normalized[site.spliced().start()..site.spliced().end()],
                site.replacement().as_str(),
                "replacement resides at its mapped coordinate"
            );
        }
        normalized_changes += usize::from(normalized.text() != source);

        let mut extra = output.clone();
        extra.push('\n');
        assert!(
            matches!(
                verify_splice(source, &extra, admission.admitted()),
                Err(GateError::UnexpectedChangeOutsideSpans { .. })
            ),
            "unrecorded extra tail must refuse"
        );
        let mut truncated = output;
        truncated.pop().expect("nonempty CHAT source");
        assert!(
            matches!(
                verify_splice(source, &truncated, admission.admitted()),
                Err(GateError::UnexpectedChangeOutsideSpans { .. })
            ),
            "unrecorded truncation must refuse"
        );
        if let Some(first) = admission.admitted().first() {
            let duplicate = [first.clone(), first.clone()];
            assert!(matches!(
                mapped_edit_sites(source, &duplicate),
                Err(SpliceError::Overlap { .. })
            ));
            assert!(matches!(
                apply_edits_verified(source, &duplicate),
                Err(GateError::NotReproducible {
                    source: SpliceError::Overlap { .. }
                })
            ));
        }
        if let Some((offset, _)) = source
            .char_indices()
            .find(|(_, character)| character.len_utf8() > 1)
        {
            let offset = offset + 1;
            let edit = SpliceEdit::new(
                EditTarget::InsertAt(offset),
                Replacement::new(""),
                EditProvenance::Transform(TransformName::new("invalid-coordinate")),
            );
            assert!(matches!(mapped_edit_sites(source, &[edit]),
                Err(SpliceError::NotCharBoundary { offset: actual }) if actual == offset));
            // Both ends of a replacement must be admitted, independently of
            // the insertion-point check above.
            for span in [Span::new(offset, offset + 1), Span::new(0, offset)] {
                let replacement = SpliceEdit::new(
                    EditTarget::Replace(span),
                    Replacement::new(""),
                    EditProvenance::Transform(TransformName::new("split-unicode-replacement")),
                );
                assert!(matches!(apply_edits(source, &[replacement]),
                    Err(SpliceError::NotCharBoundary { offset: actual }) if actual == offset));
            }
            unicode_refusals += 1;
        }
        edits_seen += mapped.len();
    }
    assert!(
        edits_seen > 0 && unicode_refusals > 0,
        "source spans and multibyte boundaries are witnessed"
    );
    assert!(
        normalized_changes > 0,
        "canonical references witness non-identity mapped replacements"
    );
    assert!(
        crossing_refusals > 0,
        "multi-utterance reference ranges must exercise containment refusal"
    );
    assert!(
        within_tier_boundaries > 0,
        "containment is not narrowed to one tier"
    );
}
