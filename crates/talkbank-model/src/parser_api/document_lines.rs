//! Emitted document lines and the omission policy observed at each insertion.

use crate::model::content::word::ca::NormalizeCaOmissions;
use crate::model::{CaOptionEffect, ChatFile, Header, Line, Utterance};

/// Lines produced by a backend, with the options observed from those very lines.
///
/// The parse funnel consumes this builder, applies document omissions once,
/// and keeps the completed interpretation with the read-only file.
#[derive(Default)]
pub struct DocumentLines {
    lines: Vec<Line>,
    omissions: DocumentOmissionContext,
}

impl DocumentLines {
    /// Start empty, using capacity only as an allocation hint.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let mut result = Self::default();
        let _ = result.lines.try_reserve_exact(capacity);
        result
    }

    /// Append a line and observe its options if it carries them.
    pub fn push(&mut self, line: Line) {
        self.omissions.observe(&line);
        self.lines.push(line);
    }

    /// Number of lines already emitted.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether the backend emitted any lines.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Allow a backend to finish an utterance without changing header options.
    pub fn utterance_mut(&mut self, line: usize) -> Option<&mut Utterance> {
        match self.lines.get_mut(line)? {
            Line::Utterance(utterance) => Some(utterance),
            Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
        }
    }

    /// Take the trailing utterance for completion, leaving every other line in place.
    pub fn take_trailing_utterance(&mut self) -> Option<Box<Utterance>> {
        match self.lines.pop() {
            Some(Line::Utterance(utterance)) => Some(utterance),
            other => {
                self.lines.extend(other);
                None
            }
        }
    }

    pub(crate) fn finish(mut self) -> (ChatFile, DocumentOmissionContext) {
        if self.omissions != DocumentOmissionContext::Standard {
            for line in &mut self.lines {
                if let Line::Utterance(utterance) = line {
                    utterance.normalize_ca_omissions();
                }
            }
        }
        (ChatFile::new(self.lines), self.omissions)
    }
}

impl Extend<Line> for DocumentLines {
    fn extend<T: IntoIterator<Item = Line>>(&mut self, lines: T) {
        for line in lines {
            self.push(line);
        }
    }
}

impl FromIterator<Line> for DocumentLines {
    fn from_iter<T: IntoIterator<Item = Line>>(lines: T) -> Self {
        let mut omissions = DocumentOmissionContext::default();
        let lines = lines
            .into_iter()
            .inspect(|line| omissions.observe(line))
            .collect();
        Self { lines, omissions }
    }
}

/// Once held by a parsed file, these cases record completed normalization.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocumentOmissionContext {
    #[default]
    Standard,
    /// The effective (last) options header enables omissions.
    Ca,
    /// An earlier header enabled the whole-file normalization, but the last
    /// header does not supply CA context for fragment interpretation.
    EarlierCa,
}

impl DocumentOmissionContext {
    fn observe(&mut self, line: &Line) {
        let Some(Header::Options { options }) = line.as_header() else {
            return;
        };
        let enables_omissions = options
            .iter()
            .any(|option| option.has_effect(CaOptionEffect::ParentheticalIsCaOmission));
        *self = match (*self, enables_omissions) {
            (_, true) => Self::Ca,
            (Self::Ca | Self::EarlierCa, false) => Self::EarlierCa,
            (Self::Standard, false) => Self::Standard,
        };
    }

    /// Interpret the extracted turn using the completed document work.
    pub(super) fn interpret(
        self,
        utterance: Utterance,
        caller: &super::FragmentSemanticContext,
    ) -> Result<Utterance, crate::Location> {
        match self {
            Self::Ca => Ok(utterance),
            Self::EarlierCa
                if caller
                    .conversation_mode()
                    .has_effect(CaOptionEffect::ParentheticalIsCaOmission) =>
            {
                Ok(utterance)
            }
            Self::EarlierCa | Self::Standard => caller.interpret_tier(utterance),
        }
    }
}
