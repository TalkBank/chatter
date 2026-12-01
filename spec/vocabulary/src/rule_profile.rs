//! The rule profile a code's rule, and so each of its examples, runs under.
//!
//! The registry entry of a code names it, and every reader that validates a
//! code's examples asks it for the rules to select, so the option a rule
//! needs has one owner and one spelling.

use serde::Deserialize;

/// Which validation rules a code's rule runs under, and so which rules its
/// examples are validated with.
///
/// Declared once per code in `spec/codes/error-codes.toml` (`rules =
/// 'strict_linkers'`); a code's rule directory, `spec/rules/<CODE>/`, runs
/// its examples under it. One variant per rule set: the default, plus one
/// for each opt-in option `talkbank_model::RuleSelection` carries. The
/// typed mapping to a `RuleSelection` is available with `model-runtime`.
/// Source-only generators leave that feature disabled.
///
/// # How this stays in step with the model, across a workspace boundary
///
/// `RuleSelection::option_count` destructures its own fields with no rest
/// pattern, so adding an option is a compile error there; raising the count
/// beside that pattern reddens the model's own `every_option_is_named` until
/// the option has a name; and the spec runtime asserts that the names every
/// profile asks for are exactly the names the model offers, which stays red
/// until a variant here names the new option. So a rule the binary can run
/// but no example can ask for cannot reach a release, which is the state
/// eight codes were in before this type existed.
///
/// # Written form
///
/// ```toml
/// rules = 'strict_linkers'
/// ```
///
/// Spelled as the option is spelled in `RuleSelection`, not as the CLI flag
/// is spelled, because the flag is one caller's surface and the option is the
/// fact.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub enum RuleProfile {
    /// Every always-on check and no opt-in check: what `chatter validate`
    /// runs with no flags.
    #[default]
    Default,
    /// Adds strict cross-utterance linker validation (`--strict-linkers`).
    ///
    /// The checks in `validation/cross_utterance` that pair a `+,`, `++` or
    /// `+"` linker with the terminator it continues. Off by default because
    /// many existing corpora do not follow the convention.
    StrictLinkers,
}

/// The advertised flag and its executable selection belong to one option.
struct RuleProfileOption {
    flag: &'static str,
    #[cfg(feature = "model-runtime")]
    selection: talkbank_model::RuleSelection,
}

#[cfg(feature = "model-runtime")]
const _: () = assert!(
    RuleProfile::ALL.len() == talkbank_model::RuleSelection::new().option_count() + 1,
    "the default and each model opt-in require an authored rule profile",
);

impl RuleProfile {
    /// Every profile, in declaration order.
    ///
    /// NOT a parsing table: [`std::str::FromStr`] is a plain match, following `Status`
    /// in this crate, whose own doc records that a `find` over an array was
    /// tried and reverted because the array is a second hand-maintained list
    /// that nothing checks for completeness. This list has two other jobs:
    /// compiling the `model-runtime` feature asserts it has one entry per
    /// model option plus the default, and the CLI's integration tests run the
    /// binary with every profile's flag to hold each one to the flags clap
    /// accepts.
    pub const ALL: &'static [Self] = &[Self::Default, Self::StrictLinkers];

    /// The spelling a spec file uses, which is also what `Display` renders.
    ///
    /// ONE table, written by `Display` and matched by [`std::str::FromStr`], so the
    /// parser and the reports cannot disagree about what a profile is called.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::StrictLinkers => "strict_linkers",
        }
    }

    /// The rules this profile selects.
    ///
    /// # One total match, in one place
    ///
    /// This is the whole profile-to-rules mapping. It was a pair of string
    /// tables for an afternoon (a name list here, a name list on
    /// `RuleSelection`, a fallible lookup joining them) on the belief that
    /// this crate could not name a model type. It can: both root-workspace
    /// consumers of this crate already depend on `talkbank-model`, the spec
    /// workspace already builds it, and nothing in the model names this crate.
    /// The string version cost `UnknownRuleOption`, two name tables, a
    /// fallible constructor, a fold repeated at three call sites, and four
    /// tests that existed only to hold the tables equal. All of it is deleted
    /// by this signature.
    ///
    /// Compiling the runtime feature checks the profile inventory against the
    /// option count derived from `RuleSelection`'s exhaustive field pattern.
    ///
    /// # Known limit
    ///
    /// One variant per option means no example can ask for TWO opt-in options
    /// at once. There is one option, so the enum is complete today; a second
    /// makes this field a list rather than a keyword, and the match below is
    /// where the compiler will say so.
    #[must_use]
    #[cfg(feature = "model-runtime")]
    pub const fn selection(self) -> talkbank_model::RuleSelection {
        match self.option() {
            Some(option) => option.selection,
            None => talkbank_model::RuleSelection::new(),
        }
    }

    /// The CLI flag that selects this profile's rules, for a reader who has
    /// to reproduce the example.
    ///
    /// # Why the flag is here and not rebuilt from the option name
    ///
    /// It was `format!("--{}", name.replace('_', "-"))` in the doc renderer
    /// for an afternoon: a fourth spelling of one fact, and the only one no
    /// test compared to anything, so renaming the flag would have left every
    /// generated error page advertising a flag that does not exist. Naming it
    /// here puts it in the same table as everything else about a profile, and
    /// `every_rules_profile_flag_is_a_flag_this_binary_accepts`, in the CLI
    /// crate's own integration tests, runs the binary with each flag and
    /// holds the table to clap. That name is checked: the doc claimed a test
    /// that did not exist for an hour, which is this same defect one level up.
    ///
    /// `None` for the default profile, which needs no flag: that is the
    /// difference between "run it plainly" and "run it with nothing", and a
    /// renderer must not print an empty flag for the first.
    #[must_use]
    pub const fn cli_flag(self) -> Option<&'static str> {
        match self.option() {
            Some(option) => Some(option.flag),
            None => None,
        }
    }

    /// Is this the default rule set?
    ///
    /// Asked by the `ErrorCode` generator, which marks a code whose rule
    /// needs an option and leaves the default unmarked.
    #[must_use]
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::Default)
    }

    const fn option(self) -> Option<RuleProfileOption> {
        match self {
            Self::Default => None,
            Self::StrictLinkers => Some(RuleProfileOption {
                flag: "--strict-linkers",
                #[cfg(feature = "model-runtime")]
                selection: talkbank_model::RuleSelection::new().with_strict_linkers(),
            }),
        }
    }
}

impl std::str::FromStr for RuleProfile {
    type Err = crate::UnknownMetadataValue;

    /// A plain match, for the reason `Status::from_str` in this crate states
    /// at length: a `find` over `ALL` reads as drift-proof and is not, since
    /// `ALL` is itself hand-maintained, and two enums in one crate should not
    /// parse two different ways.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.trim() {
            "default" => Ok(Self::Default),
            "strict_linkers" => Ok(Self::StrictLinkers),
            other => Err(crate::UnknownMetadataValue::new("rules", other)),
        }
    }
}

impl TryFrom<String> for RuleProfile {
    type Error = crate::UnknownMetadataValue;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl std::fmt::Display for RuleProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
