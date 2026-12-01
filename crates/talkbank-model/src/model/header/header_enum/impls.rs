//! Convenience APIs and trait implementations for `Header`.
//!
//! These helpers map a header to its kind (`kind.rs`, the owner of every
//! label) so serializers, diagnostics, and external consumers read a single
//! source of truth for canonical names, and delegate validation.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use super::empty::EmptyHeader;
use super::header::Header;
use super::kind::{
    FixedKind, GemKind, HeaderKind, PlainKind, QualifiedKind, StructuredKind, TextKind,
};
use crate::model::WriteChat;

impl Header {
    /// The admitted participant ID on this line, if it contains one.
    #[must_use]
    pub const fn as_id(&self) -> Option<&crate::model::IDHeader> {
        let Self::ID(id) = self else { return None };
        Some(id)
    }

    /// Which header this is: the one map from a model header to its kind,
    /// and so to its label ([`HeaderKind::label`]). A header written with
    /// nothing after its colon has the kind of the header it would have
    /// been; a recognized declaration that could not be admitted has the
    /// kind of the declaration.
    #[must_use]
    pub fn kind(&self) -> HeaderKind {
        use HeaderKind as K;
        let text = |kind| K::Plain(PlainKind::Text(kind));
        let gem = |kind| K::Plain(PlainKind::Gem(kind));
        let structured = |kind| K::Plain(PlainKind::Structured(kind));
        match self {
            Self::Utf8 => K::Fixed(FixedKind::Utf8),
            Self::Begin => K::Fixed(FixedKind::Begin),
            Self::End => K::Fixed(FixedKind::End),
            Self::Languages { .. } | Self::UnparsedLanguages(_) => K::Fixed(FixedKind::Languages),
            Self::Participants { .. } | Self::UnparsedParticipants(_) => {
                K::Fixed(FixedKind::Participants)
            }
            Self::ID(_) | Self::UnparsedID(_) => K::Fixed(FixedKind::Id),
            Self::NewEpisode => K::Fixed(FixedKind::NewEpisode),
            Self::Blank => K::Fixed(FixedKind::Blank),
            Self::Unknown { .. } => K::Unknown,
            Self::EmptyContent(empty) => empty.kind(),
            Self::Date { .. } => text(TextKind::Date),
            Self::Pid { .. } => text(TextKind::Pid),
            Self::Situation { .. } => text(TextKind::Situation),
            Self::TapeLocation { .. } => text(TextKind::TapeLocation),
            Self::TimeDuration { .. } => text(TextKind::TimeDuration),
            Self::TimeStart { .. } => text(TextKind::TimeStart),
            Self::Location { .. } => text(TextKind::Location),
            Self::RoomLayout { .. } => text(TextKind::RoomLayout),
            Self::Transcriber { .. } => text(TextKind::Transcriber),
            Self::Warning { .. } => text(TextKind::Warning),
            Self::Activities { .. } => text(TextKind::Activities),
            Self::Bck { .. } => text(TextKind::Bck),
            Self::Videos { .. } => text(TextKind::Videos),
            Self::T { .. } => text(TextKind::T),
            Self::Font { .. } => text(TextKind::Font),
            Self::Window { .. } => text(TextKind::Window),
            Self::ColorWords { .. } => text(TextKind::ColorWords),
            Self::Number { .. } => text(TextKind::Number),
            Self::RecordingQuality { .. } => text(TextKind::RecordingQuality),
            Self::Transcription { .. } => text(TextKind::Transcription),
            Self::BeginGem { .. } => gem(GemKind::Begin),
            Self::EndGem { .. } => gem(GemKind::End),
            Self::LazyGem { .. } => gem(GemKind::Lazy),
            Self::Comment { .. } => structured(StructuredKind::Comment),
            Self::Options { .. } => structured(StructuredKind::Options),
            Self::Media(_) => structured(StructuredKind::Media),
            Self::Types(_) => structured(StructuredKind::Types),
            Self::Page { .. } => structured(StructuredKind::Page),
            Self::Birth { .. } => K::Qualified(QualifiedKind::Birth),
            Self::Birthplace { .. } => K::Qualified(QualifiedKind::Birthplace),
            Self::L1Of { .. } => K::Qualified(QualifiedKind::L1Of),
        }
    }
    /// Whether this header holds a recovery a document must not hold to be
    /// error-free: a declaration its parser could not admit and kept as
    /// source, or a parsed header kept in a recovery state (an `@ID`
    /// language list with an empty item, a participant glued to its
    /// label). Exhaustive, so a new recovery variant stops compiling
    /// here until it is classified.
    pub(crate) const fn is_parse_recovery(&self) -> bool {
        match self {
            Self::UnparsedLanguages(_) | Self::UnparsedParticipants(_) | Self::UnparsedID(_) => {
                true
            }
            // Recovery states kept inside a parsed header: a language list
            // with an empty item, a participant glued to its label.
            Self::ID(id) => id.language.is_recovery(),
            Self::Birth { spacing, .. }
            | Self::Birthplace { spacing, .. }
            | Self::L1Of { spacing, .. }
            | Self::EmptyContent(EmptyHeader::Qualified { spacing, .. }) => !spacing.is_separated(),
            Self::Utf8
            | Self::Begin
            | Self::End
            | Self::Languages { .. }
            | Self::Participants { .. }
            | Self::NewEpisode
            | Self::Blank
            | Self::Unknown { .. }
            | Self::EmptyContent(EmptyHeader::Plain { .. })
            | Self::Date { .. }
            | Self::Pid { .. }
            | Self::Situation { .. }
            | Self::TapeLocation { .. }
            | Self::TimeDuration { .. }
            | Self::TimeStart { .. }
            | Self::Location { .. }
            | Self::RoomLayout { .. }
            | Self::Transcriber { .. }
            | Self::Warning { .. }
            | Self::Activities { .. }
            | Self::Bck { .. }
            | Self::Videos { .. }
            | Self::T { .. }
            | Self::Font { .. }
            | Self::Window { .. }
            | Self::ColorWords { .. }
            | Self::Number { .. }
            | Self::RecordingQuality { .. }
            | Self::Transcription { .. }
            | Self::BeginGem { .. }
            | Self::EndGem { .. }
            | Self::LazyGem { .. }
            | Self::Comment { .. }
            | Self::Options { .. }
            | Self::Media(_)
            | Self::Types(_)
            | Self::Page { .. } => false,
        }
    }

    /// Returns canonical header label text without the leading `@`: the
    /// label of [`Self::kind`], so serializers, diagnostics and UI metadata
    /// views read the one label table.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.kind().label()
    }

    /// Serializes this header to an owned CHAT line string.
    ///
    /// Prefer [`WriteChat`] directly in hot paths to avoid temporary allocation.
    /// This helper exists so callers that only need display text can skip
    /// passing a writer buffer altogether.
    #[must_use]
    pub fn to_chat(&self) -> String {
        crate::model::ChatString::render(|w| self.write_chat(w))
    }
}

impl std::fmt::Display for Header {
    /// Formats this header in canonical CHAT line form.
    ///
    /// This delegates to [`WriteChat`] so display output stays identical to file serialization.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

impl crate::validation::Validate for Header {
    /// Validates this header using shared header validation logic.
    ///
    /// `Header` values do not carry their own span, so callers that need
    /// source-accurate diagnostics should validate at line/chat-file level.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        use crate::validation::header::{HeaderCheckSite, check_header};
        check_header(
            self,
            HeaderCheckSite::Detached {
                field: context.field_location,
            },
            errors,
        );
    }
}
