//! The input files of a command that reads transcripts.
//!
//! Every such command expands its path arguments the same way, through
//! [`super::expand_transcript_arguments`] and [`super::walk_transcripts`],
//! and refuses an incomplete input: an argument or directory entry that
//! cannot be read is reported, and the command stops before processing
//! anything, rather than presenting part of a corpus as the whole of it. The
//! refusal is a value ([`InputRefusal`]); each command reports it and exits at
//! its own boundary. Shared by every binary that reads transcripts (`chatter`
//! and `chatter-languages`), so they read their arguments the same way.

use std::path::{Path, PathBuf};

use talkbank_model::model::NonEmptyVec;

use super::{
    FoundTranscript, StoredTranscript, WalkFailure, expand_transcript_arguments, walk_transcripts,
};

/// Why a command's input cannot be processed.
#[derive(Debug)]
pub enum InputRefusal {
    /// These paths could not be read or named.
    Unreadable(Vec<WalkFailure>),
    /// The arguments named no transcript at all.
    NoTranscripts,
    /// A directory input held no transcript at all (an empty tree, or an
    /// unmounted mount point).
    NoTranscriptsIn(PathBuf),
}

impl std::fmt::Display for InputRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(failures) => {
                for failure in failures {
                    writeln!(f, "{failure}")?;
                }
                write!(
                    f,
                    "{} input path(s) could not be read; nothing was processed",
                    failures.len()
                )
            }
            Self::NoTranscripts => f.write_str("no .cha files found in the provided paths"),
            Self::NoTranscriptsIn(root) => {
                write!(f, "no .cha files found in {}", root.display())
            }
        }
    }
}

impl std::error::Error for InputRefusal {}

/// At least one transcript, each under its stored name: what a command that
/// reads transcripts may process. Built by [`readable_transcripts`].
#[derive(Debug)]
pub struct Transcripts(NonEmptyVec<StoredTranscript>);

impl Transcripts {
    /// The transcripts' paths, for tools that read files by path.
    #[must_use]
    pub fn into_paths(self) -> Vec<PathBuf> {
        self.into_iter().map(StoredTranscript::into_path).collect()
    }
}

impl IntoIterator for Transcripts {
    type Item = StoredTranscript;
    type IntoIter = <NonEmptyVec<StoredTranscript> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// The transcripts named by `paths`, under their stored names: each file
/// argument, and the transcripts under each directory.
///
/// # Errors
/// [`InputRefusal::Unreadable`] when any path could not be read or named,
/// [`InputRefusal::NoTranscripts`] when there is no transcript at all.
pub fn readable_transcripts(paths: &[PathBuf]) -> Result<Transcripts, InputRefusal> {
    let (files, failures) = expand_transcript_arguments(paths).into_parts();
    match failures.is_empty() {
        true => {}
        false => return Err(InputRefusal::Unreadable(failures)),
    }
    NonEmptyVec::try_from(files.into_iter().collect::<Vec<_>>())
        .map(Transcripts)
        .map_err(|_| InputRefusal::NoTranscripts)
}

/// The transcripts under `root`, each with its path relative to `root`: at
/// least one.
///
/// # Errors
/// [`InputRefusal::Unreadable`] when any entry could not be read, and
/// [`InputRefusal::NoTranscriptsIn`] when there is none (an empty tree, or a
/// mount point with nothing mounted), the failure `validate` reports for an
/// input with nothing to validate.
pub fn readable_transcripts_under(
    root: &Path,
) -> Result<NonEmptyVec<FoundTranscript>, InputRefusal> {
    let (found, failures) = walk_transcripts(root).into_parts();
    match failures.is_empty() {
        true => {
            NonEmptyVec::try_from(found).map_err(|_| InputRefusal::NoTranscriptsIn(root.to_owned()))
        }
        false => Err(InputRefusal::Unreadable(failures)),
    }
}
