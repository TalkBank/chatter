//! Explicit external-corpus model survey with complete attempt and publication admission.
//! Ordinary input recovery remains reportable. Producer faults and incomplete
//! source populations refuse publication.

mod parser_attempt;
mod report;

use self::parser_attempt::{ComparisonModels, CompletedParserPair};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use talkbank_model::SemanticEq;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

type Failure = Box<dyn std::error::Error>;

#[derive(serde::Serialize)]
struct Divergence {
    #[serde(rename = "file")]
    path: String,
    #[serde(flatten)]
    kind: DivergenceKind,
}
#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DivergenceKind {
    Re2cRejected,
    SemanticMismatch(FirstDifference),
    InstrumentsDisagree,
}
enum ParseComparison {
    Equivalent,
    Diverged(FirstDifference),
    InstrumentsDisagree,
}
/// Where two parses first differ.
///
/// Structured rather than a formatted string. The persisted JSON report is read
/// by tooling that would otherwise have to split an English sentence back
/// apart, and an earlier cut of this did exactly that: a hand-joined string,
/// wrapped again in a `Debug` rendering, in a file whose consumer then string
/// split on `"at: "`. Two layers of encoding over data that was structured to
/// begin with.
#[derive(Debug, serde::Serialize)]
struct FirstDifference {
    #[serde(rename = "mismatch_path")]
    path: String,
    #[serde(rename = "mismatch_kind")]
    kind: String,
    left: String,
    right: String,
}

impl ParseComparison {
    /// Compare two parses of the same source.
    ///
    /// `semantic_eq` remains the verdict. `SemanticDiff` is asked only for the
    /// location, and only after the verdict is "differ", which is deliberate:
    /// the two are independent derives, so using the diff's emptiness as the
    /// verdict would silently retire the cross-check that
    /// [`Self::InstrumentsDisagree`] exists to report.
    fn of(
        left: &talkbank_model::ReadOnlyChatFile,
        right: &talkbank_model::ReadOnlyChatFile,
    ) -> Self {
        use talkbank_model::{SemanticDiff, SemanticDiffContext, SemanticDiffReport, SemanticPath};

        if left.semantic_eq(right) {
            return Self::Equivalent;
        }

        // Capped at one. The derive checks `is_truncated()` before descending
        // into each field, so a limit of 1 stops the walk at the first
        // difference instead of hunting the default 20 across the rest of a
        // document this caller reads exactly one entry from.
        let mut report = SemanticDiffReport::new(1);
        let mut path = SemanticPath::new();
        let mut ctx = SemanticDiffContext::new();
        left.semantic_diff_into(right, &mut path, &mut report, &mut ctx);

        match report.differences().first() {
            Some(difference) => Self::Diverged(FirstDifference {
                path: difference.path.clone(),
                kind: format!("{:?}", difference.kind),
                left: truncate(&difference.left),
                right: truncate(&difference.right),
            }),
            None => Self::InstrumentsDisagree,
        }
    }
}

/// A value short enough to group by.
///
/// Local rather than shared: `talkbank-model` has a `truncate_value` for its
/// own diff rendering, and it is private. Widening the CHAT core's public
/// surface to save five lines in a test is the wrong trade the month before a
/// 1.0 freezes that surface.
fn truncate(value: &str) -> String {
    let mut characters = value.chars();
    let mut head: String = characters.by_ref().take(40).collect();
    if characters.next().is_some() {
        head.push_str("...");
    }
    head
}

/// Only a complete nonempty source population can reach report publication.
struct CompletedSurvey {
    total: NonZeroUsize,
    equivalent: usize,
    divergences: Vec<Divergence>,
}
impl CompletedSurvey {
    fn observe(
        base: &Path,
        files: impl IntoIterator<Item = Result<PathBuf, Failure>>,
        mut parse: impl FnMut(&Path, &str) -> Result<CompletedParserPair, Failure>,
    ) -> Result<Self, Failure> {
        let mut total = 0;
        let mut equivalent = 0;
        let mut divergences = Vec::new();
        for file in files {
            let file = file?;
            let relative = file.strip_prefix(base)?;
            let path = if relative.as_os_str().is_empty() {
                Path::new(file.file_name().ok_or("survey input has no file name")?)
            } else {
                relative
            };
            let path = path.to_str().ok_or("survey path is not UTF-8")?;
            let source = std::fs::read_to_string(&file)?;
            let pair = parse(&file, &source)?;
            let kind = match pair.models() {
                ComparisonModels::NativeRejected => Some(DivergenceKind::Re2cRejected),
                ComparisonModels::Built { tree_sitter, re2c } => {
                    match ParseComparison::of(tree_sitter, re2c) {
                        ParseComparison::Equivalent => None,
                        ParseComparison::Diverged(first) => {
                            Some(DivergenceKind::SemanticMismatch(first))
                        }
                        ParseComparison::InstrumentsDisagree => {
                            Some(DivergenceKind::InstrumentsDisagree)
                        }
                    }
                }
            };
            total += 1;
            match kind {
                Some(kind) => divergences.push(Divergence {
                    path: path.to_owned(),
                    kind,
                }),
                None => equivalent += 1,
            }
        }
        Ok(Self {
            total: NonZeroUsize::new(total).ok_or("empty survey population")?,
            equivalent,
            divergences,
        })
    }
    fn write(self, destination: &Path) -> Result<(), Failure> {
        report::PreparedReport::serialize(&self.divergences)?.publish(destination)?;
        eprintln!(
            "{} complete source pairs; {} equivalent; {} divergences; report {}",
            self.total,
            self.equivalent,
            self.divergences.len(),
            destination.display()
        );
        Ok(())
    }
}

/// Compare an explicitly selected file or directory and publish the completed report.
pub(crate) fn run(base: &Path, destination: &Path) -> Result<(), Failure> {
    let destination_target = match destination.canonicalize() {
        Ok(target) => Some(target),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let files = walkdir::WalkDir::new(base)
        .sort_by_file_name()
        .into_iter()
        .filter_map(|entry| match entry {
            Err(error) => Some(Err(error.into())),
            Ok(entry)
                if !entry.file_type().is_dir()
                    && entry.path().extension().is_some_and(|ext| ext == "cha") =>
            {
                Some(
                    if entry.path_is_symlink()
                        && let Some(target) = &destination_target
                    {
                        entry
                            .path()
                            .canonicalize()
                            .map_err(Failure::from)
                            .and_then(|source| {
                                if &source == target {
                                    return Err(format!(
                                        "report destination aliases selected source {}",
                                        entry.path().display()
                                    )
                                    .into());
                                }
                                Ok(entry.into_path())
                            })
                    } else {
                        Ok(entry.into_path())
                    },
                )
            }
            Ok(_) => None,
        });
    let mut primary = TreeSitterParser::new()?;
    let mut native = Re2cParser::new();
    let mut attempts: usize = 0;
    let parse = |path: &Path, source: &str| {
        if attempts > 0 && attempts.is_multiple_of(5000) {
            primary = TreeSitterParser::new()?;
            native = Re2cParser::new();
        }
        attempts += 1;
        Ok(CompletedParserPair::parse(path, source, &primary, &native)?)
    };
    CompletedSurvey::observe(base, files, parse)?.write(destination)
}
