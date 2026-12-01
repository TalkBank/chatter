//! CHAT serialization helpers for `Utterance`.
//!
//! Serialization preserves parsed tier order exactly; this is required for
//! stable roundtrips because CHAT does not enforce a canonical dependent-tier
//! ordering across corpora.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::Utterance;
use crate::WriteChat;

/// Walking an utterance's content.
///
/// **Do not hand-roll the walk or the word filter.** Use
/// [`walk_words`](crate::alignment::walk_words) with the
/// [`TierDomain`](crate::alignment::TierDomain) you
/// care about, and [`TierWord::admit`](crate::alignment::helpers::TierWord::admit) to
/// decide which words that domain aligns against. The Alignment section of
/// [`Word`](crate::model::Word)'s rustdoc explains why hand-rolling the
/// traversal goes wrong, with the three bugs it produced downstream.
///
/// This guidance lives on an impl block rather than on the `Utterance` struct
/// because that struct's doc comment is published verbatim as the `Utterance`
/// description in `schema/chat-file.schema.json`, where Rust API guidance is
/// noise to a schema reader. Rustdoc shows this on the type's page; schemars
/// does not see it.
impl Utterance {
    /// Serialize to an owned CHAT string.
    #[must_use]
    pub fn to_chat(&self) -> String {
        crate::model::ChatString::render(|w| self.write_chat(w))
    }
}

impl WriteChat for Utterance {
    /// Write this utterance as CHAT text.
    ///
    /// Writes preceding headers, then main tier, then dependent tiers in
    /// preserved source order.
    ///
    /// **IMPORTANT**: The CHAT format does NOT mandate any particular tier ordering.
    /// We preserve input order to avoid introducing diffs during roundtrip.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        // Write any preceding headers (e.g., @Comment, @Bg, @Eg)
        for header in &self.preceding_headers {
            header.write_chat(w)?;
            w.write_char('\n')?;
        }

        // Write main tier
        self.main.write_chat(w)?;
        w.write_char('\n')?;

        // Write dependent tiers in parsed order. An unreadable tier has no
        // text in the model, so it writes no line at all (not even its line
        // ending, which would invent a blank line). A recovered model
        // therefore does not reproduce its source; the loss checks detect
        // that, and no writer accepts such a model.
        for entry in &self.dependent_tiers {
            if matches!(entry.tier, crate::model::DependentTier::UnreadableText(_)) {
                continue;
            }
            entry.write_chat(w)?;
            w.write_char('\n')?;
        }

        Ok(())
    }
}

impl std::fmt::Display for Utterance {
    /// Formats one utterance as CHAT text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}
