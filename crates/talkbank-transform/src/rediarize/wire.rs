//! Turns JSON admission and producer provenance.

use talkbank_model::model::SpeakerCode;

use super::{DiarizationTimeline, DiarizationTurn, InvertedSpan, SpeakerTokenError, TimeSpanMs};

/// Why a turns JSON file was rejected. `Json` is malformed input
/// (not JSON, wrong shape, unknown fields); `InvertedTurn` is
/// well-formed JSON whose data is semantically defective.
#[derive(Debug, thiserror::Error)]
pub enum TurnsJsonError {
    /// The text is not valid JSON or does not match the documented
    /// shape (including unknown fields, which are rejected so typos
    /// fail loudly).
    #[error("turns JSON is malformed: {0}")]
    Json(#[from] serde_json::Error),
    /// A turn's span is inverted (`end_ms < start_ms`): defective
    /// diarizer output the caller must fix at the source.
    #[error("turn at index {index}: {source}")]
    InvertedTurn {
        /// 0-based index of the offending turn in the `turns` array.
        index: usize,
        /// The underlying span inversion.
        source: InvertedSpan,
    },
    /// A diarizer label cannot be introduced as a valid CHAT speaker token.
    #[error("track at index {index}: {source}")]
    InvalidTrack {
        /// Zero-based index in the turns array.
        index: usize,
        /// Token admission failure, including model diagnostics when available.
        source: SpeakerTokenError,
    },
}

/// Raw serde mirror of the turns JSON. Unknown fields are rejected:
/// a misspelled `start_ms` must fail the parse, not silently drop
/// timing data.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTurnsFile {
    #[serde(default)]
    source: Option<String>,
    turns: Vec<RawTurn>,
}

/// One raw turn entry as it appears in the JSON.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTurn {
    track: String,
    start_ms: u64,
    end_ms: u64,
}

/// Parse the documented turns JSON into a [`DiarizationTimeline`] with its producer provenance.
/// Rejects malformed JSON, unknown fields, and inverted spans; track
/// codes are taken as given (the producer owns the diarizer-label to
/// CHAT-code mapping).
pub fn parse_turns_json(text: &str) -> Result<DiarizationTimeline, TurnsJsonError> {
    let raw: RawTurnsFile = serde_json::from_str(text)?;
    let mut turns = Vec::with_capacity(raw.turns.len());
    for (index, turn) in raw.turns.into_iter().enumerate() {
        let span = TimeSpanMs::new(turn.start_ms, turn.end_ms)
            .map_err(|source| TurnsJsonError::InvertedTurn { index, source })?;
        turns.push(
            DiarizationTurn::new(SpeakerCode::new(&turn.track), span)
                .map_err(|source| TurnsJsonError::InvalidTrack { index, source })?,
        );
    }
    Ok(DiarizationTimeline::from_turns(turns, raw.source))
}
