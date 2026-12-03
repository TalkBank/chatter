//! Core `ChatFile` type and line-container wrappers.
//!
//! CHAT reference anchors:
//! - [File headers](https://talkbank.org/0info/manuals/CHAT.html#Headers)
//! - [Participants header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header)
//! - [ID header](https://talkbank.org/0info/manuals/CHAT.html#ID_Header)

use crate::ErrorSink;
use crate::validation::{Validate, ValidationContext};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use talkbank_derive::{SemanticEq, SpanShift};

use crate::Line;

/// Top-level CHAT transcript model.
///
/// `ChatFile` preserves transcript line ordering and carries parser-derived
/// headers. Source coordinate indexes belong to immutable source owners.
///
/// # Structure
///
/// A CHAT file is a sequence of lines where each line is either:
/// - **Header**: Metadata starting with `@` (e.g., `@Begin`, `@Comment`)
/// - **Utterance**: Transcribed speech with main tier and dependent tiers
///
/// Headers and utterances are **interleaved** to preserve file structure:
///
/// ```text
/// @UTF8
/// @Begin
/// *CHI: hello .
/// @Comment: Between utterances
/// *MOT: hi .
/// @End
/// ```
///
/// # CHAT Manual Reference
///
/// - [CHAT Format Overview](https://talkbank.org/0info/manuals/CHAT.html)
/// - [File Structure](https://talkbank.org/0info/manuals/CHAT.html#Headers)
///
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, SemanticEq, SpanShift)]
pub struct ChatFile {
    /// Sequence of lines (headers + utterances) in file order.
    ///
    /// The vector preserves exact interleaving from source text.
    ///
    /// Headers and utterances can appear in any order, though typical files have:
    /// - File headers at the beginning (@UTF8, @Begin, @Participants, @ID)
    /// - Utterances in the middle
    /// - Comments and notes interleaved with utterances
    /// - @End header at the end
    ///
    /// Private: read them with [`ChatFile::lines`], edit them in place with
    /// [`ChatFile::lines_mut`], or rebuild them with [`ChatFile::edit_lines`].
    lines: ChatFileLines,
}

impl ChatFile {
    /// Build a mutable file whose metadata is derived from its current headers.
    #[must_use]
    pub fn new(lines: Vec<Line>) -> Self {
        Self {
            lines: lines.into(),
        }
    }

    /// The file's lines, in file order, for reading.
    #[must_use]
    pub const fn lines(&self) -> &ChatFileLines {
        &self.lines
    }

    /// The file's lines, for editing in place.
    ///
    /// An editable file never comes from a parse that recovered: a parse's
    /// model is a read-only [`LenientChatFile`](crate::LenientChatFile),
    /// released for editing only when it records no recovery, and its view
    /// ([`ReadOnlyChatFile`](crate::ReadOnlyChatFile)) has no copy route to a
    /// `ChatFile`. A new file built from lines copied out of a parse is new
    /// construction: its copied lines keep their records, the file-level
    /// record line among them, unless the copy leaves them out.
    pub fn lines_mut(&mut self) -> &mut ChatFileLines {
        &mut self.lines
    }

    /// Write `declaration` as the file's `@Languages`, the one owner of that
    /// header rewrite for transforms that reorder, relabel or extend it.
    ///
    /// # Errors
    ///
    /// [`LanguageDeclarationError::Absent`](crate::model::LanguageDeclarationError::Absent)
    /// when the file has no structured `@Languages` header to write.
    pub fn replace_language_declaration(
        &mut self,
        declaration: crate::model::DeclaredLanguagesRef<'_>,
    ) -> Result<(), crate::model::LanguageDeclarationError> {
        let mut written = false;
        for line in self.lines.0.iter_mut() {
            if let Line::Header(header) = line
                && let crate::model::Header::Languages { codes } = header.header_mut()
            {
                *codes = crate::model::LanguageCodes::new(declaration.to_vec());
                written = true;
            }
        }
        if written {
            Ok(())
        } else {
            Err(crate::model::LanguageDeclarationError::Absent)
        }
    }

    /// Name `to` wherever an `@ID` language field names `from`, returning
    /// how many `@ID` headers changed. Each field is relabelled by
    /// [`IdLanguages::retag`](crate::model::IdLanguages::retag), so a
    /// language retag can move the `@ID` fields together with `@Languages`
    /// and never leave a participant declared in a language the file no
    /// longer names (E519).
    pub fn retag_id_languages(
        &mut self,
        from: &crate::model::LanguageCode,
        to: &crate::model::LanguageCode,
    ) -> usize {
        let mut changed = 0;
        for line in self.lines.0.iter_mut() {
            if let Line::Header(header) = line
                && let crate::model::Header::ID(id) = header.header_mut()
                && id.language.retag(from, to)
            {
                changed += 1;
            }
        }
        changed
    }

    /// Rebuild the file's owned lines in place with `f`. Like every edit, it
    /// needs an editable file, which a recovered parse never yields.
    pub fn edit_lines(&mut self, f: impl FnOnce(Vec<Line>) -> Vec<Line>) {
        let lines = std::mem::take(&mut self.lines.0);
        self.lines.0 = f(lines);
    }

    /// The owned lines of an admitted file. Crate-private, as the release of
    /// an admitted parse's lines belongs to its admitted owner
    /// ([`ErrorFreeChatFile::into_lines`](crate::ErrorFreeChatFile::into_lines)).
    pub(crate) fn into_unrecorded_lines(self) -> Vec<Line> {
        self.lines.0
    }

    /// A file of lines read back from model JSON.
    pub(crate) const fn imported(lines: ChatFileLines) -> Self {
        Self { lines }
    }
}

/// A parser's file-level record: why a reported error is recorded on the
/// file rather than on a line.
///
/// Held as a line of the file ([`crate::Line::Record`]), so it travels with
/// the lines; only a parse makes one, and construction and JSON admission
/// refuse a file holding one. Written as `{"line_type": "record",
/// "recovered": "unplaced_error"}` (or `"tool_failure"`) among the lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileRecovery {
    /// An invalidity the parser reported with no position, or in a file
    /// with no line to hold it (an empty file).
    UnplacedError,
    /// The tool failed: a diagnostic of kind internal failure. The file is
    /// refused, without asserting that a particular line is damaged.
    ToolFailure,
}

impl FileRecovery {
    /// Whose fault the record names: an unplaced error is a finding about
    /// the transcript, a tool failure is not.
    #[must_use]
    pub const fn fault(self) -> RecoveryFault {
        match self {
            Self::UnplacedError => RecoveryFault::Transcript,
            Self::ToolFailure => RecoveryFault::Tool,
        }
    }
}

/// Whose fault a recorded recovery is, so a refusal blames the right party:
/// the transcript (an input defect to fix in the CHAT) or the tool (an
/// internal failure; the CHAT was not judged).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryFault {
    /// The CHAT did not parse there.
    Transcript,
    /// The tool failed while parsing; nothing is asserted about the CHAT.
    Tool,
}

impl FileRecovery {
    /// `recorded` joined with a newly recorded `recovery`. A tool failure
    /// outranks an unplaced error: once recorded, the file names the tool
    /// failure.
    pub(crate) const fn joined(recorded: Option<Self>, recovery: Self) -> Self {
        match (recorded, recovery) {
            (Some(Self::ToolFailure), _) | (_, Self::ToolFailure) => Self::ToolFailure,
            (Some(Self::UnplacedError) | None, Self::UnplacedError) => Self::UnplacedError,
        }
    }
}

/// Newtype wrapper around a list of lines in a CHAT file.
///
/// Preserves the interleaved ordering of headers and utterances.
///
/// # Reference
///
/// - [File headers](https://talkbank.org/0info/manuals/CHAT.html#Headers)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct ChatFileLines(Vec<Line>);

// Deliberately NOT `collection_newtype_ops!`: no consuming accessor (`take`,
// `into_vec`, owned `IntoIterator`). Owned lines come out only through the
// file's own transitions (`ChatFile::edit_lines` and `ChatFile::lines_mut`), so a
// rebuild is always a named shape; anything else is a copy, which is new
// content. An editable file holds no parse record to protect: a parse's
// model is the read-only `LenientChatFile`, which has neither these
// accessors nor `lines_mut`.
impl ChatFileLines {
    /// Borrows the lines.
    #[must_use]
    pub fn as_slice(&self) -> &[Line] {
        &self.0
    }

    /// Borrows the lines for element mutation; the count cannot change
    /// through it.
    pub fn as_mut_slice(&mut self) -> &mut [Line] {
        &mut self.0
    }

    /// Keeps only the lines matching `f`.
    pub fn retain(&mut self, f: impl FnMut(&Line) -> bool) {
        self.0.retain(f);
    }

    /// Inserts a line at `index`, shifting the rest right.
    ///
    /// A NAMED length-changing operation, so insertions happen at sites the
    /// type can see rather than through a raw `Vec`. A future invariant (a
    /// CHAT file's headers precede its utterances) COULD then be enforced
    /// here, but none is today, and this is not yet the only door:
    /// `From<Vec<Line>>` still builds one from an arbitrary list in a single
    /// call. See `collection_newtype_ops!` in `model/macros.rs`.
    ///
    /// # Panics
    ///
    /// If `index > len`, like `Vec::insert`.
    pub fn insert(&mut self, index: usize, line: Line) {
        self.0.insert(index, line);
    }

    /// Removes and returns the line at `index`, shifting the rest left.
    ///
    /// The other named length-changing operation; see [`Self::insert`].
    ///
    /// # Panics
    ///
    /// If `index >= len`, like `Vec::remove`.
    pub fn remove(&mut self, index: usize) -> Line {
        self.0.remove(index)
    }
}

impl ChatFileLines {
    /// Wrap line values while preserving file order.
    ///
    /// The wrapper exists to keep a typed boundary around the interleaved line
    /// stream while still exposing `Vec` ergonomics through `Deref`.
    #[must_use]
    pub const fn new(lines: Vec<Line>) -> Self {
        Self(lines)
    }

    /// Return `true` when the file has no lines.
    ///
    /// This check is intentionally structural and does not inspect header state.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for ChatFileLines {
    type Target = Vec<Line>;

    /// Borrows the underlying line vector.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<Line>> for ChatFileLines {
    /// Wraps owned lines without copying.
    fn from(lines: Vec<Line>) -> Self {
        Self(lines)
    }
}

impl<'a> IntoIterator for &'a ChatFileLines {
    type Item = &'a Line;
    type IntoIter = std::slice::Iter<'a, Line>;

    /// Iterates immutably over file lines.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut ChatFileLines {
    type Item = &'a mut Line;
    type IntoIter = std::slice::IterMut<'a, Line>;

    /// Iterates mutably over file lines.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

impl Validate for ChatFileLines {
    /// Line-level validation is driven from `ChatFile` where header/order context exists.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}
