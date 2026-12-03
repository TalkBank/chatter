//! Admit a nonempty, readable fixture corpus before measuring its behavior.
//!
//! Discovery uses the shared checked walk. Consumers cannot silently skip a
//! missing directory, a failed walk, or an unreadable source and report success
//! over only the remaining files. Admission says nothing about CHAT validity;
//! that is the parser or validator's job.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::construct_coverage::cha_files_under;
use crate::test_error::TestError;

/// A canonical native model admitted without any parser findings.
/// Construction is private; immutable access preserves the admission.
#[derive(Debug)]
pub struct CleanTreeSitterFixture {
    file: talkbank_model::ErrorFreeChatFile,
}

/// Retain the complete native refusal or the unexpected warning-bearing model.
#[derive(Debug, thiserror::Error)]
pub enum FixtureParseRefusal {
    /// Native parsing or intrinsic completion could not admit a clean model.
    #[error(transparent)]
    Native(talkbank_model::ParseRefusal),
    /// Canonical fixture admission also requires absence of ordinary warnings.
    #[error("canonical source produced parser warnings: {0:?}")]
    Warnings(talkbank_model::ErrorFreeChatFile),
}

impl CleanTreeSitterFixture {
    fn admit(product: talkbank_model::ParseProduct) -> Result<Self, FixtureParseRefusal> {
        let file = talkbank_model::ErrorFreeChatFile::admit(product)
            .map_err(FixtureParseRefusal::Native)?;
        if !file.warnings().is_empty() {
            return Err(FixtureParseRefusal::Warnings(file));
        }
        Ok(Self { file })
    }
}

impl std::ops::Deref for CleanTreeSitterFixture {
    type Target = talkbank_model::ErrorFreeChatFile;

    fn deref(&self) -> &Self::Target {
        &self.file
    }
}

/// A fixture path bound to the exact source read from it, and to the rules
/// and transcript name it is validated under.
pub struct ChatFixture {
    path: PathBuf,
    source: Arc<str>,
    /// The rules its examples run under: the page's code's profile for a
    /// specification example, the default for a reference file.
    profile: talkbank_spec_vocabulary::rule_profile::RuleProfile,
    /// The name it is validated under: a specification example's
    /// `validated_as`, a reference file's stem.
    name: talkbank_model::model::OwnedTranscriptName,
    parsed_tree_sitter: OnceLock<Result<Box<CleanTreeSitterFixture>, Box<FixtureParseRefusal>>>,
}

impl ChatFixture {
    /// Share the diagnostic-free native parse of these exact immutable fixture bytes.
    ///
    /// This is the ordinary whole-file tree-sitter entry point. Contextual,
    /// incremental and independent-backend contracts invoke their own producer.
    /// A failure is retained with the same source owner. The returned model is
    /// read-only; edits require an explicit owned copy and fresh admission.
    pub fn parsed_tree_sitter(
        &self,
        parser: &talkbank_parser::TreeSitterParser,
    ) -> Result<&CleanTreeSitterFixture, &FixtureParseRefusal> {
        self.parsed_tree_sitter
            .get_or_init(|| {
                CleanTreeSitterFixture::admit(parser.parse_chat_file(self.source()))
                    .map(Box::new)
                    .map_err(Box::new)
            })
            .as_ref()
            .map(Box::as_ref)
            .map_err(Box::as_ref)
    }

    /// The shared native parse, aligned and validated under the fixture's
    /// own rules and transcript name: a writer's or transform's input.
    /// A fresh owned copy per call; the parse itself is shared.
    ///
    /// # Errors
    /// The parse refusal, or the validation failure, as a test error.
    pub fn valid_tree_sitter(
        &self,
        parser: &talkbank_parser::TreeSitterParser,
    ) -> Result<
        talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
        TestError,
    > {
        let parsed = self
            .parsed_tree_sitter(parser)
            .map_err(|refusal| TestError::Failure(refusal.to_string()))?;
        talkbank_model::ErrorFreeChatFile::clone(parsed)
            .align()
            .validated(
                self.rules(),
                &talkbank_model::NullErrorSink,
                self.transcript_name(),
            )
            .map_err(|failure| {
                TestError::Failure(format!(
                    "{} is not valid: {:?}",
                    self.path.display(),
                    failure.diagnostics()
                ))
            })
    }

    /// Path used for failure attribution.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The rules the fixture is validated under.
    pub fn rules(&self) -> talkbank_model::RuleSelection {
        self.profile.selection()
    }

    /// The name the fixture is validated under.
    pub fn transcript_name(&self) -> talkbank_model::model::TranscriptName<'_> {
        self.name.borrow()
    }

    /// The same name, owned, for a consumer that must hold it (an async
    /// task).
    pub fn owned_transcript_name(&self) -> talkbank_model::model::OwnedTranscriptName {
        self.name.clone()
    }

    /// UTF-8 source; not a claim that the fixture is valid CHAT.
    pub fn source(&self) -> &str {
        &self.source
    }
    /// Share the exact admitted immutable bytes without copying their payload.
    pub fn shared_source(&self) -> Arc<str> {
        Arc::clone(&self.source)
    }
}

/// A complete, nonempty discovery result whose files were all readable.
#[derive(Clone)]
pub struct ChatCorpus {
    fixtures: Arc<[ChatFixture]>,
}

impl ChatCorpus {
    /// Borrow one file from the already admitted immutable population.
    ///
    /// The population holds the paths it discovered under a `dunce`
    /// canonical root. A caller's path can name the same file in another
    /// spelling (a test generator canonicalizes with the standard library,
    /// which on Windows adds the `\\?\` verbatim prefix), so the query is
    /// brought to the same canonical form before the lookup.
    pub fn fixture(&self, path: &Path) -> Result<&ChatFixture, TestError> {
        let missing = || TestError::Failure(format!("Missing admitted fixture {}", path.display()));
        let canonical = dunce::canonicalize(path).map_err(|_| missing())?;
        self.fixtures
            .binary_search_by(|fixture| fixture.path().cmp(&canonical))
            .map(|index| &self.fixtures[index])
            .map_err(|_| missing())
    }

    /// Read all CHAT fixtures under `root`, or fail without admitting a subset.
    pub fn read(root: &Path) -> Result<Self, TestError> {
        Self::read_all(&[root])
    }

    /// Read all CHAT fixtures under every root as one population, or fail
    /// without admitting a subset. Every root must exist and hold a fixture.
    fn read_all(roots: &[&Path]) -> Result<Self, TestError> {
        let mut paths = Vec::new();
        for root in roots {
            paths.extend(cha_files_under(root)?);
        }
        let mut fixtures = paths
            .into_iter()
            .map(|path| {
                let source = std::fs::read_to_string(&path).map_err(|error| {
                    TestError::Failure(format!("cannot read {}: {error}", path.display()))
                })?;
                let name = match talkbank_model::model::OwnedFileStem::from_path(&path) {
                    Some(stem) => talkbank_model::model::OwnedTranscriptName::Named(stem),
                    None => talkbank_model::model::OwnedTranscriptName::Anonymous,
                };
                Ok(ChatFixture {
                    path,
                    source: source.into(),
                    profile: talkbank_spec_vocabulary::rule_profile::RuleProfile::Default,
                    name,
                    parsed_tree_sitter: OnceLock::new(),
                })
            })
            .collect::<Result<Vec<_>, TestError>>()?;
        // RelPath enumeration orders slash-separated text. Path comparisons
        // order native components, so establish this lookup's exact order here.
        fixtures.sort_unstable_by(|left, right| left.path.cmp(&right.path));
        Ok(Self {
            fixtures: fixtures.into(),
        })
    }

    /// Admit one immutable reference snapshot per test process, then share it.
    /// `read` remains the admission edge for a fresh or mutable fixture tree.
    pub fn reference() -> Result<Self, TestError> {
        static REFERENCE: OnceLock<Result<ChatCorpus, Arc<TestError>>> = OnceLock::new();
        REFERENCE
            .get_or_init(|| {
                Self::read(&crate::repo_paths::workspace_root().join("corpus/reference"))
                    .map_err(Arc::new)
            })
            .as_ref()
            .cloned()
            .map_err(|error| TestError::CanonicalCorpus(Arc::clone(error)))
    }

    /// Every specification example, parsed: the population
    /// [`crate::example_claims::every_committed_example`] admits, each
    /// fixture carrying its example's rule profile and transcript name, so a
    /// strict-linker example or one named by `transcript-names.toml` is
    /// validated as the harness validates it. Admitted once per test process
    /// and shared.
    pub fn specification() -> Result<Self, TestError> {
        static SPECIFICATION: OnceLock<Result<ChatCorpus, Arc<TestError>>> = OnceLock::new();
        SPECIFICATION
            .get_or_init(|| {
                let examples = crate::example_claims::every_committed_example()
                    .map_err(|error| Arc::new(TestError::Failure(error.to_string())))?;
                let mut fixtures = examples
                    .iter()
                    .map(|profiled| {
                        let example = profiled.example();
                        let source = example
                            .read()
                            .map_err(|error| TestError::Failure(error.to_string()))?;
                        Ok(ChatFixture {
                            path: example.path().to_path_buf(),
                            source: source.into(),
                            profile: profiled.profile(),
                            name: example.owned_transcript_name(),
                            parsed_tree_sitter: OnceLock::new(),
                        })
                    })
                    .collect::<Result<Vec<_>, TestError>>()
                    .map_err(Arc::new)?;
                fixtures.sort_unstable_by(|left, right| left.path.cmp(&right.path));
                Ok(Self {
                    fixtures: fixtures.into(),
                })
            })
            .as_ref()
            .cloned()
            .map_err(|error| TestError::CanonicalCorpus(Arc::clone(error)))
    }

    /// Every admitted fixture, in deterministic path order.
    pub fn fixtures(&self) -> &[ChatFixture] {
        &self.fixtures
    }
}
