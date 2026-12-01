//! Filename comparison for a located media declaration.

use std::borrow::Cow;

/// A canonical-equivalence warning always identifies a noncanonical side.
enum NonCanonicalNames {
    Media,
    Transcript,
    Both,
}

/// How the two names compare in letter case once both are NFC.
enum CaseSpelling {
    Identical,
    /// Equal only under ASCII case folding.
    Differs,
}

/// Which original names match, carrying any canonical spelling needed for
/// diagnostic advice. A retained owned name is evidence of a normalization.
enum MediaNameComparison<'name> {
    Mismatch,
    ExactCanonical,
    ExactNonCanonical(String),
    Equivalent {
        media_nfc: Cow<'name, str>,
        transcript_nfc: Cow<'name, str>,
        case: CaseSpelling,
    },
}

impl<'name> MediaNameComparison<'name> {
    fn compare(media: &'name str, transcript: &'name str) -> Self {
        fn nfc_name(name: &str) -> Cow<'_, str> {
            use unicode_normalization::{UnicodeNormalization, is_nfc};
            if is_nfc(name) {
                Cow::Borrowed(name)
            } else {
                Cow::Owned(name.nfc().collect())
            }
        }

        if media == transcript {
            return match nfc_name(media) {
                Cow::Borrowed(_) => Self::ExactCanonical,
                Cow::Owned(normalized) => Self::ExactNonCanonical(normalized),
            };
        }
        let media_nfc = nfc_name(media);
        let transcript_nfc = nfc_name(transcript);
        let case = if media_nfc == transcript_nfc {
            CaseSpelling::Identical
        } else if media_nfc.eq_ignore_ascii_case(&transcript_nfc) {
            CaseSpelling::Differs
        } else {
            return Self::Mismatch;
        };
        Self::Equivalent {
            media_nfc,
            transcript_nfc,
            case,
        }
    }
}

/// E531 / W109 / W110: validate `@Media` filename against the caller-provided
/// file basename.
pub(super) fn check_media_filename_match(
    media: &MediaNameSite<'_>,
    file_name: &str,
    errors: &impl crate::ErrorSink,
) {
    use crate::ErrorCode;

    // CLAN exempts remote URL media references from the filename-match rule
    // (verified against real CLAN: `@Media: "https://..."` yields no CHECK
    // 157), so a URL points at remote media and a local-basename match is
    // meaningless. The "is this a URL" decision lives on the MediaFilename
    // newtype, not inline here.
    if media.header.filename.is_remote_url() {
        return;
    }

    match MediaNameComparison::compare(media.name(), file_name) {
        MediaNameComparison::Mismatch => errors.report(
            media
                .diagnostic(
                    ErrorCode::MediaFilenameMismatch,
                    format!(
                        "Media filename '{}' does not match file name '{}' (case-insensitive comparison)",
                        media.name(),
                        file_name
                    ),
                )
                .with_suggestion(match media.renamed_to(file_name) {
                    Ok(header) => format!("Update @Media header to: {header}"),
                    Err(unwritable) => format!(
                        "Rename the transcript or the recording so their names match: '{file_name}' cannot be an @Media name ({unwritable})"
                    ),
                }),
        ),
        MediaNameComparison::ExactCanonical => {}
        MediaNameComparison::ExactNonCanonical(normalized) => {
            errors.report(media.noncanonical(&normalized, &normalized, NonCanonicalNames::Both));
        }
        MediaNameComparison::Equivalent {
            media_nfc,
            transcript_nfc,
            case,
        } => {
            if let CaseSpelling::Differs = case {
                errors.report(media.case_differs(file_name, &transcript_nfc));
            }
            let sides = match (&media_nfc, &transcript_nfc) {
                (Cow::Borrowed(_), Cow::Borrowed(_)) => None,
                (Cow::Owned(_), Cow::Borrowed(_)) => Some(NonCanonicalNames::Media),
                (Cow::Borrowed(_), Cow::Owned(_)) => Some(NonCanonicalNames::Transcript),
                (Cow::Owned(_), Cow::Owned(_)) => Some(NonCanonicalNames::Both),
            };
            if let Some(sides) = sides {
                errors.report(media.noncanonical(&media_nfc, &transcript_nfc, sides));
            }
        }
    }
}

/// The first `@Media` header's name, as the three filename diagnostics
/// report it: one place builds the shared location and context.
pub(super) struct MediaNameSite<'a> {
    /// The checked header, whole, so a suggested repair keeps its media type
    /// and status and changes only the name.
    header: &'a crate::model::MediaHeader,
    location: crate::Location,
}

impl<'a> MediaNameSite<'a> {
    pub(super) const fn new(
        header: &'a crate::model::MediaHeader,
        location: crate::Location,
    ) -> Self {
        Self { header, location }
    }

    /// The header's media name.
    fn name(&self) -> &str {
        self.header.filename.as_str()
    }

    /// The same header with only its name replaced, written by the canonical
    /// writer: the repair a suggestion offers. Refused when `name` cannot be
    /// written as an `@Media` name.
    fn renamed_to(
        &self,
        name: &str,
    ) -> Result<crate::model::MediaHeader, crate::model::MediaFilenameError> {
        Ok(self
            .header
            .with_filename(crate::model::MediaFilename::parse(name)?))
    }

    fn diagnostic(&self, code: crate::ErrorCode, message: String) -> crate::ParseError {
        use crate::{DiagnosticLocation, ErrorContext, ParseError};

        ParseError::new(
            code,
            DiagnosticLocation::from(self.location),
            ErrorContext::new(
                self.name(),
                crate::Span::new(0, self.name().len()),
                "media_filename",
            ),
            message,
        )
    }

    /// W110: the names differ only in ASCII letter case. The suggestion uses
    /// the transcript name's NFC spelling.
    fn case_differs(&self, file_name: &str, transcript_nfc: &str) -> crate::ParseError {
        let name = self.name();
        let repair = match self.renamed_to(transcript_nfc) {
            Ok(header) => format!("update @Media to \"{header}\" or rename the transcript"),
            Err(unwritable) => format!(
                "rename the transcript ('{transcript_nfc}' cannot be an @Media name: {unwritable})"
            ),
        };
        self.diagnostic(
            crate::ErrorCode::MediaFilenameCaseDiffers,
            format!(
                "Media filename '{name}' differs from file name '{file_name}' only in letter case. The names must match exactly: a case-insensitive filesystem finds the recording either way, a case-sensitive one does not."
            ),
        )
        .with_suggestion(format!(
            "Make the names identical: {repair}, and give the recording the same spelling."
        ))
    }

    /// W109: the names are canonically equal but not both spelled in NFC.
    fn noncanonical(
        &self,
        media_nfc: &str,
        transcript_nfc: &str,
        sides: NonCanonicalNames,
    ) -> crate::ParseError {
        let media_advice = format!(
            "The @Media name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); use \"{media_nfc}\"."
        );
        let file_advice = format!(
            "The file name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); rename it to \"{transcript_nfc}.cha\" using the standard spelling."
        );
        let (message, suggestion) = match sides {
            NonCanonicalNames::Both => (
                format!("{media_advice} {file_advice}"),
                "Run chatter fix --code W109 --apply <file> to update @Media; separately rename the file using the standard spelling. The fix does not rename files.",
            ),
            NonCanonicalNames::Media => (
                media_advice,
                "Run chatter fix --code W109 --apply <file> to update only the @Media name.",
            ),
            NonCanonicalNames::Transcript => (
                file_advice,
                "Rename the file using a tool that preserves the standard spelling; chatter fix does not rename files. Do not use Finder for this normalization repair.",
            ),
        };
        self.diagnostic(crate::ErrorCode::MediaFilenameNonCanonicalUnicode, message)
            .with_suggestion(suggestion)
    }
}
