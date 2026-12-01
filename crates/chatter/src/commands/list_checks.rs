//! Implementation of `chatter checks list`.
//!
//! Prints every known error code together with its implementation status
//! (Active, Opt-in or Planned). This gives users and successors a human-readable
//! view of which validation checks the running binary enforces and which
//! are only documented on their `spec/rules/<CODE>/` page.
//!
//! The status comes from `ErrorCode::check_status()`, read off the
//! `#[status(planned)]` attributes on the variants. Since R1 those attributes
//! are not authored: the enum is GENERATED from each code's `status` in
//! `spec/codes/error-codes.toml`, so this command cannot disagree with the
//! specs and there is no gate reconciling it. It used to be a hand-maintained
//! list of code strings in this file, which had drifted from the specs on 15
//! of 225 codes, in both directions; then an attribute plus a 180-line gate;
//! now one owner and neither.

use talkbank_model::{CheckStatus, ErrorCode};

/// Every error code the binary knows about, in code order.
///
/// Relies on `ErrorCode::iter()` from the `#[error_code_enum]` macro, which
/// guarantees one entry per variant AND, since the macro enforces ascending
/// declaration order, that the sequence is already sorted by code.
pub fn all_error_codes() -> &'static [ErrorCode] {
    ErrorCode::iter().as_slice()
}

/// Print the list of all error checks with their status.
///
/// Output format is stable-ish but intended for human consumption. It is
/// deliberately NOT machine-parseable JSON, downstream tooling should read
/// the spec files directly instead.
pub fn print_check_list() -> crate::exit_codes::CommandResult {
    // No sort: the macro rejects a descending declaration, so `all()` is in
    // code order by construction. This used to be `sort_by_key(|c| c.as_str())`
    // under a doc comment claiming declaration order, which was a hand-written
    // re-derivation of an ordering the enum did not yet provide, and a
    // lexicographic one at that.
    let codes = all_error_codes();

    let (mut active_count, mut opt_in_count, mut planned_count) = (0, 0, 0);

    outln!("Validation checks (Active / Opt-in / Planned):");
    outln!();
    for code in codes {
        let (badge, label) = match code.check_status() {
            CheckStatus::Active => {
                active_count += 1;
                ("[Active] ", "Active")
            }
            // NOT "Active". A user who reads that runs `chatter validate`,
            // sees nothing, and has been told something false; the fix that
            // used to be reached for instead was marking the code
            // `not_implemented`, which is false in the other direction.
            CheckStatus::OptIn => {
                opt_in_count += 1;
                ("[Opt-in] ", "Opt-in: needs its rule option")
            }
            CheckStatus::Planned => {
                planned_count += 1;
                ("[Planned]", "Planned")
            }
        };
        // Debug print of the variant gives the canonical Rust name
        // (e.g., `UnclosedBracket`) which is more informative than the
        // raw code alone.
        outln!("  {}  {}  {:?}  ({})", badge, code.as_str(), code, label);
    }
    outln!();
    outln!(
        "Total: {} checks ({active_count} Active, {opt_in_count} Opt-in, \
         {planned_count} Planned)",
        codes.len()
    );
    Ok(())
}

/// Explain the generated diagnostic identity and its authoritative documentation.
pub fn explain_check(code: ErrorCode) -> crate::exit_codes::CommandResult {
    outln!("{}: {:?}", code.as_str(), code);
    outln!("Status: {:?}", code.check_status());
    outln!("Documentation: {}", code.documentation_url());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // DELETED: `planned_codes_are_known_variants`. It checked that every
    // string in a hand-written list named a real variant. The list is gone;
    // `#[status(planned)]` sits on the variant itself, so an entry for a code
    // that does not exist, or a misspelled one, is now a compile error rather
    // than a test failure. The type obsoleted the test.

    /// SURVIVES: wiring. It asserts that `check_status` reads the emitted
    /// attributes at all, i.e. that all enforcement states are reachable, which no type
    /// states.
    ///
    /// It used to name three codes and their statuses, under a docstring
    /// calling that "policy". It was not policy: those are three copies of a
    /// per-code fact whose single owner, since R1, is
    /// `spec/codes/error-codes.toml`. Flipping any of them there would turn
    /// this red with nothing wrong, which is the second-copy shape
    /// `SpecStatusGate` was deleted for, one layer down, in the very change
    /// that deleted it. The wiring can be checked without naming a single
    /// code's status.
    /// Guards: all three published status categories have real codes and match generated policy
    /// Kind: contract
    /// Not a type: The generated ErrorCode vocabulary and CheckStatus mapping have one registry
    ///   owner; the CLI borrows the static sequence and counts each status during its rendering
    ///   traversal. Independent status-population completeness is a current presentation contract,
    ///   not proof of individual rule enforcement.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_check_status_arm_is_reachable() {
        let planned = ErrorCode::planned();
        let opt_in = ErrorCode::opt_in();
        assert!(
            !planned.is_empty(),
            "no code is marked planned, so the Planned arm is unreachable"
        );
        assert!(
            !opt_in.is_empty(),
            "no code is marked opt-in, so the Opt-in arm is unreachable and \
             this command can only ever print Active or Planned"
        );
        assert!(
            planned.len() + opt_in.len() < ErrorCode::iter().len(),
            "every code is planned or opt-in, so the Active arm is unreachable"
        );

        // The three sets partition the codes. Written as a walk over EVERY
        // code rather than three loops over the three lists, because the fact
        // worth pinning is that no code lands in two of them: `check_status`
        // tests `planned` before `opt_in`, so a code in both would report
        // Planned and its opt-in marking would be invisible.
        for code in ErrorCode::iter() {
            let expected = match (planned.contains(code), opt_in.contains(code)) {
                (true, true) => panic!(
                    "{code:?} is marked both planned and opt-in; a rule nothing \
                     enforces cannot be enforced under an option"
                ),
                (true, false) => CheckStatus::Planned,
                (false, true) => CheckStatus::OptIn,
                (false, false) => CheckStatus::Active,
            };
            assert_eq!(code.check_status(), expected, "for {code:?}");
        }
    }
}
