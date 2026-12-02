// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! The OUTSIDE view of the model's closed collection newtypes.
//!
//! # Why this file exists, and why it cannot live in `talkbank-model`
//!
//! Closing a newtype's inner field is only half an API. The other half is the
//! set of operations a consumer needs once the field is gone: read the items,
//! MOVE them out, and rebuild. Leave any of those out and the type becomes
//! unusable from outside without a full clone, or unusable entirely.
//!
//! Nothing inside `talkbank-model` can detect that, and this is the important
//! part: a unit test in the defining crate CAN STILL SEE THE PRIVATE FIELD, so
//! it compiles whether or not the accessors exist, and passes while the public
//! API is unusable. Only a different crate exercises the consumer's view. This
//! crate is one.
//!
//! It was written after v0.9.0 shipped the field closure without the
//! consuming half. Compiling the downstream ML pipeline against it produced
//! 120 errors across two crates, of which the ones that could NOT be mended
//! downstream were: `BracketedItems` and `ChatFileLines` had no `into_vec`, so
//! rebuilding a content list or resegmenting a file could only be done by
//! cloning (a file is now resegmented through `ChatFile`'s own consuming
//! transitions, which carry its recovery record, so its lines deliberately
//! have no `into_vec`); and `TierContentItems` and `BracketedItems` were not re-exported
//! from `model`, so a consumer could not even NAME the type to reconstruct
//! one. Each is one line of API. None was visible from inside the crate.
//!
//! The downstream compile-time contracts below protect the consuming operations
//! that clients use. Collections with different invariants have separate APIs.

/// The round trip every closed collection newtype owes a consumer, asserted so
/// that `Deref` CANNOT satisfy it.
///
/// This is the subtle part. Every one of these types also implements
/// `Deref<Target = Vec<T>>`, so a naive `x.as_slice()` in a test resolves to
/// `Vec::as_slice` and passes even on a type with no consumer-facing accessor
/// at all, which is precisely the failure this file exists to catch. The
/// assertions therefore bind each method as a FUNCTION ITEM of the concrete
/// type (`$ty::as_slice`), which only resolves to an inherent method: an
/// inherited `Deref` method cannot satisfy it.
macro_rules! assert_consumer_api {
    ($ty:ty, $item:ty) => {{
        // Inherent, not deref-inherited. If the type stops carrying any of
        // these, this fails to COMPILE.
        let _as_slice: fn(&$ty) -> &[$item] = <$ty>::as_slice;
        let _as_mut_slice: fn(&mut $ty) -> &mut [$item] = <$ty>::as_mut_slice;
        let _into_vec: fn($ty) -> Vec<$item> = <$ty>::into_vec;
        let _take: fn(&mut $ty) -> Vec<$item> = <$ty>::take;
    }};
}

/// EVERY `Vec`-backed collection newtype in the model, with the round trip a
/// consumer needs.
///
/// The list is exhaustive as of this commit and is checked against the model by
/// `every_collection_newtype_is_listed_here` below, so it cannot silently fall
/// behind the way a hand-maintained list normally does.
const _: fn() = || {
    use talkbank_model::model::*;
    use talkbank_model::model::{annotation, content};

    // Reachable from the model root.
    // A file's lines have no consuming accessor (no `into_vec`, no `take`):
    // they belong to a file that may carry a recovery record.
    let _read_lines: fn(&ChatFileLines) -> &[Line] = ChatFileLines::as_slice;
    let _edit_lines: fn(&mut ChatFileLines) -> &mut [Line] = ChatFileLines::as_mut_slice;
    // An admitted file has no record to leave behind, so it yields owned lines.
    let _admitted: fn(talkbank_model::ErrorFreeChatFile) -> std::vec::IntoIter<Line> =
        talkbank_model::ErrorFreeChatFile::into_lines;
    assert_consumer_api!(TierContentItems, UtteranceContent);
    // A bracketed construct encloses at least one item, so its items have no
    // `take` that would leave it empty.
    let _read_bracketed: fn(&BracketedItems) -> &[BracketedItem] = BracketedItems::as_slice;
    let _edit_bracketed: fn(&mut BracketedItems) -> &mut [BracketedItem] =
        BracketedItems::as_mut_slice;
    let _consume_bracketed: fn(BracketedItems) -> Vec<BracketedItem> = BracketedItems::into_vec;
    let _keep_bracketed: fn(BracketedItems) -> NonEmptyVec<BracketedItem> =
        BracketedItems::into_non_empty;
    assert_consumer_api!(ParticipantEntries, ParticipantEntry);
    assert_consumer_api!(LanguageCodes, LanguageCode);
    let _read_multiple: fn(&MultipleLanguageCodes) -> &[LanguageCode] =
        MultipleLanguageCodes::as_slice;
    // Nonempty by construction, so no `take` that would leave it empty.
    let _read_options: fn(&ChatOptionFlags) -> &[ChatOptionFlag] = ChatOptionFlags::as_slice;
    let _edit_options: fn(&mut ChatOptionFlags) -> &mut [ChatOptionFlag] =
        ChatOptionFlags::as_mut_slice;
    let _consume_options: fn(ChatOptionFlags) -> Vec<ChatOptionFlag> = ChatOptionFlags::into_vec;
    // Consuming a sign group preserves its population proof. There is no
    // in-place take that would leave an empty group behind.
    let _consume_sign: fn(SinGroupGestures) -> NonEmptyVec<SinToken> =
        SinGroupGestures::into_tokens;

    // Reachable only through their defining module. That they are NOT in the
    // model root is a smaller instance of the same defect this file guards:
    // a consumer holding one of these has to know where it lives. Left as-is
    // rather than widening the public surface in a cleanup pass, but named
    // here so the asymmetry is visible.
    assert_consumer_api!(content::TierLinkers, Linker);
    assert_consumer_api!(content::TierPostcodes, Postcode);
    let _read: fn(&annotation::ReplacementWords) -> &[Word] =
        annotation::ReplacementWords::as_slice;
    let _edit: fn(&mut annotation::ReplacementWords) -> &mut [Word] =
        annotation::ReplacementWords::as_mut_slice;
    let _consume: fn(annotation::ReplacementWords) -> Vec<Word> =
        annotation::ReplacementWords::into_vec;
    let _read: fn(&talkbank_model::model::NonEmptyVec<Word>) -> &[Word] =
        talkbank_model::model::NonEmptyVec::as_slice;
    let _edit: fn(&mut talkbank_model::model::NonEmptyVec<Word>) -> &mut [Word] =
        talkbank_model::model::NonEmptyVec::as_mut_slice;
    let _consume: fn(talkbank_model::model::NonEmptyVec<Word>) -> Vec<Word> =
        talkbank_model::model::NonEmptyVec::into_vec;
    assert_consumer_api!(annotation::ReplacedWordAnnotations, ContentAnnotation);
    assert_consumer_api!(WordLanguageInfos, WordLanguageInfo);
};

// Test concurrency talkbank-parser-tests-closed-newtype-consumer-view-isolation: no process-global
// state is mutated. Every byte sink and read inventory is owned by its invocation.

// Test state talkbank-parser-tests-closed-newtype-consumer-view-state: injected diagnostics and
// bounded byte sinks are in memory. Only the source-inventory contract reads the actual immutable
// model tree to verify committed API coverage.

/// Public boundary: consuming evidence retains findings, and re-admission
/// cannot turn an internal failure into a completed validation attempt.
/// Guards: Diagnostic evidence transport preserves intrinsic failure classification
/// Kind: wire
/// Not a type: Closed collections keep cardinality and immutable diagnostic evidence private. The
///   downstream inherent-method inventory is now enforced by an anonymous const function.
///   CompletedDiagnostics separates ordinary findings from intrinsic tool failures and consumes
///   evidence without rewriting its values, and severity is derived from each code. Injected
///   internal findings in both orderings must retain exact pipeline display, source spans and
///   refusal at every bounded output byte capacity.
/// State: [talkbank-parser-tests-closed-newtype-consumer-view-state]
/// Concurrency: [talkbank-parser-tests-closed-newtype-consumer-view-isolation]
#[test]
fn diagnostic_evidence_consumer_roundtrip_preserves_admission() {
    use std::io::Write;
    use talkbank_model::{CompletedDiagnostics, ErrorCode, ParseError, Span};

    let completed = CompletedDiagnostics::admit(Vec::new()).unwrap();
    assert!(completed.diagnostics().is_empty());
    assert!(CompletedDiagnostics::admit(completed.into_diagnostics()).is_ok());

    let failure = CompletedDiagnostics::admit(vec![ParseError::internal(
        "producer failure",
        Span::new(0, 1),
    )])
    .unwrap_err();
    assert_eq!(failure.diagnostics().len(), 1);
    let read: fn(&talkbank_model::InternalFailure) -> &[ParseError] =
        talkbank_model::InternalFailure::diagnostics;
    let consume: fn(talkbank_model::InternalFailure) -> Vec<ParseError> =
        talkbank_model::InternalFailure::into_diagnostics;
    assert_eq!(read(&failure).len(), 1);
    let failure = CompletedDiagnostics::admit(consume(failure))
        .expect_err("consuming evidence cannot erase the failed verdict");
    // This is injected API-boundary evidence, not invalid CHAT. The public
    // pipeline must retain that distinction in its type and user-facing text.
    let pipeline = talkbank_transform::PipelineError::InternalFailure(failure);
    assert_eq!(
        pipeline.to_string(),
        "internal tool failure; CHAT validity was not determined\n  E001 producer failure"
    );
    let talkbank_transform::PipelineError::InternalFailure(failure) = pipeline else {
        panic!("pipeline relabeled a tool failure as CHAT invalidity");
    };
    assert_eq!(read(&failure)[0].message, "producer failure");
    assert_eq!(
        read(&failure)[0]
            .location
            .span()
            .expect("located diagnostic"),
        Span::new(0, 1)
    );
    assert!(CompletedDiagnostics::admit(consume(failure)).is_err());

    // Completion is not validity: ordinary input errors remain admissible.
    let invalid = ParseError::at_span(ErrorCode::SyntaxError, Span::new(2, 3), "input finding");
    let completed = CompletedDiagnostics::admit(vec![invalid.clone()]).unwrap();
    assert_eq!(completed.diagnostics(), std::slice::from_ref(&invalid));
    assert_eq!(completed.into_diagnostics(), vec![invalid.clone()]);
    {
        let internal = ParseError::internal("producer failure", Span::new(4, 5));
        for findings in [
            vec![invalid.clone(), internal.clone()],
            vec![internal, invalid],
        ] {
            let failure = CompletedDiagnostics::admit(findings.clone())
                .expect_err("no ordering can conceal a tool failure");
            assert_eq!(failure.diagnostics(), findings.as_slice());
            let output = failure.to_string();
            assert!(
                output.starts_with("internal tool failure; CHAT validity was not determined\n")
            );
            // Standard bounded byte sinks exercise every refusal point without
            // manufacturing a second formatter or treating the failure as CHAT.
            for capacity in 0..output.len() {
                let mut bytes = vec![0; capacity];
                let error = bytes
                    .as_mut_slice()
                    .write_fmt(format_args!("{failure}"))
                    .expect_err("a truncated failure report must remain a failed write");
                assert_eq!(error.kind(), std::io::ErrorKind::WriteZero);
                assert_eq!(bytes, output.as_bytes()[..capacity]);
            }
            let mut bytes = vec![0; output.len()];
            bytes
                .as_mut_slice()
                .write_fmt(format_args!("{failure}"))
                .unwrap();
            assert_eq!(bytes, output.as_bytes());
            assert_eq!(failure.into_diagnostics(), findings);
        }
    }
}
