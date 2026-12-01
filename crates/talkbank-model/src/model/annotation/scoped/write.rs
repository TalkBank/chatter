//! CHAT serialization for scoped annotations (`[*]`, `[=]`, `[/]`, ...).
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Error_Coding>
//!
//! This module keeps display semantics centralized so annotation labels can be
//! rendered consistently in validation diagnostics, caret reconstruction, and
//! downstream serialization.

use super::{CodeSwitchSpan, ContentAnnotation};

impl ContentAnnotation {
    /// Serializes one scoped annotation in canonical CHAT bracket syntax.
    ///
    /// Known variants emit normalized spellings (`[*]`, `[/]`, `[= ...]`, ...),
    /// while unknown markers are preserved in a lossy-free fallback form so
    /// roundtrip tooling can keep corpus-specific extensions intact. Keeping
    /// formatting logic centralized here guarantees consistent rendering across
    /// main-tier, bracketed, and replacement contexts.
    pub fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Error(error) => match error.code.as_ref() {
                None => w.write_str("[*]"),
                Some(code) => {
                    w.write_str("[* ")?;
                    w.write_str(code)?;
                    w.write_char(']')
                }
            },
            Self::Explanation(explanation) => {
                w.write_str("[= ")?;
                w.write_str(&explanation.text)?;
                w.write_char(']')
            }
            Self::OverlapPrecedes(overlap) => {
                if let Some(idx) = overlap.index.as_ref() {
                    {
                        w.write_str("[<")?;
                        crate::model::WriteChat::write_chat(&idx.get(), w)?;
                        w.write_str("]")
                    }
                } else {
                    w.write_str("[<]")
                }
            }
            Self::OverlapFollows(overlap) => {
                if let Some(idx) = overlap.index.as_ref() {
                    {
                        w.write_str("[>")?;
                        crate::model::WriteChat::write_chat(&idx.get(), w)?;
                        w.write_str("]")
                    }
                } else {
                    w.write_str("[>]")
                }
            }
            Self::Stressing => w.write_str("[!]"),
            Self::ContrastiveStressing => w.write_str("[!!]"),
            Self::Uncertain => w.write_str("[?]"),
            Self::Paralinguistic(paralinguistic) => {
                w.write_str("[=! ")?;
                w.write_str(&paralinguistic.text)?;
                w.write_char(']')
            }
            Self::Alternative(alternative) => {
                w.write_str("[=? ")?;
                w.write_str(&alternative.text)?;
                w.write_char(']')
            }
            Self::PercentComment(comment) => {
                w.write_str("[% ")?;
                w.write_str(&comment.text)?;
                w.write_char(']')
            }
            Self::Exclude => w.write_str("[e]"),
            Self::CodeSwitch(span) => match span {
                CodeSwitchSpan::Shortcut => w.write_str("[@s]"),
                CodeSwitchSpan::Explicit(code) => {
                    w.write_str("[@s:")?;
                    w.write_str(code.as_str())?;
                    w.write_char(']')
                }
            },
            Self::Unknown(unknown) => {
                w.write_char('[')?;
                w.write_str(&unknown.marker)?;
                if !unknown.text.is_empty() {
                    w.write_char(' ')?;
                    w.write_str(&unknown.text)?;
                }
                w.write_char(']')
            }
        }
    }
}

impl std::fmt::Display for ContentAnnotation {
    /// Formats one scoped annotation using CHAT serialization.
    ///
    /// This wraps [`Self::write_chat`] so consumers writing to `Display` receive
    /// identical output without dealing with format buffers directly.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}
