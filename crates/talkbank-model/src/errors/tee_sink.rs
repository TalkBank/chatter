//! Error sink adapter that duplicates diagnostics to two downstream sinks.
//!
//! This adapter is useful when one caller needs both streaming behavior and a
//! local collector. A common pattern is to stream adjusted errors to the user
//! while also collecting them to decide whether a parse step should be rejected.

use crate::{ErrorSink, ParseError};

/// Error sink that forwards each diagnostic to two downstream sinks.
pub struct TeeErrorSink<'a, Primary: ErrorSink + ?Sized, Secondary: ErrorSink + ?Sized> {
    primary: &'a Primary,
    secondary: &'a Secondary,
}

impl<'a, Primary: ErrorSink + ?Sized, Secondary: ErrorSink + ?Sized>
    TeeErrorSink<'a, Primary, Secondary>
{
    /// Create a tee sink that forwards errors to both downstream sinks.
    pub const fn new(primary: &'a Primary, secondary: &'a Secondary) -> Self {
        Self { primary, secondary }
    }
}

impl<Primary: ErrorSink + ?Sized, Secondary: ErrorSink + ?Sized> ErrorSink
    for TeeErrorSink<'_, Primary, Secondary>
{
    /// Forward each error to both downstream sinks.
    fn report(&self, error: ParseError) {
        self.primary.report_ref(&error);
        self.secondary.report(error);
    }

    fn report_ref(&self, error: &ParseError) {
        self.primary.report_ref(error);
        self.secondary.report_ref(error);
    }
}

#[cfg(test)]
mod tests {
    //! Tee sink tests.

    use crate::{
        DiagnosticLocation, ErrorCode, ErrorCollector, ErrorContext, ErrorSink, ParseError,
        TeeErrorSink,
    };

    /// Guards: A tee preserves the complete finding on separate borrowed and owned sinks.
    /// Kind: contract
    /// Not a type: The first observer must see the actual diagnostic by reference.
    ///   The retaining sink must receive that diagnostic in order, including when
    ///   the producer itself borrows it.
    /// State: Two private in-memory sinks and the original diagnostic bytes.
    /// Concurrency: none
    #[test]
    fn tee_sink_reports_to_both_downstreams() {
        /// Keeps what it was lent apart from what it was given, so the test
        /// can say the tee only ever lends to its first observer.
        #[derive(Default)]
        struct BorrowObserver {
            borrowed: ErrorCollector,
            owned: ErrorCollector,
        }

        impl ErrorSink for BorrowObserver {
            fn report(&self, error: ParseError) {
                self.owned.report(error);
            }

            fn report_ref(&self, error: &ParseError) {
                self.borrowed.report_ref(error);
            }
        }

        let primary = BorrowObserver::default();
        let retained = ErrorCollector::new();
        let tee = TeeErrorSink::new(&primary, &retained);

        let first = ParseError::new(
            ErrorCode::InternalError,
            DiagnosticLocation::from_offsets(0, 1),
            ErrorContext::new("test", crate::Span::new(0, 1), "t"),
            "producer failure",
        );
        let second = ParseError::at_span(
            ErrorCode::MissingEndHeader,
            crate::Span::new(4, 4),
            "missing @End",
        );
        tee.report(first.clone());
        tee.report_ref(&second);

        assert!(primary.owned.is_empty());
        assert_eq!(primary.borrowed.into_vec(), [first.clone(), second.clone()]);
        assert_eq!(retained.into_vec(), [first, second]);
    }
}
