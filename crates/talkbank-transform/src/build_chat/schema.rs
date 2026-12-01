//! Structured description of a transcript to assemble into CHAT.
//!
//! This is the general, text-based input to [`build_chat`](super::build_chat):
//! participants, optional media, and utterances given as pre-formatted CHAT
//! main-tier text. Any CHAT generator (the MICASE/SBCSAE converters, external
//! tools) fills this in and gets back a mutable `ChatFile` requiring validation.
//!
//! The facts a builder cannot invent arrive already typed: the languages
//! and participants are nonempty lists, the languages are `LanguageCode`s,
//! and each participant's corpus is a [`StatedCorpus`], which cannot be
//! blank. A description without them cannot be written down, so the builder
//! never checks for them. The remaining raw `String` fields are parsed into
//! typed model values at the build boundary (speaker codes and roles in
//! `headers`), following the parse-at-the-edge rule. The batchalign
//! ASR path (word-level tokens with per-word timing, retrace runs, `%wor`) is
//! deliberately NOT part of this general builder; it layers its own richer
//! schema on top downstream.

use talkbank_model::model::{
    AgeValue, BlankContent, ChatDate, ChatOptionFlags, CommentContent, CorpusName, CustomIdField,
    EducationDescription, GroupName, HeaderContent, LanguageCode, MediaStatus, NonEmptyVec,
    PidValue, SesValue, Sex, SituationDescription, TranscriberName,
};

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
    /// Optional media filename (e.g. `"recording.mp3"`). The extension is
    /// stripped for the `@Media` header.
    pub media_name: Option<String>,
    /// Optional media type (`"audio"`, `"video"`, or `"missing"`).
    /// Absence defaults to `"audio"`; an unsupported declared type is refused.
    pub media_type: Option<String>,
    /// Optional `@PID` (persistent TalkBank handle). Emitted between `@UTF8`
    /// and `@Begin`. This is assigned at publish, not derivable from source:
    /// preserve an existing PID here, never mint one. `None` omits the header.
    pub pid: Option<PidValue>,
    /// Optional media linkage status for the `@Media` header.
    ///
    /// `MediaStatus::Unlinked` is the correct value for a transcript that
    /// names its media but has no timing bullets yet (pre-forced-alignment):
    /// omitting the status asserts the transcript IS time-linked, which fails
    /// validation (E544, MediaLinkageWithoutTiming) when no bullets are
    /// present. Forced alignment removes the status once it adds bullets.
    pub media_status: Option<MediaStatus>,
    /// Optional `@Date` (recording/transcript date). `None` omits the header.
    pub date: Option<ChatDate>,
    /// Optional `@Situation` (setting description). `None` omits the header.
    pub situation: Option<SituationDescription>,
    /// Optional `@Options` (CHAT processing flags, e.g. `CA`). `None` omits it.
    pub options: Option<ChatOptionFlags>,
    /// Optional `@Transcriber` (transcriber name(s)). `None` omits the header.
    pub transcriber: Option<TranscriberName>,
    /// Free-text `@Comment` header lines (e.g. speaker usage restrictions,
    /// preserved provenance). Emitted in order at the end of the header block.
    /// Each is nonblank by construction (`CommentContent::try_from_text`), so
    /// the builder cannot write an empty `@Comment` header.
    pub comments: Vec<CommentContent>,
    /// Utterances in document order.
    pub utterances: Vec<UtteranceDesc>,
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
    /// Speaker code (e.g. `"CHI"`, `"INV"`).
    pub id: String,
    /// Participant name for `@Participants`, one word (E554). `None` omits
    /// the name field (output `CODE Role`); `Some(..)` adds it (output
    /// `CODE Name Role`).
    pub name: Option<talkbank_model::model::ParticipantName>,
    /// Participant role (e.g. `"Target_Child"`, `"Investigator"`).
    pub role: String,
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
    pub fn new(id: impl Into<String>, role: impl Into<String>, corpus: StatedCorpus) -> Self {
        Self {
            id: id.into(),
            name: None,
            role: role.into(),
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

/// A single utterance, given as pre-formatted CHAT main-tier text.
#[derive(Debug, Clone)]
pub struct UtteranceDesc {
    /// Optional utterance comment, retained as a typed `%com` tier.
    pub comment: Option<talkbank_model::model::ComTier>,
    /// Speaker code for this utterance's main tier.
    pub speaker: String,
    /// The CHAT main-tier text, parsed via tree-sitter into a validated
    /// utterance.
    pub text: String,
    /// Optional utterance-level start time in ms (emits an inline bullet).
    /// Must be supplied together with `end_ms` and nonempty main-tier text.
    pub start_ms: Option<u64>,
    /// Optional utterance-level end time in ms; requires `start_ms` too.
    pub end_ms: Option<u64>,
    /// Optional per-utterance language (ISO 639-3). When set and different
    /// from the primary language, a `[- lang]` precode is prepended.
    pub lang: Option<String>,
}
