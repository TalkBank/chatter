//! Source-selected native review journeys with phase-restricted entry points.

#[cfg(unix)]
use super::FIX_PENDING_ONE_SPEAKER_ID;
use super::{FIX_PENDING_MULTI_ADULT, FIX_SCRIPTED_ACCEPT_SUGGESTED_MULTI_ADULT};
use crate::common::CliHarness;
use std::fs;
use talkbank_parser_tests::test_error::TestError;
use talkbank_transform::{
    adjudication::PendingAdjudications,
    speaker_id::{MergeOverride, OverrideFile},
};

#[cfg(unix)]
pub(super) struct Speaker;
pub(super) struct MultiAdult;
#[cfg(unix)]
pub(super) struct ParentRole;

pub(super) struct ReviewFixture<Population> {
    harness: CliHarness,
    directory: tempfile::TempDir,
    session: &'static str,
    population: std::marker::PhantomData<Population>,
}

/// Constructed only after native success, queue readback and session lookup.
pub(super) struct ResolvedReview<Population> {
    _source: ReviewFixture<Population>,
    accepted: MergeOverride,
}

impl<Population> ResolvedReview<Population> {
    pub(super) fn accepted(&self) -> &MergeOverride {
        &self.accepted
    }
}

fn prepare<Population>(
    pending: &str,
    session: &'static str,
) -> Result<ReviewFixture<Population>, TestError> {
    let fixture = ReviewFixture {
        harness: CliHarness::new()?,
        directory: tempfile::tempdir()?,
        session,
        population: std::marker::PhantomData,
    };
    fs::write(fixture.directory.path().join("pending.toml"), pending)?;
    Ok(fixture)
}

#[cfg(unix)]
pub(super) fn speaker() -> Result<ReviewFixture<Speaker>, TestError> {
    prepare(FIX_PENDING_ONE_SPEAKER_ID, "session-102-t1")
}

pub(super) fn multi_adult() -> Result<ReviewFixture<MultiAdult>, TestError> {
    prepare(FIX_PENDING_MULTI_ADULT, "session-410-multi-adult")
}

#[cfg(unix)]
pub(super) fn parent() -> Result<ReviewFixture<ParentRole>, TestError> {
    prepare(super::FIX_PENDING_PARENT_ROLE, "session-307-parent")
}

impl<Population> ReviewFixture<Population> {
    fn command(&self, mode: &str, operator: &str) -> assert_cmd::Command {
        let mut command = self.harness.chatter_cmd();
        command
            .args(["experimental", "review", mode])
            .arg(self.directory.path().join("pending.toml"))
            .arg("--override-file")
            .arg(self.directory.path().join("overrides.toml"))
            .args(["--operator", operator]);
        command
    }

    fn complete(self) -> ResolvedReview<Population> {
        let pending = PendingAdjudications::read(&self.directory.path().join("pending.toml"))
            .expect("published pending queue");
        assert!(
            pending.entries.is_empty(),
            "the source-selected queue was resolved"
        );
        let mut overrides = OverrideFile::read(&self.directory.path().join("overrides.toml"))
            .expect("published overrides");
        let accepted = overrides
            .entries
            .remove(self.session)
            .expect("actual source session was published");
        ResolvedReview {
            _source: self,
            accepted,
        }
    }

    fn scripted(
        self,
        source: &str,
        operator: &str,
    ) -> Result<ResolvedReview<Population>, TestError> {
        let script = self.directory.path().join("scripted.toml");
        fs::write(&script, source)?;
        self.command("scripted", operator)
            .arg("--script")
            .arg(&script)
            .assert()
            .success();
        assert_eq!(
            fs::read_to_string(script)?,
            source,
            "operator source is preserved"
        );
        Ok(self.complete())
    }

    #[cfg(unix)]
    fn interactive(self, answer: &[u8], operator: &str) -> ResolvedReview<Population> {
        use super::TerminalReview;
        let status = self
            .command("interactive", operator)
            .at_terminal()
            .answer_after(b"Decision [", answer)
            .wait();
        assert!(status.success(), "{status:?}");
        self.complete()
    }
}

impl ReviewFixture<MultiAdult> {
    pub(super) fn accept(self, operator: &str) -> Result<ResolvedReview<MultiAdult>, TestError> {
        self.scripted(FIX_SCRIPTED_ACCEPT_SUGGESTED_MULTI_ADULT, operator)
    }
}

#[cfg(unix)]
impl ReviewFixture<Speaker> {
    pub(super) fn accept(self, operator: &str) -> ResolvedReview<Speaker> {
        self.interactive(b"accept\n", operator)
    }

    pub(super) fn override_mapping(self, operator: &str) -> ResolvedReview<Speaker> {
        self.interactive(
            b"override PAR0:MOT:Mother PAR0=rename PAR1=drop audio review confirms swap\n",
            operator,
        )
    }
}

#[cfg(unix)]
impl ReviewFixture<ParentRole> {
    pub(super) fn choose(self, operator: &str) -> ResolvedReview<ParentRole> {
        self.interactive(b"choose PAR:MOT:Mother contributor data sheet\n", operator)
    }
}
