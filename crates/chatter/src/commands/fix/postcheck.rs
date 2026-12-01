//! A byte-verified candidate becomes an application result only after policy checks.

use std::collections::HashMap;
use talkbank_model::{
    CompletedDiagnostics, ErrorCode, ErrorCollector, InternalFailure, ParseError, ParseErrors,
    SourceParseAttempt, Span,
};
use talkbank_parser::TreeSitterParser;
use talkbank_transform::splice::{
    ByteVerifiedSplice, EditProvenance, FixDiagnosis, VerifiedRepairs,
};

/// The only text-bearing success this command may offer to its write branch.
#[derive(Debug)]
pub(in crate::commands) struct PostCheckedFix<'source> {
    verified: VerifiedRepairs<'source>,
}

impl PostCheckedFix<'_> {
    pub(in crate::commands) fn text(&self) -> &str {
        self.verified.bytes().text()
    }
    pub(super) fn edit_count(&self) -> usize {
        self.verified.bytes().plan().sites().len()
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum FixVerificationError {
    #[error("the repaired text did not produce a model when reparsed: {0}")]
    Unbuildable(ParseErrors),
    #[error(transparent)]
    Internal(#[from] InternalFailure),

    #[error("{code} still fires at its fix site after re-parsing the result")]
    TargetedCodeStillFires { code: ErrorCode },
    #[error(
        "re-parsing the result found {code} {after} time(s), up from {before} time(s) in the original file"
    )]
    CodeCountIncreased {
        code: ErrorCode,
        before: usize,
        after: usize,
    },
}

/// Post-repair geometry distinguishes a diagnostic point or deletion seam from covered bytes.
#[derive(Clone, Copy)]
enum OutputSite {
    Point(usize),
    Bytes(Span),
}

impl From<Span> for OutputSite {
    fn from(span: Span) -> Self {
        if span.is_empty() {
            Self::Point(span.start())
        } else {
            Self::Bytes(span)
        }
    }
}

impl OutputSite {
    fn meets(self, reported: Self) -> bool {
        match (self, reported) {
            (Self::Point(first), Self::Point(second)) => first == second,
            (Self::Point(point), Self::Bytes(bytes)) | (Self::Bytes(bytes), Self::Point(point)) => {
                bytes.contains_offset(point)
            }
            (Self::Bytes(first), Self::Bytes(second)) => first.overlaps(second),
        }
    }
}

/// Only the diagnosis-associated result can become an application receipt.
pub(super) fn verify_fix_result<'source>(
    parser: &TreeSitterParser,
    verified: VerifiedRepairs<'source>,
) -> Result<PostCheckedFix<'source>, FixVerificationError> {
    check_fix_result(parser, verified.bytes(), verified.diagnosis())?;
    Ok(PostCheckedFix { verified })
}

/// Policy/byte boundary checks. This function can issue no application result;
/// adversarial tests supply raw byte-verified candidates and an actual diagnosis.
pub(super) fn check_fix_result(
    parser: &TreeSitterParser,
    verified: &ByteVerifiedSplice<'_>,
    diagnosis: &FixDiagnosis<'_>,
) -> Result<(), FixVerificationError> {
    let codes_before = code_counts(diagnosis.diagnostics());
    let (outcome, parsed) = SourceParseAttempt::parse(parser, verified.text()).into_report();
    let mut diagnostics_after = CompletedDiagnostics::admit(parsed)?.into_diagnostics();
    let Some(mut reparsed) = outcome.into_option() else {
        return Err(FixVerificationError::Unbuildable(ParseErrors::from(
            diagnostics_after,
        )));
    };
    let sink = ErrorCollector::new();
    reparsed.report(diagnosis.policy(), &sink, diagnosis.name());
    diagnostics_after.extend(CompletedDiagnostics::admit(sink.into_vec())?.into_diagnostics());
    let codes_after = code_counts(&diagnostics_after);
    for (code, after_count) in &codes_after {
        // Absence in a full diagnostic multiset means zero occurrences.
        let before_count = codes_before.get(code).copied().unwrap_or(0);
        if *after_count > before_count {
            return Err(FixVerificationError::CodeCountIncreased {
                code: *code,
                before: before_count,
                after: *after_count,
            });
        }
    }
    let normalized_media = std::cell::OnceCell::new();
    for (code, fix_site) in
        verified
            .plan()
            .sites()
            .iter()
            .filter_map(|edit| match edit.provenance() {
                EditProvenance::Diagnostic(code) => Some((*code, OutputSite::from(edit.spliced()))),
                EditProvenance::Transform(_) => None,
            })
    {
        // Content repair cannot rename the stored transcript. Keep the existing
        // W109 exception only when its media token is already normalized.
        if code == ErrorCode::MediaFilenameNonCanonicalUnicode
            && normalized_media
                .get_or_init(|| {
                    reparsed
                        .document()
                        .media_header()
                        .filter(|media| !media.filename.needs_unicode_normalization())
                })
                .is_some()
        {
            continue;
        }
        // A same-code diagnostic with no location cannot be shown to lie
        // elsewhere, so it counts against the fix rather than for it.
        if diagnostics_after.iter().any(|d| {
            d.code == code
                && d.location
                    .span()
                    .is_none_or(|span| fix_site.meets(span.into()))
        }) {
            return Err(FixVerificationError::TargetedCodeStillFires { code });
        }
    }
    Ok(())
}

/// Count the complete multiset, not only selected or distinct codes.
fn code_counts(diagnostics: &[ParseError]) -> HashMap<ErrorCode, usize> {
    let mut counts = HashMap::new();
    for diagnostic in diagnostics {
        *counts.entry(diagnostic.code).or_insert(0) += 1;
    }
    counts
}
