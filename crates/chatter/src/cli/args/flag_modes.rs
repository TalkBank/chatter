//! Presence flags parsed straight into the modes they select.
//!
//! A flag like `--skip-alignment` or `--compact` chooses between two values
//! of a typed mode. The translation happens once, where the flag is parsed:
//! [`Flag<M>`] implements clap's `Args` for any [`FlagMode`], and a
//! command's field is `#[command(flatten)] Flag<M>`. No boolean reaches a
//! command, and the libraries keep no bool constructors, which would exist
//! only so a CLI could translate its own flags.

use clap::{Arg, ArgAction, ArgMatches, Args, Command, FromArgMatches};
use talkbank_model::validation::AlignmentValidation;

/// A mode chosen by one presence flag.
pub trait FlagMode: Sized + Clone + Send + Sync + 'static {
    /// The flag's long name, without dashes, also its clap id.
    const LONG: &'static str;
    /// The flag's help line.
    const HELP: &'static str;
    /// The flag's one-letter form, if it has one.
    const SHORT: Option<char> = None;
    /// The mode when the flag is absent.
    fn absent() -> Self;
    /// The mode when the flag is present.
    fn present() -> Self;
}

/// The mode a presence flag selected. Flatten it into a command's arguments:
/// `#[command(flatten)] alignment: Flag<AlignmentValidation>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flag<M>(pub M);

impl<M: FlagMode> FromArgMatches for Flag<M> {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        Ok(Self(match matches.get_flag(M::LONG) {
            true => M::present(),
            false => M::absent(),
        }))
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

impl<M: FlagMode> Args for Flag<M> {
    fn augment_args(command: Command) -> Command {
        let arg = Arg::new(M::LONG)
            .long(M::LONG)
            .action(ArgAction::SetTrue)
            .help(M::HELP);
        command.arg(match M::SHORT {
            Some(short) => arg.short(short),
            None => arg,
        })
    }

    fn augment_args_for_update(command: Command) -> Command {
        Self::augment_args(command)
    }
}

impl FlagMode for AlignmentValidation {
    const LONG: &'static str = "skip-alignment";
    const HELP: &'static str = "Skip dependent-tier alignment checks: a partial check that can find errors but never \
         calls a file valid (alignment is checked by default)";
    fn absent() -> Self {
        Self::IncludeTierAlignment
    }
    fn present() -> Self {
        Self::Structure
    }
}

impl FlagMode for talkbank_transform::RoundtripCheck {
    const LONG: &'static str = "roundtrip";
    const HELP: &'static str = "Test serialization idempotency (developer tool)";
    fn absent() -> Self {
        Self::Skip
    }
    fn present() -> Self {
        Self::Run
    }
}

impl FlagMode for talkbank_transform::JsonLayout {
    const LONG: &'static str = "compact";
    const HELP: &'static str = "Compact (minified) JSON output instead of pretty-printed";
    fn absent() -> Self {
        Self::Pretty
    }
    fn present() -> Self {
        Self::Compact
    }
}

impl FlagMode for crate::commands::CacheRefreshMode {
    const LONG: &'static str = "refresh-cache";
    const HELP: &'static str =
        "Force fresh validation (clears and updates cache for specified path)";
    fn absent() -> Self {
        Self::ReuseExisting
    }
    fn present() -> Self {
        Self::ForceRefresh
    }
}

impl FlagMode for crate::commands::json::JsonRefresh {
    const LONG: &'static str = "rebuild";
    const HELP: &'static str = "Force full rebuild (ignore mtime, reconvert all files)";
    fn absent() -> Self {
        Self::Incremental
    }
    fn present() -> Self {
        Self::Rebuild
    }
}

impl FlagMode for crate::commands::json::OrphanJson {
    const LONG: &'static str = "prune";
    const HELP: &'static str = "Remove .json files with no matching .cha source (directory mode; links are never followed)";
    fn absent() -> Self {
        Self::Keep
    }
    fn present() -> Self {
        Self::Prune
    }
}

impl FlagMode for crate::commands::validate_parallel::WarningRequest {
    const LONG: &'static str = "warnings";
    const HELP: &'static str = "Show all warnings (text and TUI normally show only errors and skipped checks, JSON and audit already include warnings)";
    fn absent() -> Self {
        Self::SurfaceDefault
    }
    fn present() -> Self {
        Self::All
    }
}

impl FlagMode for talkbank_model::LinkerChecks {
    const LONG: &'static str = "strict-linkers";
    const HELP: &'static str =
        "Enable strict cross-utterance linker validation (quotation and completion linkers)";
    fn absent() -> Self {
        Self::Lenient
    }
    fn present() -> Self {
        Self::Strict
    }
}

impl FlagMode for crate::commands::debug::Commit {
    const LONG: &'static str = "apply";
    const HELP: &'static str = "Publish the proposed edits (default: preview without writing)";
    fn absent() -> Self {
        Self::DryRun
    }
    fn present() -> Self {
        Self::Write
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse<A: Args + FromArgMatches>(flags: &[&str]) -> Result<A, clap::Error> {
        let matches = A::augment_args(Command::new("cmd"))
            .try_get_matches_from(std::iter::once("cmd").chain(flags.iter().copied()))?;
        A::from_arg_matches(&matches)
    }

    /// Each presence flag selects its mode; the mapping is what the hand
    /// impls own, and no type checks which value means "present".
    /// Guards: presence/absence argv selects actual typed apply alignment layout and roundtrip
    ///   modes
    /// Kind: boundary
    /// Not a type: FixMode, CheckLevel, JsonLayout, RoundtripCheck and AlignmentValidation encode
    ///   admitted mode choices instead of interchangeable flags. External argument spelling and
    ///   default choices must map to the intended enum values.
    /// State: none
    /// Concurrency: none
    #[test]
    fn presence_flags_select_their_modes() {
        use super::super::fix_mode::FixMode;
        assert_eq!(
            parse::<Flag<FixMode>>(&[]).expect("parses").0,
            FixMode::Report
        );
        assert_eq!(
            parse::<Flag<FixMode>>(&["--apply"]).expect("parses").0,
            FixMode::Apply
        );
        assert_eq!(
            parse::<Flag<AlignmentValidation>>(&["--skip-alignment"])
                .expect("parses")
                .0,
            AlignmentValidation::Structure
        );
        assert_eq!(
            parse::<Flag<AlignmentValidation>>(&[]).expect("parses").0,
            AlignmentValidation::IncludeTierAlignment
        );
        assert_eq!(
            parse::<Flag<talkbank_transform::JsonLayout>>(&["--compact"])
                .expect("parses")
                .0,
            talkbank_transform::JsonLayout::Compact
        );
        assert_eq!(
            parse::<Flag<talkbank_transform::RoundtripCheck>>(&[])
                .expect("parses")
                .0,
            talkbank_transform::RoundtripCheck::Skip
        );
    }
}
