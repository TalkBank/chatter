//! Read-oriented accessors over `ChatFile` structure and participants.
//!
//! These helpers give downstream readers deterministic iteration order without
//! exposing the internal `Line` enum. `get_participant` and `all_participants`
//! borrow the current model headers through the canonical participant join.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>

use crate::Header;
use crate::model::header::IDHeader;
use crate::model::participant::join::build_participants_from_lines;
use crate::model::{DeclaredSpeaker, ParticipantView, Utterance};

use super::ChatFile;

impl ChatFile {
    /// Iterates header lines in original file order.
    ///
    /// Order preservation matters because CHAT allows headers to appear between
    /// utterances (for example `@Comment` lines mid-file).
    pub fn headers(&self) -> impl Iterator<Item = &Header> {
        self.lines().iter().filter_map(|line| line.as_header())
    }

    /// Borrow flags from the last `@Options` header in the current lines.
    ///
    /// No header means no flags. Duplicate-header validation is independent;
    /// this preserves the existing last-header selection for recovery models.
    /// Editing lines immediately changes the result; no second mutable copy
    /// or deserialized metadata field can override it.
    pub fn option_flags(&self) -> impl Iterator<Item = &crate::model::ChatOptionFlag> {
        self.lines()
            .iter()
            .rev()
            .find_map(|line| match line.as_header() {
                Some(Header::Options { options }) => Some(options),
                _ => None,
            })
            .into_iter()
            .flat_map(|options| options.iter())
    }

    /// Borrow the first `@Media` header in the current lines, if present.
    ///
    /// This is source structure, not proof of valid linkage or unique media.
    /// Timing admission and duplicate-header validation remain separate.
    #[must_use]
    pub fn media_header(&self) -> Option<&crate::model::MediaHeader> {
        self.media_headers().next()
    }

    /// Iterates every `@Media` header in the current lines, in file order.
    ///
    /// Source structure, like [`media_header`](Self::media_header): a file
    /// may hold several declarations, and judging them (one usable
    /// declaration, its linkage) is the caller's.
    pub fn media_headers(&self) -> impl Iterator<Item = &crate::model::MediaHeader> {
        self.headers().filter_map(|header| match header {
            Header::Media(media) => Some(media),
            Header::Utf8
            | Header::Begin
            | Header::End
            | Header::Languages { .. }
            | Header::UnparsedLanguages(_)
            | Header::UnparsedParticipants(_)
            | Header::UnparsedID(_)
            | Header::Participants { .. }
            | Header::ID(_)
            | Header::EmptyContent(_)
            | Header::Date { .. }
            | Header::Comment { .. }
            | Header::Pid { .. }
            | Header::Situation { .. }
            | Header::Types(_)
            | Header::BeginGem { .. }
            | Header::EndGem { .. }
            | Header::LazyGem { .. }
            | Header::Font { .. }
            | Header::Window { .. }
            | Header::ColorWords { .. }
            | Header::Number { .. }
            | Header::RecordingQuality { .. }
            | Header::Transcription { .. }
            | Header::NewEpisode
            | Header::TapeLocation { .. }
            | Header::TimeDuration { .. }
            | Header::TimeStart { .. }
            | Header::Location { .. }
            | Header::RoomLayout { .. }
            | Header::Birth { .. }
            | Header::Birthplace { .. }
            | Header::L1Of { .. }
            | Header::Blank
            | Header::Transcriber { .. }
            | Header::Warning { .. }
            | Header::Unknown { .. }
            | Header::Activities { .. }
            | Header::Bck { .. }
            | Header::Options { .. }
            | Header::Page { .. }
            | Header::Videos { .. }
            | Header::T { .. } => None,
        })
    }

    /// Iterates every `@Media` header in the current lines, in file order,
    /// for an edit in place. Each line keeps its location and recovery record.
    pub fn media_headers_mut(&mut self) -> impl Iterator<Item = &mut crate::model::MediaHeader> {
        self.lines_mut()
            .as_mut_slice()
            .iter_mut()
            .filter_map(|line| match line {
                // Only `@Media` declares media; every other header is the
                // reader's `None` above, listed there by name.
                crate::model::Line::Header(header) => {
                    if let Header::Media(media) = header.header_mut() {
                        Some(media)
                    } else {
                        None
                    }
                }
                crate::model::Line::Utterance(_)
                | crate::model::Line::Unreadable(_)
                | crate::model::Line::Record(_) => None,
            })
    }

    /// Iterates the file's `@ID` headers in original file order.
    ///
    /// Convenience over [`headers`](Self::headers) for the common case of
    /// "give me the typed `@ID` rows", every CHAT reader that filters
    /// header lines by variant would otherwise hand-roll the same
    /// `matches!(_, Header::ID(_))` extraction.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use talkbank_model::model::ChatFile;
    /// # let chat_file = ChatFile::new(vec![]);
    /// for id in chat_file.id_headers() {
    ///     // A required field may be blank on the line; `written` says so.
    ///     match (id.speaker.written(), id.role.written()) {
    ///         (Some(speaker), Some(role)) => println!("speaker {speaker} role {role}"),
    ///         (speaker, role) => println!("blank field: speaker {speaker:?} role {role:?}"),
    ///     }
    /// }
    /// ```
    pub fn id_headers(&self) -> impl Iterator<Item = &IDHeader> {
        self.headers().filter_map(Header::as_id)
    }

    /// Iterates header lines with their source locations in file order.
    ///
    /// Useful for diagnostics or transforms that need both typed header values
    /// and where they sit in the source transcript (programmatic headers are
    /// unlocated).
    pub fn headers_with_locations(&self) -> impl Iterator<Item = (&Header, crate::Location)> {
        self.lines()
            .iter()
            .filter_map(crate::model::Line::as_located_header)
    }

    /// Iterates utterance lines in original file order.
    ///
    /// Returned items exclude header lines but keep relative utterance ordering unchanged.
    pub fn utterances(&self) -> impl DoubleEndedIterator<Item = &Utterance> {
        self.lines().iter().filter_map(|line| line.as_utterance())
    }

    /// [`Self::utterances`], mutably: the same utterances in the same order,
    /// so a position among them means the same in both.
    pub fn utterances_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Utterance> {
        self.lines_mut()
            .as_mut_slice()
            .iter_mut()
            .filter_map(crate::model::Line::as_utterance_mut)
    }

    /// Finds the utterance whose main tier or a dependent tier contains `offset`.
    ///
    /// Containment is half-open (`start <= offset < end`), matching
    /// [`crate::Span`]. An offset at a tier's end is excluded from that tier;
    /// another tier contains it only if its own span includes the offset.
    /// Unlocated tiers cannot match. If model spans overlap, the first matching
    /// utterance in file order is returned. Callers that need an inclusive-end
    /// cursor policy must apply it separately and document that choice.
    #[must_use]
    pub fn utterance_containing(&self, offset: usize) -> Option<&Utterance> {
        self.utterances().find(|utterance| {
            span_contains_half_open(utterance.main.location, offset)
                || utterance
                    .dependent_tiers
                    .iter()
                    .any(|entry| span_contains_half_open(entry.tier.location(), offset))
        })
    }

    /// Returns the number of header lines in `self.lines`.
    ///
    /// This is computed on demand from line variants instead of cached metadata.
    #[must_use]
    pub fn header_count(&self) -> usize {
        self.lines().iter().filter(|line| line.is_header()).count()
    }

    /// Returns the number of utterance lines in `self.lines`.
    ///
    /// This is computed on demand from line variants instead of cached metadata.
    #[must_use]
    pub fn utterance_count(&self) -> usize {
        self.lines()
            .iter()
            .filter(|line| line.is_utterance())
            .count()
    }

    /// Returns the distinct speaker codes appearing on utterance main
    /// tiers, in document order of first appearance.
    ///
    /// Useful for transforms that need the actual speaker set of the
    /// utterance body, distinct from `id_headers()` (declared @ID
    /// speakers, which may include speakers with no utterances or
    /// omit speakers present only via ad-hoc *XXX: lines).
    #[must_use]
    pub fn unique_utterance_speakers(&self) -> Vec<crate::SpeakerCode> {
        let mut out: Vec<crate::SpeakerCode> = Vec::new();
        let mut seen: std::collections::HashSet<crate::SpeakerCode> =
            std::collections::HashSet::new();
        for utt in self.utterances() {
            if seen.insert(utt.main.speaker.clone()) {
                out.push(utt.main.speaker.clone());
            }
        }
        out
    }

    /// Returns participant metadata for a speaker code, if present.
    ///
    /// Lookups are exact and case-sensitive, matching canonical CHAT speaker codes.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use talkbank_model::model::ChatFile;
    /// # let chat_file = ChatFile::new(vec![]);
    /// if let Some(chi) = chat_file.get_participant("CHI") {
    ///     println!("CHI's age: {:?}", chi.age());
    /// }
    /// ```
    #[must_use]
    pub fn get_participant(&self, code: &str) -> Option<ParticipantView<'_>> {
        build_participants_from_lines(self.lines()).report_lookup_into(code, &crate::NullErrorSink)
    }

    /// Returns matching declaration/ID pairs borrowed from current headers.
    ///
    /// Order follows the declaration. These are observations, not validation certificates.
    /// Parse and validation boundaries report join diagnostics independently.
    ///
    /// **This is the `@ID` join, not the roster.** A speaker declared in
    /// `@Participants` with no `@ID` header is absent here. For "who is in
    /// this transcript", use
    /// [`declared_speakers`](Self::declared_speakers) instead.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use talkbank_model::model::ChatFile;
    /// # let chat_file = ChatFile::new(vec![]);
    /// for participant in chat_file.all_participants() {
    ///     println!("{}: {:?}", participant.code(), participant.role());
    /// }
    /// ```
    #[must_use]
    pub fn all_participants(&self) -> Vec<ParticipantView<'_>> {
        build_participants_from_lines(self.lines()).report_borrowed_into(&crate::NullErrorSink)
    }

    /// Iterates every speaker DECLARED in `@Participants`, in declaration
    /// order, each enriched with its `@ID` metadata when that header exists.
    ///
    /// **Prefer this to [`all_participants`](Self::all_participants) for any
    /// question about who is in the transcript.** The two differ exactly when
    /// the file is invalid, and this one is the roster.
    /// [`all_participants`](Self::all_participants) is populated from the
    /// `@ID` join, so a speaker declared without an `@ID` raises E522 and is
    /// then simply absent from the map: a consumer iterating the map sees
    /// fewer speakers than the file declares, with nothing to say so. Here
    /// that speaker is present with
    /// [`id_metadata`](crate::model::DeclaredSpeaker::id_metadata) `None`.
    ///
    /// Returns an empty iterator when the file has no `@Participants` header,
    /// which is itself invalid CHAT.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use talkbank_model::model::ChatFile;
    /// # let chat_file = ChatFile::new(vec![]);
    /// for speaker in chat_file.declared_speakers() {
    ///     match speaker.id_metadata() {
    ///         Some(meta) => println!("{} ({:?}) age {:?}", speaker.code(), speaker.role(), meta.age()),
    ///         None => println!("{} ({:?}) has no @ID header", speaker.code(), speaker.role()),
    ///     }
    /// }
    /// ```
    pub fn declared_speakers(&self) -> impl Iterator<Item = DeclaredSpeaker<'_>> {
        build_participants_from_lines(self.lines()).report_declared_into(&crate::NullErrorSink)
    }

    /// The speakers `@Participants` declares as `Target_Child`, in
    /// declaration order: [`declared_speakers`](Self::declared_speakers)
    /// filtered by the declared role. The declaration decides, as it does
    /// for every role question; an `@ID` role is metadata about a declared
    /// speaker.
    ///
    /// ```rust
    /// # use talkbank_model::model::ChatFile;
    /// # let chat_file = ChatFile::new(vec![]);
    /// for child in chat_file.target_children() {
    ///     println!("{} is a target child", child.code());
    /// }
    /// ```
    pub fn target_children(&self) -> impl Iterator<Item = DeclaredSpeaker<'_>> {
        self.declared_speakers().filter(|speaker| {
            speaker
                .role()
                .is_some_and(|role| *role == crate::model::StandardRole::TargetChild)
        })
    }

    /// The sole parsed `@Participants` payload, in declared order.
    /// Rejected or repeated declarations return `None`; use
    /// [`participant_declaration`](Self::participant_declaration) for the reason.
    ///
    /// Sibling of [`id_headers`](Self::id_headers), and there for the same
    /// stated reason: a reader that wants the declaration list should not
    /// hand-roll the `Header::Participants` match.
    #[must_use]
    pub fn participant_entries(&self) -> Option<&crate::model::ParticipantEntries> {
        self.participant_declaration().ok()
    }

    /// Admit exactly one parsed participant declaration, with no first-wins fallback.
    pub fn participant_declaration(
        &self,
    ) -> Result<&crate::model::ParticipantEntries, crate::model::ParticipantDeclarationError> {
        crate::model::participant::participant_declaration(self.headers())
    }

    /// Returns the number of current declaration/ID pairs.
    ///
    /// This observes model headers; it does not certify their validity.
    #[must_use]
    pub fn participant_count(&self) -> usize {
        build_participants_from_lines(self.lines()).report_count_into(&crate::NullErrorSink)
    }
}

/// Half-open containment: `start <= offset < end`.
///
/// An unlocated value contains nothing: it has no source position at all,
/// which is a different fact from a zero-width span at byte 0.
fn span_contains_half_open(location: crate::Location, offset: usize) -> bool {
    location
        .span()
        .is_some_and(|span| span.contains_offset(offset))
}
