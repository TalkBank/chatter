//! Ownership of one desktop run across startup, streaming and cancellation.

use std::sync::Arc;

use arc_swap::ArcSwapOption;
use talkbank_transform::Canceller;

use crate::errors::ValidationStartError;
use crate::events::FrontendEvent;
use crate::protocol::ValidationRunId;

/// Constructed only by the session that owns the event's producer.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ValidationEventEnvelope {
    run_id: ValidationRunId,
    event: FrontendEvent,
}

pub(crate) trait Cancellation: Send + Sync {
    fn cancel(&self);
}

impl Cancellation for Canceller {
    fn cancel(&self) {
        Canceller::cancel(self);
    }
}

enum Session<C: Cancellation> {
    Starting(ValidationRunId),
    Running { id: ValidationRunId, canceller: C },
}

impl<C: Cancellation> Session<C> {
    fn id(&self) -> &ValidationRunId {
        match self {
            Self::Starting(id) | Self::Running { id, .. } => id,
        }
    }

    fn cancel(&self) {
        match self {
            Self::Starting(_) => {}
            Self::Running { canceller, .. } => canceller.cancel(),
        }
    }
}

/// The single pending or running request selected by the desktop.
pub(crate) struct ValidationSessions<C: Cancellation = Canceller> {
    current: ArcSwapOption<Session<C>>,
}

impl<C: Cancellation> Default for ValidationSessions<C> {
    fn default() -> Self {
        Self {
            current: ArcSwapOption::empty(),
        }
    }
}

impl<C: Cancellation> ValidationSessions<C> {
    /// Replace prior ownership before startup begins, stopping its active runner.
    pub(crate) fn begin(self: &Arc<Self>, id: ValidationRunId) -> PendingValidation<C> {
        let session = Arc::new(Session::Starting(id));
        if let Some(previous) = self.current.swap(Some(Arc::clone(&session))) {
            previous.cancel();
        }
        PendingValidation(Lease {
            owner: Arc::clone(self),
            session,
        })
    }

    /// Revoke only the named request; a stale caller cannot cancel its successor.
    pub(crate) fn cancel(&self, id: &ValidationRunId) {
        while let Some(session) = self.current.load_full() {
            if session.id() != id {
                return;
            }
            if self.replace(&session, None) {
                session.cancel();
                return;
            }
        }
    }

    fn replace(&self, expected: &Arc<Session<C>>, next: Option<Arc<Session<C>>>) -> bool {
        let previous = self
            .current
            .compare_and_swap(&Some(Arc::clone(expected)), next);
        previous
            .as_ref()
            .is_some_and(|value| Arc::ptr_eq(value, expected))
    }
}

struct Lease<C: Cancellation> {
    owner: Arc<ValidationSessions<C>>,
    session: Arc<Session<C>>,
}

impl<C: Cancellation> Lease<C> {
    fn event(&self, event: FrontendEvent) -> ValidationEventEnvelope {
        ValidationEventEnvelope {
            run_id: self.session.id().clone(),
            event,
        }
    }
}

impl<C: Cancellation> Drop for Lease<C> {
    fn drop(&mut self) {
        if self.owner.replace(&self.session, None) {
            self.session.cancel();
        }
    }
}

/// Startup ownership that must survive cancellation/replacement to admit a runner.
pub(crate) struct PendingValidation<C: Cancellation = Canceller>(Lease<C>);

impl<C: Cancellation> PendingValidation<C> {
    /// Bind startup's cache warning to the requesting run.
    pub(crate) fn cache_unavailable(&self, reason: String) -> ValidationEventEnvelope {
        self.0.event(FrontendEvent::CacheUnavailable { reason })
    }

    /// Consume the producer's paired stream/control only if this lease is current.
    fn admit(
        self,
        stream: StartedValidation<C>,
    ) -> Result<RunningValidation<C>, ValidationStartError> {
        let StartedValidation { events, canceller } = stream;
        let running = Arc::new(Session::Running {
            id: self.0.session.id().clone(),
            canceller,
        });
        if !self
            .0
            .owner
            .replace(&self.0.session, Some(Arc::clone(&running)))
        {
            running.cancel();
            return Err(ValidationStartError::Superseded);
        }
        Ok(RunningValidation {
            lease: Lease {
                owner: Arc::clone(&self.0.owner),
                session: running,
            },
            events,
        })
    }
}

/// The producer keeps its stream and cancellation capability associated.
struct StartedValidation<C: Cancellation> {
    events: crossbeam_channel::Receiver<FrontendEvent>,
    canceller: C,
}

impl PendingValidation<Canceller> {
    /// Start the shared native runner, then admit it against current selection.
    pub(crate) fn start(
        self,
        target: std::path::PathBuf,
        run: &talkbank_transform::ValidationRun,
    ) -> Result<RunningValidation, ValidationStartError> {
        let (events, canceller) =
            crate::validation::validate_target_streaming_with_config(target, run)?;
        self.admit(StartedValidation { events, canceller })
    }
}

/// One admitted runner, its own event stream and identity-bound cleanup.
pub(crate) struct RunningValidation<C: Cancellation = Canceller> {
    lease: Lease<C>,
    events: crossbeam_channel::Receiver<FrontendEvent>,
}

impl<C: Cancellation> RunningValidation<C> {
    /// Read and identify an event from this runner without accepting another stream.
    pub(crate) fn next_event(
        &self,
    ) -> Result<ValidationEventEnvelope, crossbeam_channel::RecvError> {
        self.events.recv().map(|event| self.lease.event(event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct RecordedCancellation(Arc<AtomicBool>);

    impl Cancellation for RecordedCancellation {
        fn cancel(&self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    fn id(value: &str) -> ValidationRunId {
        serde_json::from_value(serde_json::json!(value)).unwrap()
    }

    #[derive(Default)]
    struct ScriptedRunner(Arc<AtomicBool>);

    impl ScriptedRunner {
        fn start(
            &self,
            pending: PendingValidation<RecordedCancellation>,
        ) -> Result<RunningValidation<RecordedCancellation>, ValidationStartError> {
            let (tx, events) = crossbeam_channel::unbounded();
            tx.send(FrontendEvent::Discovering).unwrap();
            drop(tx);
            pending.admit(StartedValidation {
                events,
                canceller: RecordedCancellation(Arc::clone(&self.0)),
            })
        }

        fn cancelled(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    // Test concurrency src-tauri-validation-session-isolation: each test owns its registry,
    // channels and atomics; explicit transition order exercises stale ownership without sleeps or
    // shared process globals.

    // Test state src-tauri-validation-session-state: owned ArcSwap session registry, in-memory
    // channel and atomic cancellation double; no parser worker, filesystem or async runtime is
    // needed for selection policy.

    /// Guards: Revoked pending sessions cancel their produced runner without taking the selected
    ///   slot
    /// Kind: policy
    /// Not a type: The generic lease graph keeps one stream and cancellation capability associated,
    ///   consumes PendingValidation into RunningValidation, and uses pointer-identity
    ///   compare-and-swap for current selection. Actual current-slot admission after cancellation
    ///   or replacement remains a selection policy over mutable external observations.
    /// State: [src-tauri-validation-session-state]
    /// Concurrency: [src-tauri-validation-session-isolation]
    #[test]
    fn cancelled_or_replaced_startup_cannot_take_the_current_slot() {
        let sessions = Arc::new(ValidationSessions::default());
        let cancelled = sessions.begin(id("cancelled"));
        sessions.cancel(&id("cancelled"));
        let cancelled_runner = ScriptedRunner::default();
        let result = cancelled_runner.start(cancelled);
        assert!(matches!(result, Err(ValidationStartError::Superseded)));
        assert!(cancelled_runner.cancelled());
        assert!(sessions.current.load_full().is_none());

        let old = sessions.begin(id("old"));
        let current = sessions.begin(id("current"));
        assert!(matches!(
            ScriptedRunner::default().start(old),
            Err(ValidationStartError::Superseded)
        ));
        assert_eq!(sessions.current.load_full().unwrap().id(), &id("current"));
        drop(current);
        assert!(sessions.current.load_full().is_none());
    }

    /// Guards: Old events cancellation and lease drops preserve the successor run identity
    /// Kind: contract
    /// Not a type: The generic lease graph keeps one stream and cancellation capability associated,
    ///   consumes PendingValidation into RunningValidation, and uses pointer-identity
    ///   compare-and-swap for current selection. The exact old/current event ordering and
    ///   cancellation signals remain dynamic and are observed through the shared finite
    ///   ScriptedRunner.
    /// State: [src-tauri-validation-session-state]
    /// Concurrency: [src-tauri-validation-session-isolation]
    #[test]
    fn stale_cancel_and_completion_preserve_the_new_run_and_events_keep_identity() {
        let sessions = Arc::new(ValidationSessions::default());
        let pending = sessions.begin(id("old"));
        let cache_event = pending.cache_unavailable("offline".into());
        assert_eq!(serde_json::to_value(cache_event).unwrap()["runId"], "old");
        let old_runner = ScriptedRunner::default();
        let active = old_runner.start(pending).unwrap();
        let current = sessions.begin(id("current"));
        let current_runner = ScriptedRunner::default();
        let current = current_runner.start(current).unwrap();
        assert!(old_runner.cancelled());
        sessions.cancel(&id("old"));
        assert_eq!(sessions.current.load_full().unwrap().id(), &id("current"));
        let late = serde_json::to_value(active.next_event().unwrap()).unwrap();
        assert_eq!(
            late,
            serde_json::json!({"runId": "old", "event": {"type": "discovering"}})
        );
        drop(active);
        assert!(!current_runner.cancelled());
        assert_eq!(sessions.current.load_full().unwrap().id(), &id("current"));
        let current_event = serde_json::to_value(current.next_event().unwrap()).unwrap();
        assert_eq!(current_event["runId"], "current");
        sessions.cancel(&id("current"));
        assert!(current_runner.cancelled());
        drop(current);
        assert!(sessions.current.load_full().is_none());
    }

    /// Guards: Desktop JSON requests require a nonempty textual run identity
    /// Kind: wire
    /// Not a type: The generic lease graph keeps one stream and cancellation capability associated,
    ///   consumes PendingValidation into RunningValidation, and uses pointer-identity
    ///   compare-and-swap for current selection. Null, empty text, numeric JSON and a missing runId
    ///   field are external wire bytes which must pass the identity deserializer.
    /// State: [src-tauri-validation-session-state]
    /// Concurrency: [src-tauri-validation-session-isolation]
    #[test]
    fn requests_require_nonempty_run_identity() {
        for invalid in [
            serde_json::Value::Null,
            serde_json::json!(""),
            serde_json::json!(0),
        ] {
            assert!(serde_json::from_value::<ValidationRunId>(invalid).is_err());
        }
        assert!(
            serde_json::from_value::<crate::protocol::commands::CancelValidationRequest>(
                serde_json::json!({})
            )
            .is_err()
        );
        let request: crate::protocol::commands::CancelValidationRequest =
            serde_json::from_value(serde_json::json!({"runId": "requested"})).unwrap();
        assert_eq!(request.run_id, id("requested"));
    }
}
