//! Pipeline options and helpers for CHAT file processing workflows.
//!
//! This module is a thin configuration layer that sits between the parser crate
//! (`talkbank-parser`) and the orchestration layer (`talkbank-transform`).
//! It defines the option
//! structs that control *what happens after parsing* -- specifically, which
//! validation phases to run.
//!
//! # Architecture
//!
//! ```text
//!   Parser crate              talkbank-model::pipeline  talkbank-transform
//!   ┌──────────────┐         ┌──────────────────┐      ┌──────────────────┐
//!   │ tree-sitter  │─parse──▶│ ParseValidateOpts│─────▶│ parse_and_validate│
//!   │ re2c         │         │ CheckLevel       │      │ (orchestrator)   │
//!   └──────────────┘         └──────────────────┘      └──────────────────┘
//! ```
//!
//! ## Builder pattern
//!
//! [`ParseValidateOptions`] uses a builder pattern with `with_*` methods that
//! return `Self`, enabling fluent configuration chains. The default is
//! parse-only (no validation):
//!
//! | Configuration | [`CheckLevel`] | Effect |
//! |---------------|----------------|--------|
//! | `default()` | `ParseOnly` | Parse only, skip all validation |
//! | `with_validation()` | `Validate(Structure)` | Structural validation (headers, speakers) |
//! | `with_alignment()` | `Validate(IncludeTierAlignment)` | Full validation including cross-tier alignment |
//!
//! # Examples
//!
//! Parse-only (fastest, used by roundtrip re-parse):
//!
//! ```
//! use talkbank_model::ParseValidateOptions;
//!
//! let options = ParseValidateOptions::default();
//! assert!(options.validation_policy().is_none());
//! ```
//!
//! Structural validation without alignment (for quick checks):
//!
//! ```
//! use talkbank_model::validation::AlignmentValidation;
//! use talkbank_model::{CheckLevel, ParseValidateOptions};
//!
//! let options = ParseValidateOptions::default().with_validation();
//! assert_eq!(options.level(), CheckLevel::Validate(AlignmentValidation::Structure));
//! ```
//!
//! Full validation with cross-tier alignment (the standard pipeline):
//!
//! ```
//! use talkbank_model::validation::AlignmentValidation;
//! use talkbank_model::{CheckLevel, ParseValidateOptions};
//!
//! // with_alignment() implies with_validation()
//! let options = ParseValidateOptions::default().with_alignment();
//! assert_eq!(
//!     options.level(),
//!     CheckLevel::Validate(AlignmentValidation::IncludeTierAlignment)
//! );
//! ```

use crate::validation::{AlignmentValidation, ReportCoverage};

/// Which validation runs after parsing: none, or validation at an
/// [`AlignmentValidation`] coverage.
///
/// "Alignment without validation" is not a
/// value: it was, when the options were two public booleans, and every
/// reader had to remember that `alignment` implied `validate`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CheckLevel {
    /// Parse only; no validation (the default).
    #[default]
    ParseOnly,
    /// Validate, with or without cross-tier alignment.
    Validate(AlignmentValidation),
}

/// Options for parse-and-validate pipeline.
///
/// Built with the `with_*` methods; the fields are private so the level is
/// always a [`CheckLevel`].
#[derive(Debug, Clone, Default)]
pub struct ParseValidateOptions {
    /// Which validation runs.
    level: CheckLevel,
    /// The rules validation runs, when it runs. Held by a parse-only value
    /// too, so the builder methods compose in any order: strict linkers
    /// select rules but do not enable validation on their own.
    rules: crate::RuleSelection,
}

impl ParseValidateOptions {
    /// Run validation at exactly this level.
    #[must_use]
    pub const fn with_level(mut self, level: CheckLevel) -> Self {
        self.level = level;
        self
    }

    /// Enable structural/data-model validation. Keeps alignment if it was
    /// already requested.
    #[must_use]
    pub const fn with_validation(mut self) -> Self {
        self.level = match self.level {
            CheckLevel::ParseOnly => CheckLevel::Validate(AlignmentValidation::Structure),
            level @ CheckLevel::Validate(_) => level,
        };
        self
    }

    /// Enable alignment validation and its prerequisite structural validation.
    #[must_use]
    pub const fn with_alignment(mut self) -> Self {
        self.level = CheckLevel::Validate(AlignmentValidation::IncludeTierAlignment);
        self
    }

    /// Enable strict cross-utterance linker validation.
    ///
    /// Checks that the quotation linkers (`+"`, `+"/. `, `+".`) and the completion
    /// linkers (`+,`, `++`) pair with the terminators they continue. The codes it
    /// turns on are listed per code in the generated error index; a range written
    /// here said "E351-E355" in nine places and omitted three codes in all nine.
    #[must_use]
    pub const fn with_strict_linkers(mut self) -> Self {
        self.rules = self.rules.with_strict_linkers();
        self
    }

    /// Which validation runs.
    #[must_use]
    pub const fn level(&self) -> CheckLevel {
        self.level
    }

    /// Admit the requested validation phase before handing it to an executor.
    /// `None` means parse-only; strict linkers select rules but do not enable
    /// validation on their own.
    #[must_use]
    pub const fn validation_policy(&self) -> Option<ReportCoverage> {
        match self.level {
            CheckLevel::ParseOnly => None,
            CheckLevel::Validate(alignment) => Some(ReportCoverage::new(self.rules, alignment)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The options name the policy a run validates with: none when parsing
    /// only (strict linkers alone enable nothing), the requested coverage and
    /// linker rules otherwise.
    /// Guards: Parse-only options withhold validation and validate options retain selected
    ///   coverage.
    /// Kind: policy
    /// Not a type: `CheckLevel` and `AlignmentValidation` are closed policy variants before pipeline
    ///   execution. The public builder must map both alignment levels and strict-linker selection
    ///   to the requested policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn options_name_the_requested_policy() {
        let parse_only = ParseValidateOptions::default().with_strict_linkers();
        assert_eq!(parse_only.validation_policy(), None);
        for alignment in [
            AlignmentValidation::Structure,
            AlignmentValidation::IncludeTierAlignment,
        ] {
            for (strict, rules) in [
                (false, crate::RuleSelection::new()),
                (true, crate::RuleSelection::new().with_strict_linkers()),
            ] {
                let options =
                    ParseValidateOptions::default().with_level(CheckLevel::Validate(alignment));
                let options = if strict {
                    options.with_strict_linkers()
                } else {
                    options
                };
                assert_eq!(
                    options.validation_policy(),
                    Some(ReportCoverage::new(rules, alignment))
                );
            }
        }
    }
}
