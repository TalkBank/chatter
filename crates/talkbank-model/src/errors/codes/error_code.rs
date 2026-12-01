//! The per-code facts that are NOT generated: the enforcement axis, and the
//! Phon companion-tier group.
//!
//! The enum itself moved to [`super::generated_error_code`] under R1 of the
//! spec-system redesign: its variants, their rustdoc and their
//! `#[status(planned)]` attributes are emitted from
//! `spec/codes/error-codes.toml`, so nothing here restates a per-code fact.
//! What stays is a type ABOUT codes ([`CheckStatus`]), a reading of the
//! generated attributes ([`ErrorCode::check_status`]), and one editorial
//! GROUPING of codes that no per-code field decides.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>

use super::generated_error_code::ErrorCode;

/// Whether a check is enforced by this binary, or only documented.
///
/// A closed enforcement state for an [`ErrorCode`], living beside the code
/// itself. It used to live in the CLI as a hand-maintained list of 43 code
/// STRINGS whose own doc said it "must be kept in sync" with the error
/// specification pages. It was not in sync: 15 of 225 codes were reported
/// wrongly, in both directions, by the command whose only job is telling users
/// which checks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    /// Enforced: the check fires when its condition is detected.
    Active,
    /// Enforced, but only when the caller enables a rule option.
    ///
    /// # Why this is not `Active`
    ///
    /// The rule exists and fires, so it is not `Planned`; and a default
    /// `chatter validate` run never reaches it, so reporting it as `Active`
    /// is a claim the user's own clean result contradicts. Eight codes were
    /// reported that way the day this variant was added, and the earlier
    /// answer to the same tension had been to mark them `not_implemented` in
    /// the registry, which said something false about rules that fire.
    ///
    /// The option a code needs is not carried here: this enum is about the
    /// binary's enforcement state, and the option is a per-code fact the
    /// registry owns and the generated error index publishes.
    OptIn,
    /// Documented on its `spec/rules/<CODE>/` page but not yet enforced.
    Planned,
}

impl ErrorCode {
    /// Whether this check is enforced or merely documented.
    ///
    /// Derived from the `#[status(planned)]` attributes on the variants,
    /// which are themselves emitted from each code's `status` in
    /// `spec/codes/error-codes.toml`. There is one owner and nothing to keep
    /// in sync: `SpecStatusGate` existed to reconcile the attribute against
    /// the specs in BOTH directions, and R1 deleted it by removing the second
    /// copy rather than by checking it harder.
    #[must_use]
    pub fn check_status(&self) -> CheckStatus {
        if Self::planned().contains(self) {
            return CheckStatus::Planned;
        }
        if Self::opt_in().contains(self) {
            return CheckStatus::OptIn;
        }
        CheckStatus::Active
    }

    /// The severity a diagnostic of this code reports: its registry kind's
    /// ([`DiagnosticKind::severity`](crate::errors::DiagnosticKind::severity)).
    /// Registry admission ties the prefix to the kind, so an `E` code is
    /// always an error and a `W` code always a warning.
    #[must_use]
    pub const fn severity(self) -> crate::errors::Severity {
        crate::errors::kind_of(self).severity()
    }
}

#[cfg(test)]
mod registry_contract_tests {
    use super::*;

    // Independent native metadata/wire specimen; not a CHAT error registry.
    #[talkbank_derive::error_code_enum]
    enum WireCode {
        #[code("E001")]
        Active,
        #[code("E002")]
        #[status(planned)]
        Planned,
        #[code("E003")]
        #[status(opt_in)]
        OptIn,
        #[code("E999")]
        UnknownError,
    }

    /// Guards: Native registry generation preserves exact code bytes, URLs and disjoint
    ///   planned/opt-in metadata.
    /// Kind: wire
    /// Not a type: The derive macro emits a closed error-code registry with exact parsing and
    ///   status metadata. The macro must interpret outside attributes and generate correct serde
    ///   and exact-parse adapters.
    /// State: none
    /// Concurrency: none
    #[test]
    fn native_registry_wire_and_status_contracts_preserve_exact_codes()
    -> Result<(), Box<dyn std::error::Error>> {
        let cases = [
            (WireCode::Active, "E001"),
            (WireCode::Planned, "E002"),
            (WireCode::OptIn, "E003"),
            (WireCode::UnknownError, "E999"),
        ];
        for (value, code) in cases {
            assert_eq!(serde_json::to_string(&value)?, format!("\"{code}\""));
            assert_eq!(
                serde_json::from_str::<WireCode>(&format!("\"{code}\""))?,
                value
            );
            assert_eq!(WireCode::parse_exact(code), Some(value));
            assert_eq!(value.to_string(), code);
            assert_eq!(value.as_str(), code);
            assert_eq!(
                value.documentation_url(),
                format!("{}{code}.md", WireCode::DOCUMENTATION_BASE)
            );
        }
        assert_eq!(WireCode::all(), &cases.map(|(value, _)| value));
        assert_eq!(
            WireCode::iter().copied().collect::<Vec<_>>(),
            cases.map(|(value, _)| value)
        );
        assert_eq!(WireCode::planned(), &[WireCode::Planned]);
        assert_eq!(WireCode::opt_in(), &[WireCode::OptIn]);
        for unknown in ["E1", "E0001", "E004", "", " E001", "E001 "] {
            assert_eq!(WireCode::parse_exact(unknown), None);
            assert!(serde_json::from_str::<WireCode>(&format!("\"{unknown}\"")).is_err());
        }
        Ok(())
    }

    /// Guards: The actual registry preserves every code through JSON and partitions statuses
    ///   without overlap.
    /// Kind: contract
    /// Not a type: The derive macro emits a closed error-code registry with exact parsing and
    ///   status metadata. Generated lists and their runtime consumer must agree on the metadata for
    ///   the actual specification.
    /// State: none
    /// Concurrency: none
    #[test]
    fn actual_generated_registry_roundtrips_and_status_lists_partition_codes()
    -> Result<(), Box<dyn std::error::Error>> {
        for code in ErrorCode::iter() {
            let wire = serde_json::to_string(code)?;
            assert_eq!(serde_json::from_str::<ErrorCode>(&wire)?, *code);
            assert_eq!(ErrorCode::parse_exact(code.as_str()), Some(*code));
            let expected = match (
                ErrorCode::planned().contains(code),
                ErrorCode::opt_in().contains(code),
            ) {
                (false, false) => CheckStatus::Active,
                (true, false) => CheckStatus::Planned,
                (false, true) => CheckStatus::OptIn,
                (true, true) => {
                    return Err(format!("generated status lists overlap: {code}").into());
                }
            };
            assert_eq!(code.check_status(), expected);
        }
        Ok(())
    }
}
