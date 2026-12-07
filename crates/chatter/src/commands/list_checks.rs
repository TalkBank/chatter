//! Implementation of `chatter checks list`.
//!
//! Prints every known error code together with its implementation status
//! (Active, Opt-in or Planned). This gives users and successors a human-readable
//! view of which validation checks the running binary enforces and which
//! are only documented on their `spec/rules/<CODE>/` page.
//!
//! `ErrorCode::check_status()` is generated from the status metadata supplied
//! by `spec/codes/error-codes.toml`. The listing uses that typed status when
//! choosing labels and counting checks.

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
