//! Serialized sidecar presentation values, constructed by the source-bound builder.

use serde::Serialize;
use tower_lsp::lsp_types::Range;

/// The current wire shape has no structural `%wor` links and no older variant.
#[derive(Debug, Clone)]
pub(crate) struct AlignmentSidecarSchema;

impl Serialize for AlignmentSidecarSchema {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(2)
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AlignmentSidecarDocument {
    pub schema_version: AlignmentSidecarSchema,
    pub uri: String,
    pub utterances: Vec<AlignmentSidecarUtterance>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AlignmentSidecarUtterance {
    pub utterance_index: usize,
    pub speaker: String,
    pub range: Option<Range>,
    pub timing: Option<SidecarTiming>,
    pub main_units: Vec<AlignmentSidecarMainUnit>,
    pub alignments: AlignmentSidecarLinks,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AlignmentSidecarMainUnit {
    pub alignment_index: usize,
    pub text: String,
    pub range: Option<Range>,
    pub word_id: Option<String>,
    pub inline_timing: Option<SidecarTiming>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AlignmentSidecarLinks {
    pub mor: Vec<AlignmentPairView>,
    pub gra: Vec<AlignmentPairView>,
    pub pho: Vec<AlignmentPairView>,
    pub mod_: Vec<AlignmentPairView>,
    pub sin: Vec<AlignmentPairView>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AlignmentPairView {
    pub source_index: Option<usize>,
    pub target_index: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SidecarTiming {
    pub start_ms: u64,
    pub end_ms: u64,
}
