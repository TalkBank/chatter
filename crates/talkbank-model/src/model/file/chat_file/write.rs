//! CHAT text serialization for a whole file's lines.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//!
//! # Why this is not `impl WriteChat for ChatFile`
//!
//! A [`ChatFile`] claims nothing: a parser's recovered model, a builder's
//! draft and an edit in progress are all `ChatFile`s. When the whole-file
//! writer was public on it, any of those could be written out as a
//! transcript, so a writer's output said nothing about the file it wrote.
//! The canonical writer now belongs to
//! [`ValidChatFile`](crate::validation::ValidChatFile) alone; this crate-private
//! routine is the shared body it calls. Code holding only a source model
//! writes nothing; it validates first (`ChatFile::validate_construction`), or,
//! for unchanged output, writes the original source bytes it parsed.
//!
//! # Diagnostic text of a model of unknown standing
//!
//! A tool still has to show a person the model that failed: what a parser
//! retained, what an edit produced before validation refused it. That is
//! [`ChatFile::unvalidated_text`], whose result is an
//! [`UnvalidatedChatText`]: the same rendering, typed as text that claims
//! nothing. It is not a `WriteChat` value, a `&str` or a `String`, so no API
//! that takes CHAT accepts it; its one conversion names what it is.
//!
//! The writer assumes `self.lines` is already normalized, so headers carry
//! canonical label metadata and utterance writers are responsible for trailing
//! newline placement.

use std::ops::Range;

use super::ChatFile;
use crate::Line;

/// Each successful write consumes a complete UTF-8 prefix of the exact
/// source. Its remaining length determines the next boundary.
struct CompareTo<'a> {
    rest: &'a str,
}

impl std::fmt::Write for CompareTo<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let rest = self.rest.strip_prefix(text).ok_or(std::fmt::Error)?;
        self.rest = rest;
        Ok(())
    }
}

impl ChatFile {
    /// Serializes file contents in stored line order.
    ///
    /// Preserves header/utterance interleaving exactly as stored in `self.lines`.
    /// This guarantees deterministic roundtrip output for files that contain
    /// interstitial headers between utterances. Header lines are newline-
    /// terminated here, while utterance writers own their own trailing-line
    /// behavior to match CHAT multi-line tier formatting.
    pub(crate) fn write_lines<W: crate::model::ChatWriter>(
        &self,
        w: &mut W,
    ) -> Result<(), W::Error> {
        for line in self.lines() {
            line.write_file_line(w)?;
        }
        Ok(())
    }
}

/// The rendering of a model that no validation has accepted, for a person
/// diagnosing it: a recovered parse, a draft, a refused edit.
///
/// It is text about a model, never a transcript. It has two named routes
/// out and no other: [`Self::into_unvalidated_string`] for an owned
/// `String`, and [`Self::write_unvalidated`] to stream into a formatter or
/// any other `std::fmt::Write` sink. It has no `Display` (so no
/// `to_string()` and no `format!("{}")`), no `Deref<Target = str>`, no
/// `AsRef<str>`, no `Into<String>` and no
/// [`WriteChat`](crate::WriteChat), so it cannot reach text, or anything
/// that expects valid CHAT, without one of those two names at the call. A
/// valid transcript is written by its own writer
/// ([`ValidChatFile`](crate::validation::ValidChatFile)).
///
/// A file-level recovery record has no text, so this rendering does not show
/// it; what a recovered parse lost is in its diagnostics.
///
/// Guards: the rendering of an unvalidated model is not a canonical writer's input.
/// Kind: contract
/// Not a type: this compiler control pins the absence of `WriteChat` on the type against a future convenience impl.
/// State: an isolated caller compiled with a borrowed model.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0277
/// fn canonical(_: &impl talkbank_model::WriteChat) {}
/// fn publish(file: &talkbank_model::model::ChatFile) {
///     canonical(&file.unvalidated_text());
/// }
/// ```
///
/// Guards: the rendering of an unvalidated model does not become a `String` unnamed. `Display`
///   was that route: it gave `to_string()` and `format!`, which no reader of the call can tell
///   from the text of a valid transcript.
/// Kind: contract
/// Not a type: this compiler control pins the absence of `Display` on the type against a future
///   convenience impl.
/// State: an isolated caller compiled with a borrowed model.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0599
/// fn publish(file: &talkbank_model::model::ChatFile) -> String {
///     file.unvalidated_text().to_string()
/// }
/// ```
#[derive(Clone, Copy)]
#[must_use = "diagnostic text does nothing until it is displayed"]
pub struct UnvalidatedChatText<'file>(&'file ChatFile);

impl UnvalidatedChatText<'_> {
    /// Render into an owned `String` that the caller, by this name, knows
    /// was never validated.
    #[must_use]
    pub fn into_unvalidated_string(self) -> String {
        crate::model::ChatString::render(|sink| self.0.write_lines(sink))
    }

    /// Stream the lines into a formatter or another text sink, by a name
    /// that says they were never validated; nothing file-sized is built.
    ///
    /// # Errors
    /// The sink's own write error.
    pub fn write_unvalidated(self, sink: &mut impl std::fmt::Write) -> std::fmt::Result {
        self.0.write_lines(sink)
    }
}

/// Names the type only: a debug print of a whole file is not a third way
/// to obtain the rendering.
impl std::fmt::Debug for UnvalidatedChatText<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("UnvalidatedChatText(..)")
    }
}

impl ChatFile {
    /// The text of this model's lines for a person diagnosing it, typed as
    /// unvalidated: see [`UnvalidatedChatText`]. Any model has one, whatever
    /// its standing; only a valid transcript has a writer.
    pub const fn unvalidated_text(&self) -> UnvalidatedChatText<'_> {
        UnvalidatedChatText(self)
    }

    /// Whether the canonical serialization of this model is exactly `source`,
    /// byte for byte: a question about the model's faithfulness to the text
    /// it was parsed from (the precondition of an in-place edit, decided on
    /// the unedited model). It writes nothing: the serialized bytes never
    /// leave this call, so it needs no validity.
    ///
    /// Streams the comparison instead of building a second copy of the file,
    /// and stops at the first differing byte.
    #[must_use]
    pub fn reproduces(&self, source: &str) -> bool {
        let mut sink = CompareTo { rest: source };
        self.write_lines(&mut sink).is_ok() && sink.rest.is_empty()
    }

    /// Pair each model line with its exact source bytes. A divergent line or
    /// trailing source bytes refuse the whole map. The canonical write that
    /// compares the bytes also discovers the boundaries.
    pub fn canonical_source_lines<'file, 'source>(
        &'file self,
        source: &'source str,
    ) -> Option<impl ExactSizeIterator<Item = (&'file Line, Range<usize>)> + use<'file, 'source>>
    {
        let mut sink = CompareTo { rest: source };
        let mut ranges = Vec::with_capacity(self.lines().len());
        let mut start = 0;
        for line in self.lines() {
            line.write_file_line(&mut sink).ok()?;
            let end = source.len() - sink.rest.len();
            ranges.push(start..end);
            start = end;
        }
        sink.rest
            .is_empty()
            .then(|| self.lines().iter().zip(ranges))
    }
}
