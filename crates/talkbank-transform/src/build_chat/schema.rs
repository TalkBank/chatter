//! Structured description of a transcript to assemble into CHAT.
//!
//! This is the general input to [`build_chat`](super::build_chat):
//! participants, optional media, and a body of utterances and comments in
//! document order. An utterance's main tier is either CHAT text (for a
//! caller that holds text) or model nodes (for a converter that never
//! writes CHAT text); see [`MainTierInput`]. Any CHAT generator (format
//! converters, external tools) fills this in and gets back a mutable
//! `ChatFile` requiring validation.
//!
//! The facts a builder cannot invent arrive already typed: the languages
//! and participants are nonempty lists, the languages are `LanguageCode`s,
//! and each participant's corpus is a [`StatedCorpus`], which cannot be
//! blank. A description without them cannot be written down, so the builder
//! never checks for them. The remaining raw `String` fields are parsed into
//! typed model values at the build boundary, following the
//! parse-at-the-edge rule; a participant's role arrives as a `StandardRole`; a participant's code arrives
//! admitted (`SpeakerSpelling`), and so does an utterance's speaker
//! (`MainTierSpeaker`, the same spelling taken on to the length rule). The batchalign ASR path
//! (word-level tokens with per-word timing, retrace runs, `%wor`) is
//! deliberately NOT part of this general builder; it layers its own richer
//! schema on top downstream.

use talkbank_model::model::{
    AgeValue, BlankContent, ChatDate, ChatOptionFlags, ComTier, CommentContent, CorpusName,
    CustomIdField, EducationDescription, GroupName, HeaderContent, KnownMediaStatus,
    KnownMediaType, LanguageCode, Linker, MediaFilename, MediaFilenameError, MediaHeader,
    MediaTiming, NonEmptyVec, PidValue, Postcode, SesValue, Sex, SituationDescription,
    StandardRole, Terminator, TranscriberName, UtteranceContent,
};
use talkbank_model::validation::{MainTierSpeaker, SpeakerSpelling};

/// Description of a transcript to assemble into CHAT.
#[derive(Debug, Clone)]
pub struct TranscriptDescription {
    /// ISO 639-3 language codes for `@Languages`, primary first. Nonempty
    /// by type: a builder cannot know a transcript's language, so the caller
    /// must state at least one (it once defaulted, silently, to `eng`).
    pub langs: NonEmptyVec<LanguageCode>,
    /// Participant entries; CHAT requires at least one, and the type holds
    /// at least one.
    pub participants: NonEmptyVec<ParticipantDesc>,
    /// The recording the transcript names in `@Media`, if any. Its type and
    /// status exist only with a name, so neither can be given without one.
    pub media: Option<MediaDescription>,
    /// Optional `@PID` (persistent TalkBank handle). Emitted between `@UTF8`
    /// and `@Begin`. This is assigned at publish, not derivable from source:
    /// preserve an existing PID here, never mint one. `None` omits the header.
    pub pid: Option<PidValue>,
    /// Optional `@Date` (recording/transcript date). `None` omits the header.
    pub date: Option<ChatDate>,
    /// Optional `@Situation` (setting description). `None` omits the header.
    pub situation: Option<SituationDescription>,
    /// Optional `@Options` (CHAT processing flags, e.g. `CA`). `None` omits it.
    pub options: Option<ChatOptionFlags>,
    /// Optional `@Transcriber` (transcriber name(s)). `None` omits the header.
    pub transcriber: Option<TranscriberName>,
    /// Everything after the header block, in document order: utterances
    /// and `@Comment` lines. A comment placed before the first utterance is
    /// written right after the header block (where speaker usage
    /// restrictions or preserved provenance go), so it needs no list of its
    /// own.
    pub body: Vec<BodyItem>,
}

/// The recording a transcript names, for its `@Media` header.
///
/// Made only by [`Self::new`], which admits the name, so a description
/// always holds a name an `@Media` line can carry and the builder has
/// nothing left to refuse.
#[derive(Debug, Clone)]
pub struct MediaDescription {
    /// The admitted `@Media` name: a local name's stem, or a remote URL
    /// whole.
    name: MediaFilename,
    /// `audio` or `video`. There is no default: the caller states it, and
    /// the type admits only CHAT's media types, so the builder cannot be
    /// handed one CHAT lacks.
    media_type: KnownMediaType,
    /// Optional media linkage status.
    ///
    /// `KnownMediaStatus::Unlinked` is the correct value for a transcript that
    /// names its media but has no timing bullets yet (pre-forced-alignment):
    /// omitting the status asserts the transcript IS time-linked, which fails
    /// validation (E544, MediaLinkageWithoutTiming) when no bullets are
    /// present. Forced alignment removes the status once it adds bullets.
    status: Option<KnownMediaStatus>,
}

impl MediaDescription {
    /// A recording of `media_type` named `name`, with no status.
    ///
    /// `name` is EXTERNAL input: a media filename, a path or a remote URL
    /// (e.g. `"recording.mp3"`). Its whole spelling must be one `@Media` can
    /// carry (the comma is its delimiter), so discarded directories cannot
    /// hide malformed input. A remote URL is kept whole; a local name is
    /// reduced to its stem (directories and extension dropped), which must
    /// itself be a name `@Media` can carry.
    ///
    /// # Errors
    ///
    /// The [`MediaFilenameError`] for a spelling `@Media` cannot carry and
    /// read back unchanged.
    pub fn new(name: &str, media_type: KnownMediaType) -> Result<Self, MediaFilenameError> {
        Ok(Self {
            name: admit_media_name(name)?,
            media_type,
            status: None,
        })
    }

    /// The same recording with `status`.
    #[must_use]
    pub fn with_status(self, status: KnownMediaStatus) -> Self {
        Self {
            status: Some(status),
            ..self
        }
    }

    /// The admitted `@Media` name.
    #[must_use]
    pub const fn name(&self) -> &MediaFilename {
        &self.name
    }

    /// The media type.
    #[must_use]
    pub const fn media_type(&self) -> KnownMediaType {
        self.media_type
    }

    /// The media status, if one was stated.
    #[must_use]
    pub const fn status(&self) -> Option<KnownMediaStatus> {
        self.status
    }

    /// The `@Media` header this description writes.
    #[must_use]
    pub fn header(&self) -> MediaHeader {
        let header = MediaHeader::new(self.name.clone(), self.media_type.into());
        match self.status {
            Some(status) => header.with_status(status.into()),
            None => header,
        }
    }
}

/// Preserve an admitted remote reference; reduce a local name to its stem.
/// The complete spelling is admitted before path reduction, so discarded
/// components cannot hide malformed input, and the reduced stem is
/// admitted again.
fn admit_media_name(raw: &str) -> Result<MediaFilename, MediaFilenameError> {
    let filename = MediaFilename::parse(raw)?;
    if filename.is_remote_url() {
        return Ok(filename);
    }

    let candidate = std::path::Path::new(filename.as_str());
    let normalized = candidate
        .file_stem()
        .filter(|stem| !stem.is_empty())
        .or_else(|| candidate.file_name())
        .filter(|name| !name.is_empty())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| raw.to_string());
    MediaFilename::parse(&normalized)
}

/// One item of a transcript's body, in document order.
#[derive(Debug, Clone)]
pub enum BodyItem {
    /// An utterance.
    Utterance(UtteranceDesc),
    /// An `@Comment` line where it stands. Nonblank by construction
    /// (`CommentContent::try_from_text`), so the builder cannot write an
    /// empty one.
    Comment(CommentContent),
}

/// A participant in the transcript.
///
/// `id`, `role`, and `corpus` map to the first, eighth, and second `@ID`
/// fields; the optional demographic fields carry the remaining `@ID` slots
/// (`language|corpus|code|age|sex|group|SES|role|education|custom`). They are
/// modeled with the same typed values as [`talkbank_model::model::IDHeader`]
/// (`AgeValue`, `Sex`, ...) rather than raw strings, so a generator cannot
/// silently emit a malformed demographic field or, as a prior bug did, drop
/// demographics entirely because the input schema had nowhere to put them.
#[derive(Debug, Clone)]
pub struct ParticipantDesc {
    /// Speaker code (e.g. `CHI`, `INV`), admitted by the character rule
    /// (`SpeakerSpelling::admit`: nonempty, ASCII letters, digits, `_`, `'`,
    /// `+` and `-`, the class both parsers read), which is all validation
    /// asks of a code declared in `@Participants` and `@ID`.
    /// A participant who speaks is named on its main tiers by a
    /// `MainTierSpeaker`, the same spelling taken on to the length rule
    /// (`MainTierSpeaker::spelling`), so the two compare without either
    /// being admitted again.
    pub id: SpeakerSpelling,
    /// Participant name for `@Participants`, one word (E554). `None` omits
    /// the name field (output `CODE Role`); `Some(..)` adds it (output
    /// `CODE Name Role`).
    pub name: Option<talkbank_model::model::ParticipantName>,
    /// Participant role, from CHAT's closed vocabulary, so a builder cannot
    /// write a role validation refuses (E532).
    pub role: StandardRole,
    /// Corpus name for `@ID`; never blank (see [`StatedCorpus`]).
    pub corpus: StatedCorpus,
    /// `@ID` field 4 (age). `None` leaves the field empty.
    pub age: Option<AgeValue>,
    /// `@ID` field 5 (sex). `None` leaves the field empty.
    pub sex: Option<Sex>,
    /// `@ID` field 6 (group). `None` leaves the field empty.
    pub group: Option<GroupName>,
    /// `@ID` field 7 (socioeconomic status). `None` leaves the field empty.
    pub ses: Option<SesValue>,
    /// `@ID` field 9 (education). `None` leaves the field empty.
    pub education: Option<EducationDescription>,
    /// `@ID` field 10 (corpus-specific custom extension). `None` leaves it empty.
    pub custom: Option<CustomIdField>,
    /// Optional first language as an ISO 639-3 code, emitted as a
    /// per-participant `@L1 of SPK:` constant header (immediately after
    /// the `@ID` block). `None` omits it.
    pub l1_language: Option<LanguageCode>,
}

impl ParticipantDesc {
    /// A participant with only the three required `@ID` fields set and every
    /// optional demographic field empty. Use the `with_*` setters to add
    /// demographics; this constructor keeps call sites from having to name
    /// every field, so adding a future field never silently defaults an
    /// existing caller's data.
    pub fn new(id: SpeakerSpelling, role: StandardRole, corpus: StatedCorpus) -> Self {
        Self {
            id,
            name: None,
            role,
            corpus,
            age: None,
            sex: None,
            group: None,
            ses: None,
            education: None,
            custom: None,
            l1_language: None,
        }
    }

    /// Sets the `@Participants` name field to an admitted one-word name.
    pub fn with_name(mut self, name: talkbank_model::model::ParticipantName) -> Self {
        self.name = Some(name);
        self
    }

    /// Sets the `@ID` age field.
    pub fn with_age(mut self, age: AgeValue) -> Self {
        self.age = Some(age);
        self
    }

    /// Sets the `@ID` sex field.
    pub fn with_sex(mut self, sex: Sex) -> Self {
        self.sex = Some(sex);
        self
    }

    /// Sets the `@ID` group field.
    pub fn with_group(mut self, group: GroupName) -> Self {
        self.group = Some(group);
        self
    }

    /// Sets the `@ID` socioeconomic-status field.
    pub fn with_ses(mut self, ses: SesValue) -> Self {
        self.ses = Some(ses);
        self
    }

    /// Sets the `@ID` education field.
    pub fn with_education(mut self, education: EducationDescription) -> Self {
        self.education = Some(education);
        self
    }

    /// Sets the `@ID` custom-extension field.
    pub fn with_custom(mut self, custom: CustomIdField) -> Self {
        self.custom = Some(custom);
        self
    }

    /// Sets the participant's first language (`@L1 of`) as an ISO 639-3 code.
    pub fn with_l1_language(mut self, language: LanguageCode) -> Self {
        self.l1_language = Some(language);
        self
    }
}

/// The corpus a generator states for the `@ID` headers it writes.
///
/// The model's [`CorpusName`] admits a blank field, because a parsed `@ID`
/// may legitimately leave it empty (validation reports that). A builder
/// writing a new transcript cannot know a corpus it was not told, and must
/// not invent one: it once substituted the plausible-looking literal
/// `corpus_name`. So this type is never blank. Its one constructor applies
/// the workspace's single blank-text decision, [`HeaderContent::admit`], so
/// empty and whitespace-only names are both refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatedCorpus(CorpusName);

impl StatedCorpus {
    /// Admit a corpus name exactly as written.
    ///
    /// # Errors
    ///
    /// [`BlankContent`] when `name` is empty or only whitespace.
    pub fn new(name: &str) -> Result<Self, BlankContent> {
        HeaderContent::admit(name).map(|text| Self(CorpusName::new(text.as_str())))
    }

    /// The corpus name as written.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<&str> for StatedCorpus {
    type Error = BlankContent;

    /// Same as [`StatedCorpus::new`].
    fn try_from(name: &str) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

/// One utterance: its speaker, its main tier (text or model nodes) and the
/// typed facts either form can carry.
///
/// `language` and `timing` are stated here, typed, for both forms. Text
/// that already holds a `[- code]` precode or a terminal bullet must not
/// state the same fact again here: the builder refuses it rather than
/// choosing one.
#[derive(Debug, Clone)]
pub struct UtteranceDesc {
    /// Speaker code for this utterance's main tier, admitted as one a main
    /// tier can carry (`MainTierSpeaker::admit`: ASCII, no colon or
    /// whitespace, at most eight characters), so the builder never writes a
    /// speaker it was not given or splices a refused one into text.
    pub speaker: MainTierSpeaker,
    /// The main tier's content, as CHAT text or as model nodes.
    pub main: MainTierInput,
    /// The utterance's `[- code]` language precode: a switch to a secondary
    /// language. The builder refuses the primary language (the first of
    /// [`TranscriptDescription::langs`]; a marker repeating the language
    /// already in force is not written) and a language `langs` does not
    /// declare, with [`super::UtteranceBuildError::PrimaryLanguage`] and
    /// [`super::UtteranceBuildError::UndeclaredLanguage`].
    pub language: Option<LanguageCode>,
    /// The utterance's terminal media bullet (`start_end`), as an admitted
    /// interval: a converter states a real span of media time, so the
    /// builder cannot write an empty or backward bullet.
    pub timing: Option<MediaTiming>,
    /// An utterance comment, kept as a `%com` tier.
    pub comment: Option<ComTier>,
}

impl UtteranceDesc {
    /// An utterance with no precode, timing or `%com` tier; add them with
    /// the `with_*` setters.
    pub fn new(speaker: MainTierSpeaker, main: MainTierInput) -> Self {
        Self {
            speaker,
            main,
            language: None,
            timing: None,
            comment: None,
        }
    }

    /// Sets the `[- code]` language precode, a secondary language of the
    /// description (see [`Self::language`]).
    #[must_use]
    pub fn with_language(mut self, language: LanguageCode) -> Self {
        self.language = Some(language);
        self
    }

    /// Sets the terminal media bullet.
    #[must_use]
    pub fn with_timing(mut self, timing: MediaTiming) -> Self {
        self.timing = Some(timing);
        self
    }

    /// Sets the `%com` tier.
    #[must_use]
    pub fn with_comment(mut self, comment: ComTier) -> Self {
        self.comment = Some(comment);
        self
    }
}

/// An utterance's main-tier content, in one of two closed forms.
#[derive(Debug, Clone)]
pub enum MainTierInput {
    /// CHAT main-tier text (what follows `*SPK:\t`), read by the fragment
    /// parser in the description's `@Options` context. For a caller that
    /// holds text, such as a command-line flag. Blank text is refused
    /// ([`super::UtteranceBuildError::BlankText`]): a caller with nothing to
    /// say omits the body item.
    Text(String),
    /// Model nodes, for a converter that builds a transcript from another
    /// format: no CHAT text exists before the writer serializes the model.
    Typed(TypedMainTier),
}

/// A main tier as model nodes: everything [`talkbank_model::model::MainTier`]
/// holds except what the description states itself (speaker, precode and
/// terminal bullet in [`UtteranceDesc`]) and what only a parser can
/// observe (locations, recovery).
///
/// Each node comes from the model's admitting constructors, which refuse
/// what the grammar cannot read in that node on its own: word text holds
/// only word-segment characters and never begins with the omission prefix
/// `0`, a bracketed construct encloses something, and so on. A constructor
/// sees one node, not its neighbours, so it does not promise that every
/// sequence of nodes is written as text that reads back as the same
/// sequence; validation of the built file, and the round-trip contract test
/// over the reference corpus, are what hold the whole. The builder applies
/// what the fragment parser applies beyond reading characters (the
/// `@Options` interpretation and the trailing-bullet rule), and validation
/// admits the whole file as it admits parsed input.
#[derive(Debug, Clone)]
pub struct TypedMainTier {
    /// Discourse linkers at the start of the tier (`++`, `+<`, ...).
    pub linkers: Vec<Linker>,
    /// The content: words, groups, events, pauses, overlap points and the
    /// rest. Nonempty: an utterance with nothing in it cannot be stated.
    pub content: NonEmptyVec<UtteranceContent>,
    /// The terminator. Optional, as in CHAT: a CA transcript may end an
    /// utterance without one when it has no postcodes, and validation
    /// decides where that is legal.
    pub terminator: Option<Terminator>,
    /// Postcodes after the terminator (`[+ bch]`, ...).
    pub postcodes: Vec<Postcode>,
}

impl TypedMainTier {
    /// A main tier with this content and terminator, and no linkers or
    /// postcodes.
    pub fn new(content: NonEmptyVec<UtteranceContent>, terminator: Option<Terminator>) -> Self {
        Self {
            linkers: Vec::new(),
            content,
            terminator,
            postcodes: Vec::new(),
        }
    }

    /// Sets the linkers.
    #[must_use]
    pub fn with_linkers(mut self, linkers: Vec<Linker>) -> Self {
        self.linkers = linkers;
        self
    }

    /// Sets the postcodes.
    #[must_use]
    pub fn with_postcodes(mut self, postcodes: Vec<Postcode>) -> Self {
        self.postcodes = postcodes;
        self
    }
}
