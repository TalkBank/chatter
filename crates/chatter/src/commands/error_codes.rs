//! `--code` and `--suppress` values, parsed by clap into typed values.
//!
//! Both flags name error codes case-insensitively (`e241`, `E241`), and
//! nothing else: `--suppress` took named groups before 0.35.0 and no longer
//! does. Each parse is a clap
//! `value_parser`, so a value that names nothing real is a usage error
//! (exit 2) naming that value, before the command runs: a typo never
//! reaches a command as a string it has to remember to check. `chatter
//! fix --code` in particular must never let a typo widen a batch run to
//! every code in the catalog.

use talkbank_model::ErrorCode;

/// A `--code` or `--suppress` value that names no known error code.
#[derive(Clone, Debug, thiserror::Error)]
#[error("{value:?} is not a known error code; see `chatter checks list`")]
pub(crate) struct UnknownErrorCode {
    /// The value as typed.
    value: String,
}

/// Parse one `--code` value: a known error code, matched
/// case-insensitively.
pub(crate) fn parse_error_code(raw: &str) -> Result<ErrorCode, UnknownErrorCode> {
    ErrorCode::parse_exact(&raw.to_uppercase()).ok_or_else(|| UnknownErrorCode {
        value: raw.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: known code spelling normalizes case while unknown input is named in refusal
    /// Kind: boundary
    /// Not a type: `talkbank_transform::SuppressedCodes` owns sorted unique ErrorCode values;
    ///   UnknownErrorCode names the refused text. Current CLI text admission policy differs from
    ///   exact internal code identity.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_known_code_parses_case_insensitively_and_an_unknown_one_is_refused() {
        assert_eq!(
            parse_error_code("e241").expect("known"),
            ErrorCode::IllegalUntranscribed
        );
        assert_eq!(
            parse_error_code("E241").expect("known"),
            ErrorCode::IllegalUntranscribed
        );
        for bogus in ["E9999", "bogus"] {
            let refused = parse_error_code(bogus).expect_err("unknown");
            assert!(refused.to_string().contains(bogus));
        }
    }
}
