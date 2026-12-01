//! Stream a valid document with derived language assignments from its authored lines.

use schemars::JsonSchema;
use serde::{Serialize, Serializer};

use crate::model::file::UtteranceLanguageInput;
use crate::model::{ChatFile, Header, LanguageMetadata, Line, Utterance};

use super::json_wire::ChatFileWire;

pub(super) type ChatJson<'source> = ChatFileWire<LinesJson<'source>>;

impl<'source> ChatFileWire<LinesJson<'source>> {
    pub(super) const fn from_valid(file: &'source super::ValidChatFile) -> Self {
        Self {
            lines: LinesJson(file.document()),
        }
    }
}

// The document borrow keeps header and word provenance intact while one
// utterance's language observation is written at a time.
#[derive(JsonSchema)]
#[schemars(transparent, inline)]
pub(super) struct LinesJson<'source>(
    #[schemars(with = "Vec<LineJson<'source>>")] &'source ChatFile,
);

impl Serialize for LinesJson<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let declaration = self.0.language_declaration();
        let lines = self.0.lines().iter().map(|line| match line {
            Line::Header(header) => LineJson::Header {
                header: header.header(),
            },
            Line::Unreadable(line) => LineJson::Unreadable { line },
            Line::Record(record) => LineJson::Record { record },
            Line::Utterance(utterance) => LineJson::Utterance {
                utterance,
                language_analysis: utterance.language_input(declaration),
            },
        });
        serializer.collect_seq(lines)
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(tag = "line_type", rename_all = "lowercase")]
#[schemars(rename = "Line")]
enum LineJson<'source> {
    /// Header line (starts with `@`).
    Header {
        /// Parsed header payload.
        header: &'source Header,
    },
    /// Utterance line and its derived language analysis.
    Utterance {
        #[serde(flatten)]
        utterance: &'source Utterance,
        /// Baseline and per-word assignments in canonical word traversal order.
        /// Computed from the authored declaration and markers at export.
        #[schemars(with = "LanguageMetadata")]
        language_analysis: UtteranceLanguageInput<'source>,
    },
    /// A line no parser could admit, as written. A valid file never
    /// holds one; the arm keeps the export total over the line enum, and the
    /// valid-transcript schema omits it.
    #[schemars(skip)]
    Unreadable {
        #[serde(flatten)]
        line: &'source crate::model::UnreadableLine,
    },
    /// A parser's file-level record. A valid file never holds one, as for
    /// an unreadable line.
    #[schemars(skip)]
    Record {
        #[serde(flatten)]
        record: &'source crate::model::FileRecordLine,
    },
}
