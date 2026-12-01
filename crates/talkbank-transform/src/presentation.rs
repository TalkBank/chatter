//! Which computed diagnostics are SHOWN. Never what the validator computes.
//!
//! [`SuppressedCodes`] is the suppression a user expresses with `--suppress`.
//! It is applied to diagnostics that already exist, at the boundary where a
//! run hands its results to a renderer, so it can change what a reader sees
//! and never what the validator did.
//!
//! It hides findings; it never relabels them. A diagnostic's severity is a
//! function of its code's registry kind
//! ([`talkbank_model::ParseError::severity`]), the one table every surface
//! shows, so there is no severity here to raise or lower.
//!
//! # Why this lives in `talkbank-transform` and not in `talkbank-model`
//!
//! It is deliberately UNREACHABLE from `talkbank-cache`. The validation cache
//! key is derived from [`talkbank_model::RuleSelection`] alone; v0.6.0 derived
//! it from a struct that also held these presentation settings, which gave
//! every distinct `--suppress` list its own private cache and re-validated a
//! 106,000-file corpus from cold on the second run. A doc comment saying
//! "don't fold presentation into the key" is the kind of rule that loses to an
//! affordance. `talkbank-transform` depends on `talkbank-cache`, so the cache
//! crate cannot name this type without a dependency cycle: a future attempt to
//! fold a presentation setting into the cache key is a compile error about an
//! unreachable type rather than a silent 200x slowdown.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use talkbank_model::{ErrorCode, ParseError};

/// The error codes a reader is not shown: the `--suppress` values, sorted by
/// code and each once.
///
/// # The defining property
///
/// **Nothing here can change which diagnostics the validator computes, or
/// what any of them says.** It drops already-computed diagnostics of the
/// named codes and lets every other one through unchanged. A setting that
/// would change what gets computed is rule SELECTION and belongs in
/// [`talkbank_model::RuleSelection`], which is the type the cache key is
/// derived from.
///
/// Built only by [`Self::of`] (or [`Default`], which suppresses nothing), so
/// "sorted, without repeats" is how the value was made.
///
/// # Example
///
/// ```
/// use talkbank_transform::SuppressedCodes;
/// use talkbank_model::ErrorCode;
///
/// let suppressed = SuppressedCodes::of(&[ErrorCode::InvalidOverlapIndex]);
/// assert!(suppressed.hides(ErrorCode::InvalidOverlapIndex));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SuppressedCodes(Vec<ErrorCode>);

impl SuppressedCodes {
    /// Suppress the codes `named`, in any order and with repeats.
    pub fn of(named: &[ErrorCode]) -> Self {
        let mut codes = named.to_vec();
        codes.sort_unstable_by_key(|code| code.as_str());
        codes.dedup();
        Self(codes)
    }

    /// The suppressed codes, sorted by code, each once.
    pub fn codes(&self) -> &[ErrorCode] {
        &self.0
    }

    /// Whether nothing is suppressed, so every computed diagnostic is shown.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether diagnostics of `code` are hidden from the reader.
    ///
    /// The diagnostic is still COMPUTED; it is dropped on the way to the
    /// reader. That distinction is what lets one cache serve suppressed and
    /// unsuppressed runs alike.
    pub fn hides(&self, code: ErrorCode) -> bool {
        self.0
            .binary_search_by_key(&code.as_str(), |held| held.as_str())
            .is_ok()
    }

    /// The diagnostics of a whole computed set that a reader is shown, in
    /// their order and unchanged.
    ///
    /// Consumes its input rather than borrowing it: the caller has already
    /// derived everything only the COMPLETE set can answer (the cached fact,
    /// the run's tallies), and what remains is the reader's view. Keeping both
    /// alive would invite a later reader to ask the presented set a question it
    /// cannot answer.
    pub fn apply_all(&self, mut diagnostics: Vec<ParseError>) -> Vec<ParseError> {
        if !self.is_empty() {
            diagnostics.retain(|diagnostic| !self.hides(diagnostic.code));
        }
        diagnostics
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::{DiagnosticLocation, ErrorContext};

    /// Builds a diagnostic to push through a suppression.
    fn make_test_error(code: ErrorCode) -> ParseError {
        ParseError::new(
            code,
            DiagnosticLocation::at_offset(0),
            ErrorContext::new("test", talkbank_model::Span::new(0, 4), "test"),
            "Test error",
        )
    }

    /// Guards: suppression admission sorts and deduplicates once, suppresses nothing by default,
    ///   and answers membership for every held code.
    /// Kind: boundary
    /// Not a type: SuppressedCodes owns sorted unique ErrorCode values; runtime caller
    ///   collections may repeat or reorder valid code values.
    /// State: none
    /// Concurrency: none
    #[test]
    fn suppressed_codes_are_sorted_once() {
        assert!(
            SuppressedCodes::default().is_empty(),
            "nothing suppressed by default"
        );
        let mixed = SuppressedCodes::of(&[
            ErrorCode::UnparsableContent,
            ErrorCode::IllegalUntranscribed,
            ErrorCode::UnparsableContent,
        ]);
        assert_eq!(
            mixed.codes(),
            [
                ErrorCode::IllegalUntranscribed,
                ErrorCode::UnparsableContent
            ]
        );
        assert!(mixed.hides(ErrorCode::UnparsableContent));
        assert!(mixed.hides(ErrorCode::IllegalUntranscribed));
        assert!(!mixed.hides(ErrorCode::UnknownAnnotation));
    }

    /// Guards: Diagnostic batch presentation retains selected order and payload identity.
    /// Kind: contract
    /// Not a type: SuppressedCodes holds the hidden codes and applies them to actual supplied
    ///   diagnostic values. Three actual diagnostic values must yield the first and third in order
    ///   after hiding the middle code.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_batch_keeps_everything_not_suppressed() {
        let suppressed = SuppressedCodes::of(&[ErrorCode::InvalidOverlapIndex]);
        let kept = [
            make_test_error(ErrorCode::IllegalUntranscribed),
            make_test_error(ErrorCode::UnknownAnnotation),
        ];
        let shown = suppressed.apply_all(vec![
            kept[0].clone(),
            make_test_error(ErrorCode::InvalidOverlapIndex),
            kept[1].clone(),
        ]);
        assert_eq!(shown, kept, "only the suppressed code is dropped");
    }
}
