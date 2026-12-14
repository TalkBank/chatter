//! Data models for validation TUI.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use std::path::PathBuf;
use talkbank_model::SourceDiagnostic;

/// A file the TUI lists: one with diagnostics, one that failed without
/// any (it could not be read, its roundtrip failed), or both (a tool
/// failure keeps the diagnostics of its attempt).
#[derive(Debug)]
pub struct FileErrors {
    /// Path to the validated CHAT file.
    pub path: PathBuf,
    evidence: ListedEvidence,
}

/// An entry has a displayed report, a failure without a report, or both.
#[derive(Debug)]
enum ListedEvidence {
    Report {
        transcript: RenderedTranscript,
        failure: Option<FileFailure>,
    },
    Failure(FileFailure),
}

#[derive(Debug)]
struct RenderedTranscript {
    errors: Vec<SourceDiagnostic>,
    source: String,
}

/// One selected diagnostic and the input that supplied its viewer context.
pub(super) struct SelectedDiagnostic<'a> {
    finding: &'a SourceDiagnostic,
    source: &'a str,
}

impl<'a> SelectedDiagnostic<'a> {
    pub(super) const fn finding(&self) -> &'a SourceDiagnostic {
        self.finding
    }

    pub(super) const fn source(&self) -> &'a str {
        self.source
    }
}

impl FileErrors {
    pub(super) fn admit(
        path: PathBuf,
        shown: Option<talkbank_transform::validation_runner::OwnedShownDiagnostics>,
        failure: Option<FileFailure>,
    ) -> Option<Self> {
        let evidence = match shown {
            Some(shown) => {
                let mut display = shown.into_display();
                let transcript = RenderedTranscript {
                    errors: display
                        .by_ref()
                        .map(talkbank_model::NamedDiagnostic::into_diagnostic)
                        .collect(),
                    source: display.into_source(),
                };
                ListedEvidence::Report {
                    transcript,
                    failure,
                }
            }
            None => ListedEvidence::Failure(failure?),
        };
        Some(Self { path, evidence })
    }

    pub(super) fn failure(&self) -> Option<&FileFailure> {
        match &self.evidence {
            ListedEvidence::Report { failure, .. } => failure.as_ref(),
            ListedEvidence::Failure(failure) => Some(failure),
        }
    }

    pub(super) fn errors(&self) -> &[SourceDiagnostic] {
        match &self.evidence {
            ListedEvidence::Report { transcript, .. } => &transcript.errors,
            ListedEvidence::Failure(_) => &[],
        }
    }

    pub(super) fn finding_at(&self, index: usize) -> Option<SelectedDiagnostic<'_>> {
        let ListedEvidence::Report { transcript, .. } = &self.evidence else {
            return None;
        };
        Some(SelectedDiagnostic {
            finding: transcript.errors.get(index)?,
            source: &transcript.source,
        })
    }
}

/// How a file failed beyond its diagnostics: the statuses that fail a run
/// without being diagnostics in a file, so a run over them never looks clean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileFailure {
    /// The file could not be read.
    Unreadable(String),
    /// The file validated but did not write back byte for byte.
    RoundtripFailed(String),
    /// The tool failed; the file's validity is undetermined.
    ToolFailed(String),
}

impl std::fmt::Display for FileFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "Could not read this file: {why}"),
            Self::RoundtripFailed(why) => write!(f, "Roundtrip failed: {why}"),
            Self::ToolFailed(why) => write!(f, "Internal failure (validity undetermined): {why}"),
        }
    }
}
