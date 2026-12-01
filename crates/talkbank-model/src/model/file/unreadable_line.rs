//! A whole line that neither parser can admit, kept in file order.
//!
//! When a parser cannot admit a line at all (re2c's refused main tier with
//! the dependent tiers written under it, Tree-sitter's file-level ERROR
//! line, E321's refused last line), the line is kept in the model as a
//! [`Line::Unreadable`](super::Line::Unreadable) holding its bytes, instead
//! of being left out. Leaving it out made an invalid file look valid once
//! the model crossed JSON: the model is the only thing that does, so a line
//! it does not hold is a line nobody downstream can see, and the writer
//! silently deleted it.
//!
//! The line is recovery, like an unparsed header or an unreadable stretch:
//! JSON admission and parse admission refuse a file holding one
//! ([`crate::RecoveredContent`]). Its diagnostic (E316 or E321) is the
//! parser's, reported when the line was refused; the item records only the
//! bytes and where they stand.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// The bytes of one or more source lines no parser could admit, as written,
/// without the final line ending, or a refused blank line (E747).
///
/// On the wire it is the line object's `text` (never empty), or
/// `"blank": true` for a blank line.
#[derive(Clone, Debug, PartialEq, JsonSchema, SemanticEq, SpanShift)]
#[schemars(with = "UnreadableLineSchema")]
pub struct UnreadableLine {
    /// What the line held.
    #[span_shift(skip)]
    bytes: UnreadableBytes,
    /// Source location metadata for diagnostics (not serialized): the
    /// span of the kept bytes (of the line ending, for a blank line) from
    /// [`Self::of_lines`], unlocated from the wire.
    #[semantic_eq(skip)]
    location: crate::Location,
}

/// What a refused line held: bytes as written, or nothing but its line
/// ending. A closed node rather than an empty string, so "no bytes" is a
/// state the type names and an empty text is no state at all.
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq)]
pub enum UnreadableBytes {
    /// The bytes, exactly as written (never empty), without the final line
    /// ending; internal line endings are kept.
    Written(smol_str::SmolStr),
    /// A blank line: the input held a line ending there and nothing else.
    Blank,
}

/// The wire shape: the `text` beside the line's `line_type` tag, or the
/// `blank` marker.
#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum UnreadableLineWire<'a> {
    Written {
        #[serde(borrow)]
        text: std::borrow::Cow<'a, str>,
    },
    Blank {
        blank: BlankMarker,
    },
}

/// `true`, the only value of the `blank` marker; `false` is no state of the
/// model and is refused.
#[derive(Clone, Copy)]
struct BlankMarker;

impl Serialize for BlankMarker {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(true)
    }
}

impl<'de> Deserialize<'de> for BlankMarker {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match bool::deserialize(deserializer)? {
            true => Ok(Self),
            false => Err(serde::de::Error::custom(
                "`blank` on an unreadable line is written only as `true`",
            )),
        }
    }
}

impl Serialize for UnreadableLine {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match &self.bytes {
            UnreadableBytes::Written(text) => UnreadableLineWire::Written {
                text: std::borrow::Cow::Borrowed(text),
            },
            UnreadableBytes::Blank => UnreadableLineWire::Blank { blank: BlankMarker },
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for UnreadableLine {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = match UnreadableLineWire::deserialize(deserializer)? {
            UnreadableLineWire::Written { text } if text.is_empty() => {
                return Err(serde::de::Error::custom(
                    "unreadable line text is empty; a blank line is written `\"blank\": true`",
                ));
            }
            UnreadableLineWire::Written { text } => UnreadableBytes::Written(text.as_ref().into()),
            UnreadableLineWire::Blank { blank: BlankMarker } => UnreadableBytes::Blank,
        };
        Ok(Self {
            bytes,
            location: crate::Location::Unlocated,
        })
    }
}

impl UnreadableLine {
    /// The lines of `input` over `range`: `range` opens a line (it starts
    /// the input or follows a line ending) and closes one (it ends the
    /// input, or ends at or just after a line ending), so the value covers
    /// whole lines and the writer never splits one. The final line ending
    /// is not kept. A range holding nothing but one line ending is a blank
    /// line, so the blank node is made only where the input has that line
    /// ending. `None` when `range` is empty, is not a range of `input`, or
    /// does not open or close a line.
    ///
    /// The one constructor both parsers use, so the same refused lines are
    /// the same item on both.
    #[must_use]
    pub fn of_lines(input: &str, range: std::ops::Range<usize>) -> Option<Self> {
        if range.is_empty() {
            return None;
        }
        let start = LineStart::of(input, range.start)?;
        let rest = input.get(range.end..)?;
        // The range ends the input, stops just before its line's ending, or
        // stops just after one: an LF or a CR (a CR before an LF is the
        // second case).
        let closes_line = rest.is_empty()
            || rest.starts_with(['\r', '\n'])
            || input[..range.end].ends_with(['\r', '\n']);
        if !closes_line {
            return None;
        }
        let text = input.get(range.clone())?;
        let kept = text
            .strip_suffix("\r\n")
            .or_else(|| text.strip_suffix(['\r', '\n']))
            .unwrap_or(text);
        let bytes = match kept.is_empty() {
            // Only a line ending: the line opened at `start` is blank.
            true => UnreadableBytes::Blank,
            false => UnreadableBytes::Written(kept.into()),
        };
        let span = match bytes {
            UnreadableBytes::Blank => crate::Span::new(start.offset(), range.end),
            UnreadableBytes::Written(_) => {
                crate::Span::new(start.offset(), start.offset() + kept.len())
            }
        };
        Some(Self {
            bytes,
            location: span.into(),
        })
    }

    /// What the line held.
    #[must_use]
    pub const fn bytes(&self) -> &UnreadableBytes {
        &self.bytes
    }

    /// Where the bytes stand in the parsed input; unlocated after import.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        self.location
    }
}

/// A byte offset at which a line opens: the start of the input, or just
/// after a line ending (LF; CRLF; a lone CR). Never between the CR and LF of
/// a CRLF. The one owner of "where does a line start" for line-level
/// recovery, so the parsers cannot disagree about CRLF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineStart(usize);

impl LineStart {
    /// `offset` as a line start of `input`, or `None` when no line opens
    /// there (or `offset` is not a boundary of `input`).
    #[must_use]
    pub fn of(input: &str, offset: usize) -> Option<Self> {
        let opens = match input.get(..offset)? {
            "" => true,
            before => {
                before.ends_with('\n')
                    || (before.ends_with('\r') && !input[offset..].starts_with('\n'))
            }
        };
        opens.then_some(Self(offset))
    }

    /// The offset.
    #[must_use]
    pub const fn offset(self) -> usize {
        self.0
    }
}

impl crate::WriteChat for UnreadableLine {
    /// The bytes as written, then one line ending, as every other line.
    ///
    /// The final ending is LF, as the writer ends every line: the model keeps
    /// no line ending for any line, so keeping this one's as written would
    /// not make a CRLF file write back as CRLF. Internal endings of a
    /// multi-line item are bytes as written. Owed: a file-level line-ending
    /// record, which would serve every line at once.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match &self.bytes {
            UnreadableBytes::Written(text) => w.write_str(text)?,
            UnreadableBytes::Blank => {}
        }
        w.write_char('\n')
    }
}

/// The schema of the wire shape.
#[derive(JsonSchema)]
#[allow(dead_code, reason = "describes the wire shape for the schema only")]
struct UnreadableLineSchema {
    /// The line's source, exactly as written, without its final line
    /// ending. A blank line is written `"blank": true` instead.
    #[schemars(length(min = 1))]
    text: String,
}

#[cfg(test)]
mod tests {
    use super::{UnreadableBytes, UnreadableLine};

    /// The written text of a kept line, `None` for a blank one.
    fn written(line: UnreadableLine) -> Option<String> {
        match line.bytes {
            UnreadableBytes::Written(text) => Some(text.to_string()),
            UnreadableBytes::Blank => None,
        }
    }

    /// Guards: an unreadable line keeps the refused bytes from the opening of their first line
    ///   to the last refused byte, internal line endings included and the final ending
    ///   dropped, so both parsers, which see the line through different spans (re2c's region
    ///   ends after the newline, Tree-sitter's ERROR may not), keep the same text; a range
    ///   that does not open a line (the LF of a CRLF included) is no line, an empty range is
    ///   no line, and a range holding only a line ending is the blank node.
    /// Kind: contract
    /// Not a type: where a line opens and ends is a property of the input bytes the
    ///   constructor is handed; the private fields make it the only route to a located
    ///   value, and deserialization the only route to an unlocated one.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn a_line_runs_from_its_opening_and_drops_its_final_ending() {
        let input = "@Begin\n*CHI hello .\r\n%com:\tx\n@End";
        let start = "@Begin\n".len();
        let main_end = start + "*CHI hello .\r\n".len();
        let dep_end = main_end + "%com:\tx\n".len();
        for (range, text) in [
            (start..main_end, "*CHI hello ."),
            (start..main_end - 2, "*CHI hello ."),
            (start..dep_end, "*CHI hello .\r\n%com:\tx"),
            (dep_end..input.len(), "@End"),
            // Ends at the CR of a CRLF.
            (start..main_end - 1, "*CHI hello ."),
        ] {
            let line = UnreadableLine::of_lines(input, range.clone()).and_then(written);
            assert_eq!(line.as_deref(), Some(text), "{range:?}");
        }
        // A blank line, in an LF and in a CRLF file.
        for (blank, range) in [("a\n\nb", 2..3), ("a\r\n\r\nb", 3..5)] {
            let line = UnreadableLine::of_lines(blank, range.clone()).map(|line| line.bytes);
            assert_eq!(line, Some(UnreadableBytes::Blank), "{blank:?} {range:?}");
        }
        for range in [
            start + 1..main_end,
            main_end - 1..main_end,
            0..input.len() + 1,
            // Ends inside a line: the rest of `*CHI hello .` would be split.
            start..start + "*CHI".len(),
            // An empty range holds no line ending: no blank line is made
            // where the input has none.
            start..start,
        ] {
            assert_eq!(
                UnreadableLine::of_lines(input, range.clone()),
                None,
                "{range:?}"
            );
        }
    }

    /// Guards: a lone CR ends a line as LF does, so a line refused in a CR-only file is kept
    ///   whole, its CR dropped, and a range ending inside such a line is no line.
    /// Kind: contract
    /// Not a type: the line ending is a property of the input bytes.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn a_lone_cr_ends_a_line() {
        let input = "@Begin\r*CHI hello .\r@End";
        let start = "@Begin\r".len();
        let end = start + "*CHI hello .\r".len();
        assert_eq!(
            UnreadableLine::of_lines(input, start..end)
                .and_then(written)
                .as_deref(),
            Some("*CHI hello .")
        );
        assert_eq!(UnreadableLine::of_lines(input, start..start + 3), None);
    }

    /// Guards: the wire keeps a blank line distinct from written bytes: `"blank": true` reads
    ///   as the blank node and `{"text": ""}` and `"blank": false` are refused, so an empty
    ///   string is never read as a blank line (or as anything).
    /// Kind: wire
    /// Not a type: the refusals are of external JSON bytes, which the closed node cannot
    ///   constrain before they are read.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn the_wire_names_a_blank_line_and_refuses_empty_text() -> Result<(), serde_json::Error> {
        let blank: UnreadableLine = serde_json::from_str(r#"{"blank": true}"#)?;
        assert_eq!(blank.bytes, UnreadableBytes::Blank);
        assert_eq!(serde_json::to_string(&blank)?, r#"{"blank":true}"#);
        for refused in [
            r#"{"text": ""}"#,
            r#"{"blank": false}"#,
            r#"{"text": "a", "blank": true}"#,
        ] {
            assert!(
                serde_json::from_str::<UnreadableLine>(refused).is_err(),
                "{refused}"
            );
        }
        Ok(())
    }
}
