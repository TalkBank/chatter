//! Serialization for `UtteranceContent` variants.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Bullets>
//!
//! Each variant maintains its own `write_chat` so nested structures can reuse
//! canonical serialization without duplicating bracket, pause, or overlap logic.
//! The module covers everything from words to long-feature markers so alignment
//! serializers can rely on this file for consistent textual output.

use crate::model::WriteChat;

use super::types::UtteranceContent;

impl UtteranceContent {
    /// Serializes one `UtteranceContent` item to CHAT surface text.
    ///
    /// Each enum variant delegates to its own serializer so marker ordering and
    /// escape conventions stay centralized with the owning type. This function
    /// is intentionally side-effect free and never performs normalization, so
    /// parsed surface distinctions are preserved through roundtrip writes.
    pub fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Word(word) => word.write_chat(w),
            Self::AnnotatedWord(ann) => ann.write_chat(w),
            Self::ReplacedWord(rw) => rw.write_chat(w),
            Self::Event(event) => event.write_chat(w),
            Self::AnnotatedEvent(ann) => ann.write_chat(w),
            Self::Pause(pause) => pause.write_chat(w),
            Self::Group(group) => group.write_chat(w),
            Self::AnnotatedGroup(ann) => ann.write_chat(w),
            Self::AnnotatedQuotation(ann) => ann.write_chat(w),
            Self::PhoGroup(pho) => pho.write_chat(w),
            Self::SinGroup(sin) => sin.write_chat(w),
            Self::Quotation(quot) => quot.write_chat(w),
            Self::Action(action) => action.write_chat(w),
            Self::AnnotatedAction(ann) => ann.write_chat(w),
            Self::Freecode(freecode) => freecode.write_chat(w),
            Self::OrphanAnnotation(raw) => raw.write_chat(w),
            Self::Unreadable(stretch) => stretch.write_chat(w),
            Self::Separator(sep) => sep.write_chat(w),
            Self::OverlapPoint(marker) => marker.write_chat(w),
            Self::InternalBullet(bullet) => bullet.write_chat(w),
            Self::LongFeatureBegin(marker) => marker.write_chat(w),
            Self::LongFeatureEnd(marker) => marker.write_chat(w),
            Self::UnderlineBegin(_) => {
                w.write_char('\u{0002}')?;
                w.write_char('\u{0001}')
            }
            Self::UnderlineEnd(_) => {
                w.write_char('\u{0002}')?;
                w.write_char('\u{0002}')
            }
            Self::NonvocalBegin(marker) => marker.write_chat(w),
            Self::NonvocalEnd(marker) => marker.write_chat(w),
            Self::NonvocalSimple(marker) => marker.write_chat(w),
            Self::Retrace(retrace) => retrace.write_chat(w),
            // See the note in `BracketedItem`'s writer: the wrapper's own
            // writer already places the annotations after the marker.
            Self::AnnotatedRetrace(annotated) => annotated.write_chat(w),
            Self::OtherSpokenEvent(event) => event.write_chat(w),
        }
    }
}

impl std::fmt::Display for UtteranceContent {
    /// Formats this content item with CHAT serialization.
    ///
    /// Prefer this for diagnostics; hot serialization paths should call
    /// [`Self::write_chat`] with an existing buffer.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}
