//! Main-tier content that neither parser can read, kept as written.
//!
//! When a parser cannot read a stretch of a main tier (Tree-sitter's ERROR
//! node, re2c's recovered stretch), the stretch is kept in the model as an
//! [`UnreadableContent`] item holding its source text, and is reported once,
//! as E316, through the item's own [`UnreadableContent::diagnostic`]: the
//! item is the proof that the stretch's span and text belong together, so
//! no caller can pair a span with another stretch's text.
//!
//! Keeping it explicit, rather than leaving the stretch out, means:
//!
//! - the CHAT writer writes its bytes back unchanged, so nothing the author
//!   wrote is lost when a damaged utterance is written out;
//! - JSON shows that the utterance holds unreadable content, instead of a
//!   clean utterance with fewer words;
//! - every consumer (checks, alignment, `%wor`, the pseudonymizer and
//!   redaction) must decide what such an item means, because the content
//!   enums match it with no catch-all.
//!
//! An utterance holding one is damaged by construction: validation reads
//! that from the item's presence ([`crate::model::TierContent`] items), never
//! from a flag beside it.

use super::WriteChat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// A stretch of a main tier that could not be read, as written.
///
/// On the wire it is an object holding its source `text`; an empty text is refused on
/// import, as the constructor refuses it.
#[derive(Clone, Debug, PartialEq, JsonSchema, SemanticEq, SpanShift)]
#[schemars(with = "UnreadableSchema")]
pub struct UnreadableContent {
    /// The source bytes of the stretch, exactly as written (never empty).
    text: smol_str::SmolStr,
    /// Source location metadata for diagnostics (not serialized).
    #[semantic_eq(skip)]
    pub location: crate::Location,
}

/// The wire shape: an object with the stretch's `text`, so the item can sit
/// in the internally tagged content enums.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnreadableWire<'a> {
    #[serde(borrow)]
    text: std::borrow::Cow<'a, str>,
}

impl Serialize for UnreadableContent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        UnreadableWire {
            text: std::borrow::Cow::Borrowed(self.text()),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for UnreadableContent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = UnreadableWire::deserialize(deserializer)?;
        Self::new(crate::Location::Unlocated, &wire.text)
            .ok_or_else(|| serde::de::Error::custom("unreadable content text is empty"))
    }
}

impl UnreadableContent {
    /// The stretch at `location` whose source is `text`. `None` for an empty
    /// stretch: a parser that refused nothing has nothing to keep.
    #[must_use]
    pub fn new(location: impl Into<crate::Location>, text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| Self {
            text: text.into(),
            location: location.into(),
        })
    }

    /// The stretch's source, exactly as written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The stretch as an [`UnreadableStretch`], the proof its E316 is built
    /// from.
    #[must_use]
    pub fn stretch(&self) -> UnreadableStretch<'_> {
        UnreadableStretch {
            location: self.location,
            text: self.text(),
        }
    }

    /// The stretch's E316, which both parsers report for the stretch they
    /// keep as this item, and re2c for a whole line it cannot read.
    #[must_use]
    pub fn diagnostic(&self) -> crate::ParseError {
        self.stretch().diagnostic()
    }
}

/// A stretch of source no grammar production could read, anywhere in a
/// file: the one owner of E316's unreadable-stretch diagnostic.
///
/// The value is the proof that its location and its text are one stretch
/// (and that the text is not empty), so no caller can pair a span with
/// another stretch's text. A main-tier stretch is kept in the model as an
/// [`UnreadableContent`], which builds its diagnostic through this type; a
/// stretch elsewhere (a header, a dependent tier, the generic recovery
/// backstop) has no model item and reports through this type directly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnreadableStretch<'a> {
    location: crate::Location,
    text: &'a str,
}

impl<'a> UnreadableStretch<'a> {
    /// The stretch at `location` whose source is `text`. `None` for an empty
    /// stretch: nothing was refused there.
    #[must_use]
    pub fn new(location: impl Into<crate::Location>, text: &'a str) -> Option<Self> {
        (!text.is_empty()).then(|| Self {
            location: location.into(),
            text,
        })
    }

    /// The one E316 for the stretch. Its message quotes the stretch's first
    /// line, trimmed, since a recovery stretch outside a main tier can run
    /// over several lines; a stretch of only spaces and tabs (trailing
    /// whitespace the grammar has no place for) says so instead of quoting
    /// nothing.
    #[must_use]
    pub fn diagnostic(&self) -> crate::ParseError {
        let first_line = self
            .text
            .split_once('\n')
            .map_or(self.text, |(first, _)| first)
            .trim();
        let (message, suggestion) = match self.text.trim_matches([' ', '\t']).is_empty() {
            true => (
                "Unexpected whitespace: CHAT allows no spaces or tabs here".to_owned(),
                "Remove the trailing spaces or tabs",
            ),
            false => (
                format!("Unparsable content: '{first_line}'"),
                "Check CHAT format manual for valid syntax at this position",
            ),
        };
        crate::ParseError::new(
            crate::ErrorCode::UnparsableContent,
            crate::DiagnosticLocation::from(self.location),
            crate::ErrorContext::new(self.text, crate::Span::new(0, self.text.len()), self.text),
            message,
        )
        .with_suggestion(suggestion)
    }
}

impl WriteChat for UnreadableContent {
    /// The bytes as written, unchanged.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(&self.text)
    }
}

/// The input's last line, a main tier that could not be wholly read, with
/// no `@End` observed before it: the one place E321 is reported.
///
/// Both parsers decide E321 from that one observed fact. Anywhere else an
/// unreadable stretch is kept as an [`UnreadableContent`] item (E316) and the
/// utterance is kept; on the last line of an input that never reached `@End`
/// the line is taken as cut off, so it is refused whole, with this one
/// diagnostic, and its missing `@End` is reported separately (E502).
///
/// "Last line" is a CHAT line, not a physical one: a main tier continued
/// over several physical lines (each continuation opening with a tab) is one
/// line, so wrapping a cut-off last tier does not change its verdict.
///
/// The value is the proof that its span is the input's last line: it runs
/// from the line's `*` to just before its final line ending, and nothing
/// follows it. [`Self::of_input`] is its only constructor and the one owner
/// of that decision, so the two parsers' lastness and spans agree by
/// construction rather than by each deciding its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnreadableLastLine {
    span: crate::Span,
}

impl UnreadableLastLine {
    /// The main tier that starts at byte `start` of `input`, when it is the
    /// input's last line: `start` opens a physical line with `*`, and
    /// nothing follows the tier but its own continuation lines (a line break
    /// then a tab) and one final line ending. `None` otherwise.
    ///
    /// The caller establishes the other half of E321's fact, that no `@End`
    /// was observed before the line.
    #[must_use]
    pub fn of_input(input: &str, start: usize) -> Option<Self> {
        let opens_line = match input.get(..start)? {
            "" => true,
            before => before.ends_with(['\r', '\n']),
        };
        let rest = input.get(start..)?;
        if !opens_line || !rest.starts_with('*') {
            return None;
        }
        let line = rest
            .strip_suffix("\r\n")
            .or_else(|| rest.strip_suffix(['\r', '\n']))
            .unwrap_or(rest);
        // Every line break inside the line must open a continuation.
        let mut tail = line;
        while let Some(at) = tail.find(['\r', '\n']) {
            let after = tail.get(at..)?;
            let after = after
                .strip_prefix("\r\n")
                .or_else(|| after.strip_prefix(['\r', '\n']))?;
            if !after.starts_with('\t') {
                return None;
            }
            tail = after;
        }
        Some(Self {
            span: crate::Span::new(start, start + line.len()),
        })
    }

    /// The line's span, without its line ending.
    #[must_use]
    pub const fn span(&self) -> crate::Span {
        self.span
    }

    /// The one E321 diagnostic, which both parsers report for the line.
    #[must_use]
    pub fn diagnostic(&self) -> crate::ParseError {
        crate::ParseError::at_location(
            crate::ErrorCode::UnparsableUtterance,
            crate::DiagnosticLocation::new(self.span),
            "utterance could not be parsed",
        )
    }
}

/// The schema of the wire shape.
#[derive(JsonSchema)]
#[allow(dead_code, reason = "describes the wire shape for the schema only")]
struct UnreadableSchema {
    /// The stretch's source, exactly as written (never empty).
    #[schemars(length(min = 1))]
    text: String,
}

#[cfg(test)]
mod tests {
    use super::UnreadableLastLine;

    /// Guards: E321's line is the input's last CHAT line, continuation lines included, and its
    ///   span stops before its final line ending, so the two parsers, which once trimmed
    ///   differently (re2c kept the newline, Tree-sitter did not) and once disagreed with the
    ///   rule on a continued last tier, report the same bytes; a tier followed by any other
    ///   line, or not opening a line with `*`, is refused.
    /// Kind: contract
    /// Not a type: lastness and the line ending are properties of the input bytes the
    ///   constructor is handed; the private span field already makes this constructor the only
    ///   route to the value.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn last_line_is_the_last_chat_line_and_stops_before_its_ending() {
        let head = "@Begin\n";
        for (tier, len) in [
            ("*CHI:\ta .\n", 9),
            ("*CHI:\ta .\r\n", 9),
            ("*CHI:\ta .", 9),
            ("*CHI:\tfoo@\n\tbar .\n", 17),
            ("*CHI:\tfoo@\r\n\tbar .\r\n", 18),
            // A continuation holding only its tab is still the tier's line.
            ("*CHI:\tfoo@\n\t\n", 12),
            // A lone carriage return is a line ending, as in the grammar
            // (`newline = /\r\n|[\r\n]/`), and opens a continuation.
            ("*CHI:\ta .\r", 9),
            ("*CHI:\tfoo@\r\tbar .\r", 17),
        ] {
            let input = format!("{head}{tier}");
            let line = UnreadableLastLine::of_input(&input, head.len()).map(|line| line.span());
            let start = head.len();
            assert_eq!(line, Some(crate::Span::new(start, start + len)), "{tier:?}");
        }
        for (input, start) in [
            ("*CHI:\ta .\n@End\n", 0),
            ("*CHI:\ta .\n\n", 0),
            ("*CHI:\tfoo@\nbar .\n", 0),
            ("x*CHI:\ta .\n", 1),
            ("@Begin\n", 0),
        ] {
            assert_eq!(
                UnreadableLastLine::of_input(input, start),
                None,
                "{input:?}"
            );
        }
    }
}
