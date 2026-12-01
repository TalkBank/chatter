//! The `@Participants` / `@ID` / `@Birth` join, owned once.
//!
//! # Why this lives in the model rather than in a parser
//!
//! It is pure header logic over the LOWERED model: given `&[Line]`, decide
//! which speakers the file declares, in what order, and which declarations are
//! inconsistent. Nothing about it depends on how the bytes were parsed, so
//! every backend should reach the same answer by construction rather than by
//! two teams writing the same loop.
//!
//! It had been written three times. The tree-sitter parser had a production
//! copy over `&[Line]` and a test-only twin over `&[Header]` that the unit
//! tests actually exercised, so the tested one had no production caller and
//! the production one had no unit test. The re2c backend had a third,
//! hand-rolled, and that is the one that drifted: it built the map from the
//! `@ID` headers instead of from the declaration, which accounted for 445 of
//! the 446 whole-model divergences between the two backends across the
//! 107,403-file corpus, measured 2026-08-15.
//!
//! The rule, stated once so it stops being re-derived: **a speaker appears in
//! the map when `@Participants` declares it AND an `@ID` matches it**, in
//! declaration order. Everything else is a diagnostic: E522 for a declaration
//! with no `@ID`, E523 for an `@ID` with no declaration, E524 for a qualified header
//! naming an undeclared speaker.
//!
//! # CHAT format requirements
//!
//! ```chat
//! @Participants:    CHI Ruth Target_Child, INV Chiat Investigator
//! @ID:    eng|chiat|CHI|10;03.||||Target_Child|||
//! @ID:    eng|chiat|INV|||||Investigator|||
//! @Birth of CHI:    28-JUN-2001
//! ```
//!
//! yields CHI (name "Ruth", role "`Target_Child`", age "10;03.", born
//! 28-JUN-2001) and INV (name "Chiat", role "Investigator").

use std::collections::HashMap;

use indexmap::IndexMap;
use smallvec::SmallVec;

use crate::errors::source_location::ErrorVec;
use crate::model::{
    ChatDate, DeclaredSpeaker, Header, IDHeader, Line, Participant, ParticipantEntries,
    ParticipantEntry, QualifiedKind, SpeakerCode,
};
use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};

/// A borrowed join plan and its declaration/metadata diagnostics.
///
/// # Why this is a type rather than a `(map, errors)` pair
///
/// The map and the diagnostics are one answer, and the pair let a caller keep
/// half of it. The re2c backend did exactly that (`let (participants, _) =
/// ...`), so E522, E523 and E524 were silently absent from every file that
/// backend parsed, while the tree-sitter backend reported them: a validity
/// divergence with nothing in the types to notice it.
///
/// The reporting transitions are the only way to reach joined metadata; each
/// takes a sink. Possession of joined metadata is therefore proof that the
/// diagnostics were reported. Dropping them is still possible, but only by
/// naming [`NullErrorSink`](crate::errors::NullErrorSink), which says so.
#[must_use = "consume the join through a reporting transition"]
pub struct ParticipantJoin<'a> {
    roster: Option<JoinedDeclaration<'a>>,
    diagnostics: ErrorVec,
}

/// The declaration and its metadata index belong to the same observation.
struct JoinedDeclaration<'a> {
    entries: &'a ParticipantEntries,
    metadata: IndexMap<&'a str, ParticipantView<'a>>,
}

/// A declaration and its observed matching metadata; construction happens once
/// at the join boundary.
///
/// Validation can consume diagnostics without cloning ASTs.
/// A view cannot survive an edit to the headers it describes:
///
/// ```compile_fail,E0502
/// # use talkbank_model::model::ChatFile;
/// # let mut file = ChatFile::new(vec![]);
/// let participant = file.get_participant("CHI");
/// file.lines_mut().remove(0);
/// println!("{:?}", participant);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParticipantView<'a> {
    entry: &'a ParticipantEntry,
    id: &'a IDHeader,
    birth: Option<&'a ChatDate>,
}

impl<'a> ParticipantView<'a> {
    /// Canonical speaker code text.
    #[must_use]
    pub fn speaker_code(&self) -> &'a str {
        self.code().as_str()
    }

    /// Whether a birth header was observed.
    #[must_use]
    pub const fn has_birth_date(&self) -> bool {
        self.birth.is_some()
    }

    /// Speaker identity from the current declaration.
    #[must_use]
    pub const fn code(&self) -> &'a SpeakerCode {
        &self.entry.speaker_code
    }

    /// Matching observed ID header; this is not a validity certificate.
    #[must_use]
    pub const fn id(&self) -> &'a IDHeader {
        self.id
    }

    /// Observed birth date, if present.
    #[must_use]
    pub const fn birth_date(&self) -> Option<&'a ChatDate> {
        self.birth
    }

    /// Name from the declaration.
    #[must_use]
    pub const fn name(&self) -> Option<&'a crate::model::ParticipantName> {
        self.entry.name()
    }

    /// Role from the declaration.
    #[must_use]
    pub const fn role(&self) -> Option<&'a crate::model::ParticipantRole> {
        self.entry.role()
    }

    /// Observed age text.
    #[must_use]
    pub fn age(&self) -> Option<&'a str> {
        self.id.age.as_ref().map(crate::AgeValue::as_str)
    }

    /// Observed sex metadata.
    #[must_use]
    pub const fn sex(&self) -> Option<&'a crate::model::Sex> {
        self.id.sex.as_ref()
    }

    /// Languages from the ID header.
    #[must_use]
    pub fn languages(&self) -> &'a crate::model::LanguageCodes {
        &self.id.language
    }

    /// Corpus name from the ID header, `None` when blank.
    #[must_use]
    pub fn corpus(&self) -> Option<&'a str> {
        self.id.corpus.written().map(crate::CorpusName::as_str)
    }

    /// Explicit detached snapshot, no longer tied to subsequent header edits.
    #[must_use]
    pub fn to_owned_participant(self) -> Participant {
        let mut participant = Participant::new(self.entry.clone(), self.id.clone());
        if let Some(date) = self.birth {
            participant = participant.with_birth_date(date.clone());
        }
        participant
    }
}

impl<'a> ParticipantJoin<'a> {
    /// Report diagnostics before exposing views borrowed from the source lines.
    pub fn report_borrowed_into(
        self,
        errors: &(impl ErrorSink + ?Sized),
    ) -> Vec<ParticipantView<'a>> {
        self.report(errors)
            .map_or_else(Vec::new, |roster| roster.metadata.into_values().collect())
    }

    /// Report the join's diagnostics into `errors` and yield the participant map.
    pub fn report_into(
        self,
        errors: &(impl ErrorSink + ?Sized),
    ) -> IndexMap<SpeakerCode, Participant> {
        self.report(errors).map_or_else(IndexMap::new, |roster| {
            roster
                .metadata
                .into_values()
                .map(|joined| (joined.code().clone(), joined.to_owned_participant()))
                .collect()
        })
    }

    /// Report and read one exact borrowed code without materializing all views.
    pub(crate) fn report_lookup_into(
        self,
        code: &str,
        errors: &(impl ErrorSink + ?Sized),
    ) -> Option<ParticipantView<'a>> {
        self.report(errors)?.metadata.get(code).copied()
    }

    /// Report and count matching pairs without materializing the views.
    pub(crate) fn report_count_into(self, errors: &(impl ErrorSink + ?Sized)) -> usize {
        self.report(errors)
            .map_or(0, |roster| roster.metadata.len())
    }

    /// Report and lend every declaration in order, including any without an ID.
    pub(crate) fn report_declared_into<S: ErrorSink + ?Sized>(
        self,
        errors: &S,
    ) -> impl Iterator<Item = DeclaredSpeaker<'a>> + use<'a, S> {
        self.report(errors).into_iter().flat_map(|roster| {
            roster.entries.into_iter().map(move |entry| {
                let metadata = roster.metadata.get(entry.speaker_code.as_str()).copied();
                DeclaredSpeaker::new(entry, metadata)
            })
        })
    }

    fn report(self, errors: &(impl ErrorSink + ?Sized)) -> Option<JoinedDeclaration<'a>> {
        errors.report_vec(self.diagnostics);
        self.roster
    }
}

/// Whether all observed ID headers were readable for absence claims.
#[derive(Default)]
enum IDCoverage {
    #[default]
    Complete,
    Rejected,
}

/// Build the participant map from parsed lines, preserving source spans in
/// diagnostics.
///
/// Scans `lines` for `@Participants`, `@ID` and `@Birth of` headers, then
/// cross-references them. Only `Line::Header` variants are inspected;
/// utterance and dependent-tier lines are skipped.
///
/// A file with no `@Participants` header declares no speakers, so the map is
/// empty and nothing is reported: without a declaration there is no
/// `@ID` to call orphaned.
///
/// # Diagnostics
///
/// - **E522** (`SpeakerNotDefined`): a speaker in `@Participants` has no `@ID`.
/// - **E523** (`OrphanIDHeader`): an `@ID` header has no `@Participants` entry.
/// - **E524** (`UndeclaredQualifiedParticipant`): a qualified header names an
///   undeclared speaker, independently of ID metadata availability.
pub fn build_participants_from_lines(lines: &[Line]) -> ParticipantJoin<'_> {
    ParticipantHeaders::observe(located_headers(lines)).into_join()
}

/// Report the participant relation of assembled lines without building a metadata map.
pub fn report_participant_diagnostics(lines: &[Line], errors: &(impl ErrorSink + ?Sized)) {
    ParticipantHeaders::observe(located_headers(lines)).report_diagnostics(errors);
}

fn located_headers(lines: &[Line]) -> impl Iterator<Item = (&Header, crate::Location)> + Clone {
    lines.iter().filter_map(Line::as_located_header)
}

/// Located participant headers with their declaration admission result.
/// The ID and qualified headers can only be joined against this declaration.
pub(crate) struct ParticipantHeaders<'source> {
    state: ParticipantHeaderState<'source>,
}

enum ParticipantHeaderState<'source> {
    Declared(DeclaredParticipantHeaders<'source>),
    Unavailable {
        reason: super::ParticipantDeclarationError,
        id_headers: Vec<LocatedId<'source>>,
    },
}

#[derive(Clone, Copy)]
struct LocatedId<'source> {
    id: &'source IDHeader,
    location: crate::Location,
}

/// The actual ID reference and the evidence for its speaker.
/// Language checks also consume this evidence when no roster was admitted.
pub(crate) struct IdReference<'source> {
    written: LocatedId<'source>,
    speaker: IdSpeaker<'source>,
}

/// Speaker evidence from the same declaration lookup that joined the ID.
#[derive(Clone, Copy)]
pub(crate) enum IdSpeaker<'source> {
    Blank,
    Declared {
        entry: &'source ParticipantEntry,
        occurrence: IdOccurrence,
    },
    Undeclared(&'source SpeakerCode),
    Indeterminate(&'source SpeakerCode),
}

/// Order of a written ID for the same speaker code.
#[derive(Clone, Copy)]
pub(crate) enum IdOccurrence {
    First,
    Repeated,
}

impl<'source> IdReference<'source> {
    pub(crate) const fn id(&self) -> &'source IDHeader {
        self.written.id
    }

    pub(crate) const fn location(&self) -> crate::Location {
        self.written.location
    }

    pub(crate) const fn declaration(&self) -> Option<&'source ParticipantEntry> {
        match self.speaker {
            IdSpeaker::Declared { entry, .. } => Some(entry),
            IdSpeaker::Blank | IdSpeaker::Undeclared(_) | IdSpeaker::Indeterminate(_) => None,
        }
    }

    pub(crate) const fn speaker(&self) -> IdSpeaker<'source> {
        self.speaker
    }
}

struct DeclaredParticipantHeaders<'source> {
    declaration: super::roster::AdmittedParticipantDeclaration<'source, crate::Location>,
    relations: ParticipantRelations<'source>,
}

#[derive(Default)]
struct ParticipantRelations<'source> {
    id_headers: Vec<LocatedId<'source>>,
    id_coverage: IDCoverage,
    qualified: Vec<QualifiedReference<'source>>,
}

/// A capture of declaration and metadata occurrences from one header walk.
/// Completing it consumes all observations before the join can resolve IDs
/// and qualified references against authoritative entries.
pub(crate) struct ParticipantHeaderScan<'source> {
    declarations: super::roster::ParticipantDeclarations<'source, crate::Location>,
    relations: ParticipantRelations<'source>,
}

struct QualifiedReference<'source> {
    speaker: &'source SpeakerCode,
    location: crate::Location,
    body: QualifiedReferenceBody<'source>,
}

enum QualifiedReferenceBody<'source> {
    Birth(&'source ChatDate),
    Birthplace,
    FirstLanguage,
}

impl QualifiedReferenceBody<'_> {
    const fn kind(&self) -> QualifiedKind {
        match self {
            Self::Birth(_) => QualifiedKind::Birth,
            Self::Birthplace => QualifiedKind::Birthplace,
            Self::FirstLanguage => QualifiedKind::L1Of,
        }
    }
}

/// First matching observations for one declared speaker.
struct SpeakerMetadata<'source> {
    declaration: &'source ParticipantEntry,
    id: Option<&'source IDHeader>,
    birth: Option<&'source ChatDate>,
}

impl<'source> SpeakerMetadata<'source> {
    const fn new(declaration: &'source ParticipantEntry) -> Self {
        Self {
            declaration,
            id: None,
            birth: None,
        }
    }
}

/// Borrow declaration keys once. The usual short roster stays inline; larger
/// rosters use hashing so cross-references do not repeatedly scan all speakers.
enum MetadataBySpeaker<'source> {
    Inline(SmallVec<[SpeakerMetadata<'source>; 4]>),
    Indexed(HashMap<&'source SpeakerCode, SpeakerMetadata<'source>>),
}

impl<'source> MetadataBySpeaker<'source> {
    fn of(entries: &'source crate::model::ParticipantEntries) -> Self {
        if entries.len() <= 4 {
            Self::Inline(entries.iter().map(SpeakerMetadata::new).collect())
        } else {
            let mut index = HashMap::with_capacity(entries.len());
            for entry in entries {
                index
                    .entry(&entry.speaker_code)
                    .or_insert_with(|| SpeakerMetadata::new(entry));
            }
            Self::Indexed(index)
        }
    }

    fn entry(&mut self, speaker: &SpeakerCode) -> Option<&mut SpeakerMetadata<'source>> {
        match self {
            Self::Inline(entries) => entries
                .iter_mut()
                .find(|entry| &entry.declaration.speaker_code == speaker),
            Self::Indexed(entries) => entries.get_mut(speaker),
        }
    }
}

impl<'source> ParticipantHeaders<'source> {
    fn observe(headers: impl Iterator<Item = (&'source Header, crate::Location)>) -> Self {
        let mut scan = ParticipantHeaderScan::new();
        for (header, location) in headers {
            scan.record(header, location);
        }
        scan.finish()
    }

    pub(crate) const fn declaration(
        &self,
    ) -> Result<&'source crate::model::ParticipantEntries, super::ParticipantDeclarationError> {
        match &self.state {
            ParticipantHeaderState::Declared(declared) => Ok(declared.declaration.entries()),
            ParticipantHeaderState::Unavailable { reason, .. } => Err(*reason),
        }
    }

    pub(crate) fn into_join(self) -> ParticipantJoin<'source> {
        match self.state {
            ParticipantHeaderState::Declared(declared) => declared.into_join(),
            ParticipantHeaderState::Unavailable { .. } => ParticipantJoin {
                roster: None,
                diagnostics: ErrorVec::new(),
            },
        }
    }

    pub(crate) fn report_diagnostics(self, errors: &(impl ErrorSink + ?Sized)) {
        if let ParticipantHeaderState::Declared(declared) = self.state {
            errors.report_vec(declared.relate(|_| {}, |_| {}));
        }
    }

    /// Supply each ID's speaker evidence once and return the join's findings.
    /// Independent ID checks also run when roster admission failed.
    pub(crate) fn observe_ids(self, mut record: impl FnMut(IdReference<'source>)) -> ErrorVec {
        match self.state {
            ParticipantHeaderState::Declared(declared) => declared.relate(|_| {}, record),
            ParticipantHeaderState::Unavailable { reason, id_headers } => {
                use super::ParticipantDeclarationError;
                for written in id_headers {
                    let speaker = match written.id.speaker.written() {
                        None => IdSpeaker::Blank,
                        Some(code) => match reason {
                            ParticipantDeclarationError::Absent => IdSpeaker::Undeclared(code),
                            ParticipantDeclarationError::Rejected
                            | ParticipantDeclarationError::Repeated => {
                                IdSpeaker::Indeterminate(code)
                            }
                        },
                    };
                    record(IdReference { written, speaker });
                }
                ErrorVec::new()
            }
        }
    }
}

impl<'source> ParticipantHeaderScan<'source> {
    pub(crate) fn new() -> Self {
        Self {
            declarations: super::roster::ParticipantDeclarations::Absent,
            relations: ParticipantRelations::default(),
        }
    }

    /// Preserve source order within each kind. Diagnostics report every
    /// orphaned header, including repeats, rather than one per speaker.
    pub(crate) fn record(&mut self, header: &'source Header, location: crate::Location) {
        match header {
            Header::ID(id) => self.relations.id_headers.push(LocatedId { id, location }),
            Header::UnparsedID(_) => self.relations.id_coverage = IDCoverage::Rejected,
            Header::Participants { entries } => self.declarations.record(entries, location),
            Header::UnparsedParticipants(_) => self.declarations.reject(),
            Header::Birth {
                participant, date, ..
            } => self.relations.qualified.push(QualifiedReference {
                speaker: participant,
                location,
                body: QualifiedReferenceBody::Birth(date),
            }),
            Header::Birthplace { participant, .. } => {
                self.relations.qualified.push(QualifiedReference {
                    speaker: participant,
                    location,
                    body: QualifiedReferenceBody::Birthplace,
                });
            }
            Header::L1Of { participant, .. } => self.relations.qualified.push(QualifiedReference {
                speaker: participant,
                location,
                body: QualifiedReferenceBody::FirstLanguage,
            }),
            Header::Utf8
            | Header::Begin
            | Header::End
            | Header::Languages { .. }
            | Header::UnparsedLanguages(_)
            | Header::EmptyContent(_)
            | Header::Date { .. }
            | Header::Comment { .. }
            | Header::Pid { .. }
            | Header::Media(_)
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
            | Header::Blank
            | Header::Transcriber { .. }
            | Header::Warning { .. }
            | Header::Unknown { .. }
            | Header::Activities { .. }
            | Header::Bck { .. }
            | Header::Options { .. }
            | Header::Page { .. }
            | Header::Videos { .. }
            | Header::T { .. } => {}
        }
    }

    pub(crate) fn finish(self) -> ParticipantHeaders<'source> {
        let state = match self.declarations.admit() {
            Ok(declaration) => ParticipantHeaderState::Declared(DeclaredParticipantHeaders {
                declaration,
                relations: self.relations,
            }),
            Err(reason) => ParticipantHeaderState::Unavailable {
                reason,
                id_headers: self.relations.id_headers,
            },
        };
        ParticipantHeaders { state }
    }
}

impl<'source> DeclaredParticipantHeaders<'source> {
    fn into_join(self) -> ParticipantJoin<'source> {
        let entries = self.declaration.entries();
        let mut metadata = IndexMap::new();
        let diagnostics = self.relate(
            |view| {
                metadata.insert(view.speaker_code(), view);
            },
            |_| {},
        );
        ParticipantJoin {
            roster: Some(JoinedDeclaration { entries, metadata }),
            diagnostics,
        }
    }

    fn relate(
        self,
        mut matched: impl FnMut(ParticipantView<'source>),
        mut record: impl FnMut(IdReference<'source>),
    ) -> ErrorVec {
        let Self {
            declaration,
            relations,
        } = self;
        let ParticipantRelations {
            id_headers,
            id_coverage,
            qualified,
        } = relations;
        let (entries, participants_location) = declaration.into_parts();
        let mut metadata = MetadataBySpeaker::of(entries);
        let mut unmatched_references = ErrorVec::new();
        for written in id_headers {
            let id = written.id;
            let speaker = match id.speaker.written() {
                None => IdSpeaker::Blank,
                Some(code) => match metadata.entry(code) {
                    Some(entry) => {
                        let occurrence = if entry.id.is_some() {
                            IdOccurrence::Repeated
                        } else {
                            entry.id = Some(id);
                            IdOccurrence::First
                        };
                        IdSpeaker::Declared {
                            entry: entry.declaration,
                            occurrence,
                        }
                    }
                    None => IdSpeaker::Undeclared(code),
                },
            };
            record(IdReference { written, speaker });
            if !matches!(speaker, IdSpeaker::Declared { .. }) {
                unmatched_references.push(orphan_id_diagnostic(written));
            }
        }

        for reference in qualified {
            let speaker = reference.speaker;
            if let Some(entry) = metadata.entry(speaker) {
                if let QualifiedReferenceBody::Birth(date) = reference.body {
                    entry.birth.get_or_insert(date);
                }
            } else {
                let keyword = reference.body.kind().keyword();
                unmatched_references.push(
                    ParseError::new(
                        ErrorCode::UndeclaredQualifiedParticipant,
                        DiagnosticLocation::from(reference.location),
                        ErrorContext::new(
                            speaker.as_str(),
                            crate::Span::new(0, speaker.len()),
                            speaker.as_str(),
                        ),
                        format!(
                            "{keyword} references undeclared speaker '{speaker}'"
                        ),
                    )
                    .with_suggestion(format!(
                        "Declare {speaker} in @Participants or correct the {keyword} speaker reference"
                    )),
                );
            }
        }

        let mut diagnostics = ErrorVec::new();
        for entry in entries {
            let speaker_code = &entry.speaker_code;
            let observation = metadata.entry(speaker_code);
            if let Some(SpeakerMetadata {
                id: Some(id),
                birth,
                ..
            }) = observation
            {
                matched(ParticipantView {
                    entry,
                    id,
                    birth: *birth,
                });
                continue;
            }
            if matches!(id_coverage, IDCoverage::Rejected) {
                // An unreadable ID may belong to this speaker. Absence is unproven.
                continue;
            }
            let speaker = speaker_code.as_str();
            diagnostics.push(
                ParseError::new(
                    ErrorCode::SpeakerNotDefined,
                    DiagnosticLocation::from(participants_location),
                    ErrorContext::new(speaker, crate::Span::new(0, speaker.len()), speaker),
                    format!(
                        "Speaker '{speaker}' declared in @Participants but has no matching @ID header"
                    ),
                )
                .with_suggestion(format!(
                    "Add an @ID header for declared speaker '{speaker}' with its observed metadata"
                )),
            );
        }
        diagnostics.extend(unmatched_references);
        diagnostics
    }
}

fn orphan_id_diagnostic(written: LocatedId<'_>) -> ParseError {
    let LocatedId { id, location } = written;
    // Blank speaker and undeclared speaker are distinct source observations.
    let (speaker_str, message, suggestion) = match &id.speaker {
        crate::model::RequiredIdField::Written(speaker) => (
            speaker.as_str(),
            format!(
                "@ID header for '{}' but speaker not in @Participants",
                speaker.as_str()
            ),
            format!("Add to @Participants: {} <name> <role>", speaker.as_str()),
        ),
        crate::model::RequiredIdField::Blank => (
            "",
            "@ID header has a blank speaker, so it names no speaker in @Participants".to_string(),
            "Write the code of a speaker declared in @Participants in the third @ID field"
                .to_string(),
        ),
    };
    ParseError::new(
        ErrorCode::OrphanIDHeader,
        DiagnosticLocation::from(location),
        ErrorContext::new(
            speaker_str,
            crate::Span::new(0, speaker_str.len()),
            speaker_str,
        ),
        message,
    )
    .with_suggestion(suggestion)
}

#[cfg(test)]
mod tests;
