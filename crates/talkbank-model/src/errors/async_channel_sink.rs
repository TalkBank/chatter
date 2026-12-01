//! Async-compatible error sink implementations.
//!
//! These sinks live in the core error subsystem because they are still just
//! diagnostic consumers. They are used by async runtimes and async-facing
//! integrations, but they are not part of validation orchestration itself.

use crate::{ErrorSink, ErrorVec, ParseError};

/// Async-compatible [`ErrorSink`] that forwards diagnostics over an MPSC channel.
///
/// Sends errors through Tokio's unbounded MPSC channel for async consumers.
/// This is useful for streaming validation results to async tasks, websocket
/// broadcasters, or other async coordination layers.
#[cfg(feature = "async")]
pub struct AsyncChannelErrorSink {
    sender: tokio::sync::mpsc::UnboundedSender<ParseError>,
}

#[cfg(feature = "async")]
impl AsyncChannelErrorSink {
    /// Create a sink that forwards parse errors to the provided channel.
    pub fn new(sender: tokio::sync::mpsc::UnboundedSender<ParseError>) -> Self {
        Self { sender }
    }
}

#[cfg(feature = "async")]
impl ErrorSink for AsyncChannelErrorSink {
    /// Send one error into the async channel.
    fn report(&self, error: ParseError) {
        let _ = self.sender.send(error);
    }

    /// Send a batch of errors into the async channel.
    fn report_all(&self, errors: Vec<ParseError>) {
        for error in errors {
            self.report(error);
        }
    }

    /// Send an [`ErrorVec`] into the async channel.
    fn report_vec(&self, errors: ErrorVec) {
        self.report_all(errors.into_vec());
    }
}

#[cfg(all(test, feature = "async"))]
mod tests {
    //! Async sink tests.

    use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};

    use super::AsyncChannelErrorSink;

    /// Channel-backed async sinks should forward reported diagnostics.
    /// Guards: The actual Tokio receiver obtains the reported IllegalUntranscribed finding.
    /// Kind: contract
    /// Not a type: AsyncChannelErrorSink owns the sending capability while the runtime owns
    ///   receiver readiness. The asynchronous channel effect must deliver the supplied payload
    ///   through its real adapter.
    /// State: A test-owned Tokio runtime and unbounded sender/receiver pair observe actual
    ///   asynchronous transport.
    /// Concurrency: The pair is private and receiver readiness is awaited directly.
    #[tokio::test]
    async fn async_channel_sink_forwards_errors() -> Result<(), String> {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let sink = AsyncChannelErrorSink::new(tx);

        sink.report(ParseError::new(
            ErrorCode::IllegalUntranscribed,
            DiagnosticLocation::at_offset(0),
            ErrorContext::new("test", crate::Span::new(0, 4), "test"),
            "Test error",
        ));

        let received = rx
            .recv()
            .await
            .ok_or_else(|| "expected one error".to_string())?;
        assert_eq!(received.code, ErrorCode::IllegalUntranscribed);
        Ok(())
    }
}
