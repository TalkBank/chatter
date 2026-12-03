//! Typed model for the `@ID` header.
//!
//! CHAT format:
//! `@ID:\tlang|corpus|speaker|age|sex|group|ses|role|education|custom|`
//!
//! Reference:
//! - <https://talkbank.org/0info/manuals/CHAT.html#ID_Header>

use super::{
    AgeValue, CorpusName, CustomIdField, EducationDescription, GroupName, IdLanguages,
    LanguageCode, LanguageCodes, ParticipantRole, SesValue, Sex, SpeakerCode, StandardRole,
    WriteChat,
};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use talkbank_derive::{SemanticEq, SpanShift};

/// A required `@ID` field as its line wrote it: a value, or left blank.
///
/// The corpus (2nd field), speaker (3rd) and role (8th) are required, but a
/// line can still leave one blank. That blank is the [`Self::Blank`] state,
/// never an empty string inside the value type: [`Self::Written`] holds a
/// [`WrittenIdField`], which only [`Self::read`] builds and only from
/// nonempty text. Validation reads the state and reports each blank one
/// (E514, E511, E515) from an exhaustive match, so a validity proof never
/// holds one. A blank field is invalid content, not syntax recovery: the
/// parse admits it with no parse finding, as it did the empty string.
///
/// JSON keeps the field's plain string. `""` is read as `Blank` through
/// [`Self::read_text`], so import cannot build an empty written value
/// either, and the schema is the value type's own. `Debug` shows a written value as the
/// value itself and a blank field as `Blank`.
#[derive(Clone, PartialEq, Eq, Hash, SpanShift)]
pub enum RequiredIdField<T> {
    /// The field holds this nonempty value.
    Written(WrittenIdField<T>),
    /// The line left the field empty.
    Blank,
}

/// The nonempty value of a written required `@ID` field. It has no public
/// constructor: [`RequiredIdField::read_text`] is the only route from text,
/// and it builds one only from nonempty text; a builder's [`StandardRole`]
/// is written by type. It dereferences to the value.
#[derive(Clone, PartialEq, Eq, Hash, SpanShift)]
pub struct WrittenIdField<T>(T);

impl<T: std::fmt::Debug> std::fmt::Debug for WrittenIdField<T> {
    /// The value's own form: the wrapper only carries the nonempty proof.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for RequiredIdField<T> {
    /// A written value as itself, a blank field as `Blank`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Written(value) => value.fmt(f),
            Self::Blank => f.write_str("Blank"),
        }
    }
}

impl<T> std::ops::Deref for WrittenIdField<T> {
    type Target = T;

    /// The written value.
    fn deref(&self) -> &T {
        &self.0
    }
}

/// A required `@ID` field's value type, read from the field's nonempty
/// text. The one route from a line's (or JSON's) text to a written value,
/// so a parser, a builder holding text and JSON import read a field alike.
pub trait IdFieldValue: AsRef<str> + Sized {
    /// The value written as `text`.
    fn read_written(text: crate::model::NonEmptyStr<'_>) -> Self;
}

/// The free-text fields (corpus, speaker) are their text.
impl<T: AsRef<str> + for<'a> From<&'a str>> IdFieldValue for T {
    fn read_written(text: crate::model::NonEmptyStr<'_>) -> Self {
        Self::from(text.as_str())
    }
}

/// The role field is the role vocabulary's one reading of text: a standard
/// role, or the text kept as unsupported for validation to flag (E532).
impl IdFieldValue for ParticipantRole {
    fn read_written(text: crate::model::NonEmptyStr<'_>) -> Self {
        Self::from_non_empty(text)
    }
}

impl From<StandardRole> for RequiredIdField<ParticipantRole> {
    /// A builder's role, written: a standard role is never blank, so no
    /// text is read.
    fn from(role: StandardRole) -> Self {
        Self::Written(WrittenIdField(role.into()))
    }
}

impl<T: IdFieldValue> RequiredIdField<T> {
    /// Read a field from its text: empty text is `Blank`, anything else is
    /// the value written. The admission parsers and JSON import share.
    pub fn read_text(text: &str) -> Self {
        match crate::model::NonEmptyStr::new(text) {
            Ok(text) => Self::Written(WrittenIdField(T::read_written(text))),
            Err(crate::model::EmptyText) => Self::Blank,
        }
    }
}

impl<T: AsRef<str>> RequiredIdField<T> {
    /// The written value, or `None` when the field is blank.
    pub fn written(&self) -> Option<&T> {
        match self {
            Self::Written(value) => Some(value),
            Self::Blank => None,
        }
    }

    /// The field's text as the line holds it, empty when blank: for writing
    /// the line and quoting it in a diagnostic, never for deciding presence.
    pub fn as_written(&self) -> &str {
        match self {
            Self::Written(value) => value.as_ref(),
            Self::Blank => "",
        }
    }

    /// Whether the line left this field blank.
    pub const fn is_blank(&self) -> bool {
        matches!(self, Self::Blank)
    }
}

impl<T: crate::model::SemanticEq> crate::model::SemanticEq for RequiredIdField<T> {
    /// Same state, and for written fields semantically equal values.
    fn semantic_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Written(left), Self::Written(right)) => left.0.semantic_eq(&right.0),
            (Self::Blank, Self::Blank) => true,
            (Self::Written(_), Self::Blank) | (Self::Blank, Self::Written(_)) => false,
        }
    }
}

impl<T: crate::model::SemanticDiff> crate::model::SemanticDiff for RequiredIdField<T> {
    /// Diffs written values recursively and reports a written/blank mismatch.
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut crate::model::SemanticPath,
        report: &mut crate::model::SemanticDiffReport,
        ctx: &mut crate::model::SemanticDiffContext,
    ) {
        use crate::model::SemanticDiffKind::ValueMismatch;
        match (self, other) {
            (Self::Written(left), Self::Written(right)) => {
                left.0.semantic_diff_into(&right.0, path, report, ctx);
            }
            (Self::Blank, Self::Blank) => {}
            (Self::Written(_), Self::Blank) => {
                report.push_with_context(path, ValueMismatch, "Written", "Blank", ctx);
            }
            (Self::Blank, Self::Written(_)) => {
                report.push_with_context(path, ValueMismatch, "Blank", "Written", ctx);
            }
        }
    }
}

impl<T: WriteChat> WriteChat for RequiredIdField<T> {
    /// Writes the value, or nothing for a blank field, as written.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Written(value) => value.0.write_chat(w),
            Self::Blank => Ok(()),
        }
    }
}

impl<T: Serialize> Serialize for RequiredIdField<T> {
    /// The value's own form; a blank field is the empty string.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Written(value) => value.0.serialize(serializer),
            Self::Blank => serializer.serialize_str(""),
        }
    }
}

impl<'de, T: IdFieldValue> Deserialize<'de> for RequiredIdField<T> {
    /// Reads the field's string, then classifies it with [`Self::read_text`].
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = std::borrow::Cow::<'de, str>::deserialize(deserializer)?;
        Ok(Self::read_text(&text))
    }
}

impl<T: JsonSchema> JsonSchema for RequiredIdField<T> {
    /// The value type's schema: the wire form is unchanged.
    fn schema_name() -> std::borrow::Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        T::schema_id()
    }

    fn inline_schema() -> bool {
        T::inline_schema()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }
}

/// Parsed payload of one `@ID` header line.
///
/// This type keeps the ten-field pipe layout explicit. Optional slots are
/// serialized as empty segments so canonical output still includes the trailing
/// pipe expected by CHAT tooling.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct IDHeader {
    /// Language codes for this participant (same format as `@Languages`).
    /// May contain multiple comma-separated codes for multilingual speakers.
    /// A list written with an empty item keeps it ([`IdLanguages`]).
    pub language: IdLanguages,

    /// Corpus name (2nd `@ID` field). Required: every `@ID` names its corpus
    /// (`lang|corpus|code|...`). A blank one (the empty string in JSON) is
    /// held as blank and reported as E514.
    pub corpus: RequiredIdField<CorpusName>,

    /// Required speaker code used by main-tier lines. A blank one (the empty
    /// string in JSON) is held as blank and reported as E511.
    pub speaker: RequiredIdField<SpeakerCode>,

    /// Optional age (`years;months.days` in CHAT form).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age: Option<AgeValue>,

    /// Optional sex token (`male` or `female`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,

    /// Optional group label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupName>,

    /// Optional socioeconomic-status value (ethnicity, SES code, or both).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ses: Option<SesValue>,

    /// Required participant role (for example `Target_Child`, `Mother`). A
    /// blank one (the empty string in JSON) is held as blank and reported as
    /// E515.
    pub role: RequiredIdField<ParticipantRole>,

    /// Optional education description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub education: Option<EducationDescription>,

    /// Optional corpus-specific extension field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_field: Option<CustomIdField>,
}

impl IDHeader {
    /// Builds an `@ID` payload from the speaker and role, with one language.
    ///
    /// The corpus starts [`RequiredIdField::Blank`]: set it with
    /// [`Self::with_corpus`], since validation reports a blank one (E514). For multi-language IDs, use [`Self::from_languages`].
    pub fn new(
        language: impl Into<LanguageCode>,
        speaker: impl AsRef<str>,
        role: StandardRole,
    ) -> Self {
        Self::from_languages(LanguageCodes::new(vec![language.into()]), speaker, role)
    }

    /// Build from the language list (for multi-language participants). The
    /// corpus starts blank, as in [`Self::new`].
    pub fn from_languages(
        languages: impl Into<IdLanguages>,
        speaker: impl AsRef<str>,
        role: StandardRole,
    ) -> Self {
        Self::required_only(
            languages.into(),
            RequiredIdField::read_text(speaker.as_ref()),
            role.into(),
        )
    }

    /// The header with its required fields and every optional one absent:
    /// the one ten-field literal, shared by the builders and the parsers'
    /// [`Self::from_read`]. The corpus starts blank.
    fn required_only(
        language: IdLanguages,
        speaker: RequiredIdField<SpeakerCode>,
        role: RequiredIdField<ParticipantRole>,
    ) -> Self {
        Self {
            language,
            corpus: RequiredIdField::Blank,
            speaker,
            age: None,
            sex: None,
            group: None,
            ses: None,
            role,
            education: None,
            custom_field: None,
        }
    }

    /// The header a parser read: the one builder both parser backends use,
    /// so they agree on which written fields are present and how each is
    /// classified. An optional field written empty is absent; a required
    /// field (corpus, speaker, role) written empty or not at all is
    /// [`RequiredIdField::Blank`].
    #[must_use]
    pub fn from_read(fields: IdFieldsRead<'_>) -> Self {
        fn written(field: Option<&str>) -> Option<&str> {
            field.filter(|text| !text.is_empty())
        }
        let mut id = Self::required_only(
            fields.language,
            RequiredIdField::read_text(fields.speaker),
            RequiredIdField::read_text(fields.role),
        );
        if let Some(corpus) = fields.corpus {
            id = id.with_corpus(corpus);
        }
        if let Some(age) = written(fields.age) {
            id = id.with_age(age);
        }
        if let Some(sex) = written(fields.sex) {
            id = id.with_sex(Sex::from_text(sex));
        }
        if let Some(group) = written(fields.group) {
            id = id.with_group(group);
        }
        if let Some(ses) = written(fields.ses) {
            id = id.with_ses(SesValue::from_text(ses));
        }
        if let Some(education) = written(fields.education) {
            id = id.with_education(education);
        }
        if let Some(custom) = written(fields.custom) {
            id = id.with_custom_field(custom);
        }
        id
    }

    /// Sets the required corpus field; an empty name leaves it blank.
    #[must_use]
    pub fn with_corpus(mut self, corpus: impl AsRef<str>) -> Self {
        self.corpus = RequiredIdField::read_text(corpus.as_ref());
        self
    }

    /// Sets the required speaker field; an empty code leaves it blank.
    #[must_use]
    pub fn with_speaker(mut self, speaker: impl AsRef<str>) -> Self {
        self.speaker = RequiredIdField::read_text(speaker.as_ref());
        self
    }

    /// Sets the required role field to a standard role.
    #[must_use]
    pub fn with_role(mut self, role: StandardRole) -> Self {
        self.role = role.into();
        self
    }

    /// Sets the optional age field.
    #[must_use]
    pub fn with_age(mut self, age: impl Into<AgeValue>) -> Self {
        self.age = Some(age.into());
        self
    }

    /// Sets the optional sex field.
    #[must_use]
    pub fn with_sex(mut self, sex: Sex) -> Self {
        self.sex = Some(sex);
        self
    }

    /// Sets the optional group field.
    #[must_use]
    pub fn with_group(mut self, group: impl Into<GroupName>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Sets the optional SES field.
    #[must_use]
    pub fn with_ses(mut self, ses: impl Into<SesValue>) -> Self {
        self.ses = Some(ses.into());
        self
    }

    /// Sets the optional education field.
    #[must_use]
    pub fn with_education(mut self, education: impl Into<EducationDescription>) -> Self {
        self.education = Some(education.into());
        self
    }

    /// Sets the optional custom extension field.
    #[must_use]
    pub fn with_custom_field(mut self, custom_field: impl Into<CustomIdField>) -> Self {
        self.custom_field = Some(custom_field.into());
        self
    }
}

/// The fields of an `@ID` line as a parser read them, with its language
/// list admitted: the input of [`IDHeader::from_read`].
#[derive(Clone, Debug)]
pub struct IdFieldsRead<'a> {
    /// The admitted language list.
    pub language: IdLanguages,
    /// The corpus field, when the line has its slot.
    pub corpus: Option<&'a str>,
    /// The speaker field, empty when blank.
    pub speaker: &'a str,
    /// The age field, when written.
    pub age: Option<&'a str>,
    /// The sex field, when written.
    pub sex: Option<&'a str>,
    /// The group field, when written.
    pub group: Option<&'a str>,
    /// The SES field, when written.
    pub ses: Option<&'a str>,
    /// The role field, empty when blank.
    pub role: &'a str,
    /// The education field, when written.
    pub education: Option<&'a str>,
    /// The custom field, when written.
    pub custom: Option<&'a str>,
}

impl WriteChat for IDHeader {
    /// Serializes canonical `@ID` text with ten pipe-delimited slots.
    ///
    /// Optional fields are emitted as empty segments so output remains stable
    /// for tools that expect the trailing delimiter.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        crate::model::HeaderPrefix::from(crate::model::FixedKind::Id).write_start(w)?;
        self.language.write_chat(w)?;
        w.write_char('|')?;

        self.corpus.write_chat(w)?;
        w.write_char('|')?;

        crate::model::WriteChat::write_chat(&self.speaker, w)?;
        w.write_char('|')?;

        if let Some(ref age) = self.age {
            w.write_str(age.as_str())?;
        }
        w.write_char('|')?;

        if let Some(ref sex) = self.sex {
            w.write_str(sex.as_str())?;
        }
        w.write_char('|')?;

        if let Some(ref group) = self.group {
            w.write_str(group.as_str())?;
        }
        w.write_char('|')?;

        if let Some(ref ses) = self.ses {
            crate::model::WriteChat::write_chat(&ses, w)?;
        }
        w.write_char('|')?;

        crate::model::WriteChat::write_chat(&self.role, w)?;
        w.write_char('|')?;

        if let Some(ref education) = self.education {
            w.write_str(education.as_str())?;
        }
        w.write_char('|')?;

        if let Some(ref custom_field) = self.custom_field {
            w.write_str(custom_field.as_str())?;
        }
        w.write_char('|')
    }
}

impl std::fmt::Display for IDHeader {
    /// Formats this header as canonical CHAT `@ID` text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}
