//! When a failed request is tried again, and after how long.
//!
//! The policy is adapted from OpenAI's official Python client (`openai-python`,
//! `_base_client.py` and `_constants.py`): the same retryable statuses, first
//! and longest wait, and longest server-requested wait. The doubling waits
//! come from `backon`. Its blocking retry wrapper cannot take a wait from the
//! server, so the loop here draws on its delay sequence directly.

use std::time::{Duration, SystemTime};

use backon::{BackoffBuilder, ExponentialBuilder};
use ureq::http::StatusCode;

use talkbank_transform::speaker_id::JudgmentError;

use crate::http_provider::{ProviderNotice, RetryCount};

/// The wait before the first retry; each later wait doubles, up to
/// [`LONGEST_WAIT`]. Random jitter adds up to as much again, so parallel
/// callers do not retry in step.
const FIRST_WAIT: Duration = Duration::from_millis(500);

/// The longest wait we choose ourselves, before jitter.
const LONGEST_WAIT: Duration = Duration::from_secs(8);

/// The longest wait we accept from a server. A request refused for longer
/// than this fails at once: retrying sooner would be refused again, and a
/// command that sleeps for an hour looks hung.
const LONGEST_SERVER_WAIT: Duration = Duration::from_secs(120);

/// What one HTTP attempt came to.
#[derive(Debug)]
pub enum AttemptOutcome {
    /// A successful (2xx) response with its body text.
    Body(String),
    /// A failure that another attempt may get past.
    Retryable {
        /// What went wrong, for the messages.
        reason: String,
        /// The wait the server asked for, if it asked.
        server_wait: Option<Duration>,
    },
    /// A failure that the same request would meet again.
    Fatal(String),
}

impl AttemptOutcome {
    /// Classify a response that is not a success, from its status and its
    /// `Retry-After` header. A timeout, a lock conflict, a rate limit or a
    /// server error may clear by itself, unless the server asks for a longer
    /// wait than [`LONGEST_SERVER_WAIT`].
    pub fn from_refusal(status: StatusCode, retry_after: Option<&str>, now: SystemTime) -> Self {
        let reason = format!("endpoint returned HTTP {}", status.as_u16());
        let may_clear = matches!(
            status,
            StatusCode::REQUEST_TIMEOUT | StatusCode::CONFLICT | StatusCode::TOO_MANY_REQUESTS
        ) || status.is_server_error();
        if !may_clear {
            return Self::Fatal(reason);
        }
        match retry_after.and_then(|value| parse_retry_after(value, now)) {
            Some(asked) if asked > LONGEST_SERVER_WAIT => Self::Fatal(format!(
                "{reason} and asked for a wait of {} s, more than the {} s allowed",
                asked.as_secs(),
                LONGEST_SERVER_WAIT.as_secs()
            )),
            server_wait => Self::Retryable {
                reason,
                server_wait,
            },
        }
    }
}

/// Read a `Retry-After` value, which is a number of seconds or an HTTP date.
/// `None` when it names no wait: unreadable, zero, or already past.
fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    let wait = match value.parse::<f64>() {
        Ok(seconds) => Duration::try_from_secs_f64(seconds).ok()?,
        Err(_) => httpdate::parse_http_date(value)
            .ok()?
            .duration_since(now)
            .ok()?,
    };
    (!wait.is_zero()).then_some(wait)
}

/// Make attempts until one succeeds, one fails for good, or `count` retries
/// are spent. Each retry is announced through `notify`, then waited for
/// through `sleep`.
pub fn attempt_with_retries(
    count: RetryCount,
    notify: impl Fn(&ProviderNotice),
    mut sleep: impl FnMut(Duration),
    mut attempt: impl FnMut() -> AttemptOutcome,
) -> Result<String, JudgmentError> {
    let waits = ExponentialBuilder::new()
        .with_min_delay(FIRST_WAIT)
        .with_max_delay(LONGEST_WAIT)
        .with_jitter()
        .without_max_times()
        .build();
    // One pair is the authority for one retry.
    let mut retries = (0..count.0).zip(waits);
    loop {
        let (reason, server_wait) = match attempt() {
            AttemptOutcome::Body(body) => return Ok(body),
            AttemptOutcome::Fatal(reason) => return Err(JudgmentError::Provider(reason)),
            AttemptOutcome::Retryable {
                reason,
                server_wait,
            } => (reason, server_wait),
        };
        let Some((_, own_wait)) = retries.next() else {
            return Err(JudgmentError::Provider(format!(
                "request failed after {} attempt(s): {reason}",
                u64::from(count.0) + 1
            )));
        };
        let wait = server_wait.unwrap_or(own_wait);
        notify(&ProviderNotice::Retrying { reason, wait });
        sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test state talkbank-llm-retry-state: none. Attempts come from an owned finite script and
    // waits are recorded, never slept.

    /// Run the policy over a finite script. Returns the result, the waits it
    /// asked for and how many scripted attempts it left unused. An exhausted
    /// script is a fatal attempt, so an unauthorized retry fails its test.
    fn run<const N: usize>(
        budget: u32,
        script: [AttemptOutcome; N],
    ) -> (Result<String, JudgmentError>, Vec<Duration>, usize) {
        let mut script = script.into_iter();
        let mut waits = Vec::new();
        let result = attempt_with_retries(
            RetryCount(budget),
            |_| (),
            |wait| waits.push(wait),
            || {
                script
                    .next()
                    .unwrap_or_else(|| AttemptOutcome::Fatal("attempt script exhausted".into()))
            },
        );
        (result, waits, script.len())
    }

    fn failure(reason: &str, server_wait: Option<Duration>) -> AttemptOutcome {
        AttemptOutcome::Retryable {
            reason: reason.into(),
            server_wait,
        }
    }

    /// Guards: retryable failures use exactly the granted retries, waiting
    ///   before each, and report the last reason. Retries used to be immediate.
    /// Kind: policy
    /// Not a type: each retry draws its authority and wait as one pair; how
    ///   many and how long are choices of the policy.
    /// State: [talkbank-llm-retry-state]
    /// Concurrency: none
    #[test]
    fn retries_wait_then_fail_when_the_budget_is_spent() {
        let (result, waits, unused) = run(
            2,
            [
                failure("first", None),
                failure("second", None),
                failure("third", None),
            ],
        );
        assert!(
            matches!(result, Err(JudgmentError::Provider(reason)) if reason == "request failed after 3 attempt(s): third")
        );
        assert_eq!(unused, 0);
        assert!(
            matches!(waits[..], [first, second] if first >= FIRST_WAIT && second >= 2 * FIRST_WAIT),
            "{waits:?}"
        );
    }

    /// Guards: a failure the same request would meet again ends at once.
    /// Kind: policy
    /// Not a type: the closed outcome carries the decision; that the loop
    ///   obeys it without another attempt is its behaviour.
    /// State: [talkbank-llm-retry-state]
    /// Concurrency: none
    #[test]
    fn a_fatal_failure_is_not_retried() {
        let (result, waits, unused) = run(
            3,
            [
                AttemptOutcome::Fatal("HTTP 400".into()),
                AttemptOutcome::Body("must remain unused".into()),
            ],
        );
        assert!(matches!(result, Err(JudgmentError::Provider(reason)) if reason == "HTTP 400"));
        assert_eq!((waits.len(), unused), (0, 1));
    }

    /// Guards: the wait a server asks for replaces ours.
    /// Kind: policy
    /// Not a type: both waits are durations, and which one wins is the policy.
    /// State: [talkbank-llm-retry-state]
    /// Concurrency: none
    #[test]
    fn a_server_wait_replaces_ours() {
        let (result, waits, _) = run(
            1,
            [
                failure("HTTP 429", Some(LONGEST_SERVER_WAIT)),
                AttemptOutcome::Body("answer".into()),
            ],
        );
        assert!(matches!(result.as_deref(), Ok("answer")));
        assert_eq!(waits, [LONGEST_SERVER_WAIT]);
    }

    /// Guards: rate limits and server errors may be retried, refusals of the
    ///   request itself and over-long waits may not. A rate limit used to end
    ///   the run.
    /// Kind: policy
    /// Not a type: which statuses may clear, and how long is too long, are
    ///   conventions about numbers a server sends.
    /// State: none
    /// Concurrency: none
    #[test]
    fn refusals_that_may_clear_are_retryable() -> Result<(), Box<dyn std::error::Error>> {
        for (code, retry_after, retryable) in [
            (408, None, true),
            (409, None, true),
            (429, Some("120"), true),
            (429, Some("121"), false),
            (500, None, true),
            (503, None, true),
            (307, None, false),
            (400, Some("1"), false),
            (401, None, false),
            (404, None, false),
        ] {
            let outcome = AttemptOutcome::from_refusal(
                StatusCode::from_u16(code)?,
                retry_after,
                SystemTime::UNIX_EPOCH,
            );
            assert_eq!(
                matches!(outcome, AttemptOutcome::Retryable { .. }),
                retryable,
                "{outcome:?}"
            );
        }
        Ok(())
    }

    /// Guards: both written forms of `Retry-After` are read, and a value that
    ///   names no wait leaves ours in force.
    /// Kind: boundary
    /// Not a type: the value is header text a server wrote.
    /// State: none
    /// Concurrency: none
    #[test]
    fn retry_after_is_seconds_or_a_date() -> Result<(), Box<dyn std::error::Error>> {
        let now = httpdate::parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT")?;
        for (value, expected) in [
            ("7", Some(7)),
            ("Wed, 21 Oct 2015 07:28:30 GMT", Some(30)),
            ("Wed, 21 Oct 2015 07:27:00 GMT", None),
            ("0", None),
            ("-1", None),
            ("soon", None),
        ] {
            assert_eq!(
                parse_retry_after(value, now),
                expected.map(Duration::from_secs),
                "{value}"
            );
        }
        Ok(())
    }
}
