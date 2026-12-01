//! The write gate: verify a spliced result before it ever reaches disk.
//!
//! [`verify_splice`] walks the GAPS between the recorded [`SpliceEdit`]s (the
//! untouched original text) and each edit's own replacement region,
//! comparing those bytes directly against `spliced`. Any byte that differs
//! outside what the edits actually asked to change is refused, with the
//! offset of the first such difference. This is the last typed check
//! between "here is a set of edits and a resulting string" and "this is
//! safe to write to a contributor's transcript".
//!
//! # Gap-walk, not re-apply-and-compare
//!
//! chatter runs over corpora of six figures of files. Rebuilding a second
//! copy of every fixed file (via [`crate::splice::apply_edits`])
//! just to diff it against the copy already in hand is a real, avoidable
//! per-file cost at that scale, not a style question; a prior release had
//! to be pulled for a per-file cost that was quadratic at that scale. The
//! gap-walk makes no second allocation: it reads bytes directly out of
//! `original` and `spliced` using the same edit-to-span mapping
//! ([`crate::splice::mapped_edit_sites`]) that
//! [`crate::splice::apply_edits`] itself builds its output
//! from, so the two computations cannot drift apart, and `chatter fix`'s
//! post-splice re-check shares the same mapping rather than folding its
//! own copy of the cumulative-delta arithmetic.
//!
//! # This is necessary, not sufficient
//!
//! Byte identity outside the applied spans proves the splice mechanism did
//! only what it was told to do. It proves nothing about whether what it was
//! told to do was CORRECT. On 2026-05-06 a batch rewriter in this codebase
//! damaged 440 files and 679 utterances; only 5 of those were even
//! detectable by re-validating the result afterwards, because the rest were
//! structurally valid CHAT that said something different from, or nothing
//! like, what the transcript originally said. A gate that only checks "did
//! the bytes I did not touch survive" and "does the result still validate"
//! would have waved every one of those 674 undetected files straight
//! through.
//!
//! That incident is why [`crate::splice::BatchSafety`] gates the DEFAULT write set
//! in `chatter fix` (mechanical fixes only, unattended; semantic fixes
//! require a human to name the code; ambiguous fixes are never
//! batch-applied) instead of this gate, or the diagnostic re-check layered
//! on top of it in `chatter fix`, carrying the whole load. Read this module
//! as one necessary tripwire in a chain, never as proof of correctness on
//! its own.
//!
//! # Carrying a verified result
//!
//! [`MappedPlan::apply_verified`] consumes the source-bound mapping and
//! returns [`ByteVerifiedSplice`]. The CLI retains that receipt through its
//! diagnostic post-check before application. [`apply_edits_verified`] is an
//! intentional plain-text convenience that discards the receipt; independent
//! [`verify_splice`] compares an externally assembled candidate.

use super::{MappedPlan, SpliceEdit, SpliceError, mapped_edit_sites};

/// Candidate bytes verified against their producer-owned source and mapping.
///
/// This is byte fidelity, not health, catalog policy, semantic correctness or
/// CLI post-check authority. Read-only text access does not issue another receipt.
///
/// Every field is private, so no caller outside the crate can write the
/// literal, even with a value for each field (E0451, a private field):
///
/// Guards: byte-verification authority requires the producer-owned mapping and checked bytes.
/// Kind: contract
/// Not a type: this compiler control pins a public capability restriction because the external struct-literal caller must remain rejected as the receipt representation evolves.
/// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0451
/// use talkbank_transform::splice::ByteVerifiedSplice;
/// let forged: ByteVerifiedSplice<'static> = ByteVerifiedSplice {
///     plan: todo!(),
///     text: String::new(),
/// };
/// ```
#[derive(Debug)]
pub struct ByteVerifiedSplice<'source> {
    plan: MappedPlan<'source>,
    text: String,
}

impl<'source> ByteVerifiedSplice<'source> {
    /// The verified candidate text.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// The retained original source and its computed sites.
    pub fn plan(&self) -> &MappedPlan<'source> {
        &self.plan
    }
    /// Discard the receipt and return plain text for intentional low-level use.
    pub fn into_text(self) -> String {
        self.text
    }
}

impl std::ops::Deref for ByteVerifiedSplice<'_> {
    type Target = str;
    fn deref(&self) -> &str {
        self.text()
    }
}

impl<'source> MappedPlan<'source> {
    /// Consume the producer's mapping, assemble once and verify those bytes.
    pub fn apply_verified(self) -> Result<ByteVerifiedSplice<'source>, GateError> {
        let assembled = self.assemble();
        verify_splice_mapped(&assembled.plan, &assembled.text)?;
        Ok(ByteVerifiedSplice {
            plan: assembled.plan,
            text: assembled.text,
        })
    }
}

/// Why a spliced result was refused before it reached disk.
#[derive(Debug, thiserror::Error)]
pub enum GateError {
    /// The spliced text differs from the original somewhere outside the
    /// spans that were deliberately replaced.
    #[error(
        "spliced output differs from the original outside the applied spans (first difference at byte {offset})"
    )]
    UnexpectedChangeOutsideSpans {
        /// Byte offset of the first unexpected difference.
        offset: usize,
    },
    /// Re-applying the recorded edits did not reproduce the spliced text at
    /// all: the engine itself refused the edit set.
    #[error("could not reproduce the spliced output from the recorded edits: {source}")]
    NotReproducible {
        /// The underlying splice failure.
        #[from]
        source: SpliceError,
    },
}

/// Verify that `spliced` is exactly what applying `applied` to `original`
/// produces, and nothing else.
///
/// This is a re-derivation, not a trust of the caller's bookkeeping: the
/// edit-to-span mapping is recomputed from `original` and `applied` from
/// scratch (see the module docs for why that mapping is walked directly
/// rather than materialized into a second copy of the file), and every
/// byte it implies is compared against `spliced`. A caller that assembled
/// `spliced` some other way (a bug in the pipeline that produced it, a
/// future refactor that separates "compute the edits" from "compute the
/// text" and lets the two drift) is caught here rather than trusted.
///
/// See the module docs for what this check does NOT prove.
///
/// This independent comparison computes one source-bound mapping. The owned
/// [`MappedPlan::apply_verified`] path already retains that mapping for both
/// assembly and verification, and does not run the fold again.
pub fn verify_splice(
    original: &str,
    spliced: &str,
    applied: &[SpliceEdit],
) -> Result<(), GateError> {
    let plan = mapped_edit_sites(original, applied)?;
    verify_splice_mapped(&plan, spliced)
}

/// Check candidate assembly against the producer-owned source and mapping.
/// No independently replaceable original/source-sites pair is accepted.
fn verify_splice_mapped(plan: &MappedPlan<'_>, spliced: &str) -> Result<(), GateError> {
    let original = plan.source();
    let mapped = plan.sites();
    let original_bytes = original.as_bytes();
    let spliced_bytes = spliced.as_bytes();

    let mut original_cursor = 0usize;
    let mut spliced_cursor = 0usize;

    for edit in mapped {
        // The untouched gap since the previous edit (or the start of the
        // file): must survive byte-for-byte. `original` is trusted here
        // (its bounds were already validated against these exact offsets by
        // `mapped_edit_sites`), so this slice never panics. The candidate
        // comparison limits reads to the available bytes.
        let gap = &original_bytes[original_cursor..edit.original().start()];
        if let Some(offset) = first_mismatch(gap, spliced_bytes, spliced_cursor) {
            return Err(GateError::UnexpectedChangeOutsideSpans { offset });
        }

        // The edit's own region: must read back exactly the replacement
        // text that was asked for.
        let replacement = edit.replacement().as_str().as_bytes();
        if let Some(offset) = first_mismatch(replacement, spliced_bytes, edit.spliced().start()) {
            return Err(GateError::UnexpectedChangeOutsideSpans { offset });
        }

        original_cursor = edit.original().end();
        spliced_cursor = edit.spliced().end();
    }

    // The tail after the last edit (or the whole file, if there were none).
    let tail = &original_bytes[original_cursor..];
    if let Some(offset) = first_mismatch(tail, spliced_bytes, spliced_cursor) {
        return Err(GateError::UnexpectedChangeOutsideSpans { offset });
    }

    // `first_mismatch` compares only the expected bytes. Check the final
    // length to detect a surplus suffix.
    let expected_len = spliced_cursor + tail.len();
    if spliced_bytes.len() != expected_len {
        return Err(GateError::UnexpectedChangeOutsideSpans {
            offset: expected_len,
        });
    }

    Ok(())
}

/// Splice raw candidates and return byte-verified plain text.
///
/// This intentional low-level text operation discards the mapping receipt. Use
/// [`MappedPlan::apply_verified`] to carry it into a subsequent typed transition.
///
/// Computes one mapping and passes its owner through assembly and verification.
pub fn apply_edits_verified(source: &str, edits: &[SpliceEdit]) -> Result<String, GateError> {
    Ok(mapped_edit_sites(source, edits)?
        .apply_verified()?
        .into_text())
}

/// Compare `expected` byte-for-byte against `spliced` starting at
/// `spliced_at`. Returns the offset (in `spliced`-text coordinates) of the
/// first mismatching byte, or `None` if `spliced` supplies exactly
/// `expected` at that position.
///
/// Compare the available common prefix in bulk. Only unequal prefixes need
/// a byte-by-byte search. An equal prefix followed by missing bytes reports
/// the first missing byte. An empty expected segment needs no candidate bytes.
fn first_mismatch(expected: &[u8], spliced: &[u8], spliced_at: usize) -> Option<usize> {
    let Some(available) = spliced.get(spliced_at..) else {
        return (!expected.is_empty()).then_some(spliced_at);
    };
    let shared_len = expected.len().min(available.len());
    let wanted = &expected[..shared_len];
    let actual = &available[..shared_len];

    if wanted == actual {
        return (shared_len < expected.len()).then_some(spliced_at + shared_len);
    }

    wanted
        .iter()
        .zip(actual)
        .position(|(want, got)| want != got)
        .map(|index| spliced_at + index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::errors::Span;

    use super::super::engine::{EditProvenance, EditTarget, Replacement, TransformName};

    /// Builds the single `xx` (6..8) -> `xxx` replacement edit these
    /// fixtures share, against `"*CHI:\txx and yy .\n"`.
    fn xx_to_xxx_edit() -> SpliceEdit {
        SpliceEdit::new(
            EditTarget::Replace(Span::new(6, 8)),
            Replacement::new("xxx"),
            EditProvenance::Transform(TransformName::new("test")),
        )
    }

    /// Guards: An external candidate matching a single requested replacement passes byte
    ///   verification.
    /// Kind: boundary
    /// Not a type: MappedPlan binds edit sites to the original source, and ByteVerifiedSplice
    ///   privately retains the successfully checked mapping/text pair. Independent verify_splice
    ///   deliberately accepts externally assembled raw candidate bytes, whose fidelity the producer
    ///   receipt cannot establish. The supplied xx-to-xxx candidate must preserve the unchanged and
    ///   yy tail exactly.
    /// State: none
    /// Concurrency: none
    #[test]
    fn gate_accepts_a_faithful_splice() -> Result<(), GateError> {
        let original = "*CHI:\txx and yy .\n";
        let spliced = "*CHI:\txxx and yy .\n";
        let applied = vec![xx_to_xxx_edit()];
        verify_splice(original, spliced, &applied)
    }

    /// An edit set that the engine itself refuses (here: a target past the
    /// end of the source) must surface as `NotReproducible`, not panic and
    /// not silently report a byte mismatch instead.
    /// Guards: An unmappable raw edit cannot gain a verified candidate result.
    /// Kind: boundary
    /// Not a type: MappedPlan binds edit sites to the original source, and ByteVerifiedSplice
    ///   privately retains the successfully checked mapping/text pair. Independent verify_splice
    ///   deliberately accepts externally assembled raw candidate bytes, whose fidelity the producer
    ///   receipt cannot establish. The supplied 100..102 edit outside the source must produce
    ///   NotReproducible.
    /// State: none
    /// Concurrency: none
    #[test]
    fn gate_reports_engine_refusal_as_not_reproducible() {
        let original = "*CHI:\txx .\n";
        let out_of_bounds = SpliceEdit::new(
            EditTarget::Replace(Span::new(100, 102)),
            Replacement::new("xxx"),
            EditProvenance::Transform(TransformName::new("test")),
        );
        let result = verify_splice(original, original, &[out_of_bounds]);
        assert!(
            matches!(result, Err(GateError::NotReproducible { .. })),
            "got {result:?}"
        );
    }

    /// Two edits over `"*CHI:\txx and yy .\n"`: `xx` (6..8) and `yy`
    /// (13..15), each tripled. Exercises the gap-walk across the untouched
    /// region BETWEEN two edits, not just the tail after the last one.
    fn two_edits() -> Vec<SpliceEdit> {
        vec![
            xx_to_xxx_edit(),
            SpliceEdit::new(
                EditTarget::Replace(Span::new(13, 15)),
                Replacement::new("yyy"),
                EditProvenance::Transform(TransformName::new("test")),
            ),
        ]
    }

    /// Guards: An externally assembled candidate can faithfully apply multiple length-changing
    ///   edits.
    /// Kind: boundary
    /// Not a type: MappedPlan binds edit sites to the original source, and ByteVerifiedSplice
    ///   privately retains the successfully checked mapping/text pair. Independent verify_splice
    ///   deliberately accepts externally assembled raw candidate bytes, whose fidelity the producer
    ///   receipt cannot establish. The supplied xx/yy-to-xxx/yyy candidate must satisfy the source
    ///   gap and replacement mapping.
    /// State: none
    /// Concurrency: none
    #[test]
    fn gate_accepts_a_faithful_multi_edit_splice() -> Result<(), GateError> {
        let original = "*CHI:\txx and yy .\n";
        let spliced = "*CHI:\txxx and yyy .\n";
        verify_splice(original, spliced, &two_edits())
    }

    /// Guards: An external splice refusal points to the first wrong, missing or extra byte.
    /// Kind: boundary
    /// Not a type: MappedPlan binds admitted edit ranges to the original source.
    ///   Arbitrary candidate text still arrives at the verifier, so its untouched
    ///   prefix, inter-edit gap, replacement and tail must be compared in order.
    ///   A shorter candidate can differ before its first missing byte.
    /// State: none
    /// Concurrency: none
    #[test]
    fn gate_reports_the_first_external_difference() {
        let original = "*CHI:\txx and yy .\n";
        let applied = two_edits();
        for (candidate, offset) in [
            ("*MHI:\txxx and yyy .\n", 1),
            ("*CHI:\txxx xnd yyy .\n", 10),
            ("*CHI:\txxx and zzz .\n", 14),
            ("*CHI:\txxx and yyy ?\n", 18),
            ("*CHI:\txxx and y", 15),
            ("*CHI:\txxx and z", 14),
            ("*CHI:\txxx and yyy .\n\n", 20),
        ] {
            assert!(
                matches!(
                    verify_splice(original, candidate, &applied),
                    Err(GateError::UnexpectedChangeOutsideSpans { offset: actual }) if actual == offset
                ),
                "expected first difference at byte {offset} for {candidate:?}"
            );
        }
    }

    /// `apply_edits_verified` is the composed, gated path: it must return
    /// exactly what a faithful `apply_edits` plus a passing `verify_splice`
    /// would.
    /// Guards: The public apply-and-verify adapter emits the intended candidate text.
    /// Kind: boundary
    /// Not a type: MappedPlan binds edit sites to the original source, and ByteVerifiedSplice
    ///   privately retains the successfully checked mapping/text pair. Independent verify_splice
    ///   deliberately accepts externally assembled raw candidate bytes, whose fidelity the producer
    ///   receipt cannot establish. The supplied pair of raw edits must produce the exact
    ///   xx/yy-to-xxx/yyy output bytes through the combined entry point.
    /// State: none
    /// Concurrency: none
    #[test]
    fn apply_edits_verified_returns_the_gated_splice() -> Result<(), GateError> {
        let original = "*CHI:\txx and yy .\n";
        let spliced = apply_edits_verified(original, &two_edits())?;
        assert_eq!(spliced, "*CHI:\txxx and yyy .\n");
        Ok(())
    }
}
