//! Severity from the admitted diagnostic code registry.

use super::generated_error_code::ErrorCode;

impl ErrorCode {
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
mod registry_wire_tests {
    use super::*;

    /// Guards: Every published error code roundtrips through its exact wire spelling.
    /// Kind: wire
    /// Not a type: Serde and exact parsing consume external strings. The compiled registry
    ///   must emit the canonical string for each actual code.
    /// State: The generated registry and in-memory JSON values.
    /// Concurrency: All values belong to the test.
    #[test]
    fn published_error_codes_roundtrip_through_the_wire() -> Result<(), serde_json::Error> {
        for code in ErrorCode::iter() {
            let wire = serde_json::to_value(code)?;
            assert_eq!(wire.as_str(), Some(code.as_str()));
            assert_eq!(serde_json::from_value::<ErrorCode>(wire)?, *code);
            assert_eq!(ErrorCode::parse_exact(code.as_str()), Some(*code));
        }
        Ok(())
    }
}
