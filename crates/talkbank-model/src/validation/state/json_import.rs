//! Model JSON enters the model only as a valid transcript.
//!
//! Both import methods use one private shape. Import refuses any line
//! that did not parse, then runs the selected construction validation with
//! alignment recomputed from the admitted tiers. What a valid file's JSON
//! carries as `alignments` is presentation of that computation, so it is
//! never trusted on the way in. The same applies to the derived language
//! analysis, which the export view resolves from the authored text.

use crate::model::{ChatFileLines, RecoveryFault, TranscriptName};
use crate::{ChatFile, NullErrorSink, RecoveredContent, RuleSelection};

use super::json_wire::ChatFileWire;
use super::{AdmittedConstruction, ValidChatFile, ValidationFailure};

/// Why model JSON did not become a [`ValidChatFile`].
#[derive(Debug, thiserror::Error)]
pub enum JsonImportRefusal {
    /// The text is not CHAT model JSON: serde could not read it.
    #[error("not CHAT model JSON: {0}")]
    Malformed(#[from] serde_json::Error),
    /// The document holds a line that did not parse (an unparsed header or
    /// structured tier, or an unreadable text tier): it describes a file
    /// with parse errors. A recorded tool failure among the lines is the
    /// tool's fault, not the transcript's ([`RecoveredContent::fault`]),
    /// and is described as such.
    #[error("{place}: {reason}", place = .0, reason = refusal_reason(.0.fault()))]
    Recovered(RecoveredContent),
    /// The model failed validation; the failure holds every diagnostic.
    #[error(transparent)]
    Rejected(Box<ValidationFailure>),
}

/// Why a document recording a recovery is refused, by whose fault it is:
/// a transcript defect is fixed in the CHAT, a tool failure is not the
/// transcript's.
const fn refusal_reason(fault: RecoveryFault) -> &'static str {
    match fault {
        RecoveryFault::Transcript => {
            "the JSON describes a file with parse errors, which must be fixed in the CHAT source first"
        }
        RecoveryFault::Tool => {
            "the JSON records that the tool failed while parsing; the CHAT was not judged"
        }
    }
}

impl ValidChatFile {
    /// Read a valid transcript under the default rules and the given name.
    ///
    /// # Errors
    /// See [`Self::from_json_with_rules`].
    pub fn from_json(text: &str, name: TranscriptName<'_>) -> Result<Self, JsonImportRefusal> {
        Self::from_json_with_rules(text, name, RuleSelection::new())
    }

    /// Read a valid transcript under this name and rule selection.
    ///
    /// Admission refuses unreadable transcript content before construction
    /// validation. Construction derives alignment from the admitted model.
    /// Future exports derive language from the authored headers and markers.
    ///
    /// # Errors
    /// [`JsonImportRefusal::Malformed`] for text serde cannot read,
    /// [`JsonImportRefusal::Recovered`] for a recovery node, and
    /// [`JsonImportRefusal::Rejected`] for a model that fails validation.
    pub fn from_json_with_rules(
        text: &str,
        name: TranscriptName<'_>,
        rules: RuleSelection,
    ) -> Result<Self, JsonImportRefusal> {
        let ChatFileWire { lines } = serde_json::from_str::<ChatFileWire<ChatFileLines>>(text)?;
        AdmittedConstruction::admit(ChatFile::imported(lines))
            .map_err(|refused| JsonImportRefusal::Recovered(refused.recovered))?
            .prepare_authored()
            .validate(rules, &NullErrorSink, name)
            .map_err(|failure| JsonImportRefusal::Rejected(Box::new(failure)))
    }
}
