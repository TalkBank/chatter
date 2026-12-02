//! Participant-related code types (`@Participants` records).
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Speaker_ID>

use crate::interned_newtype;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

interned_newtype! {
    /// Participant role in conversation
    ///
    /// Roles describe the participant's function in the conversation.
    /// Common examples: "`Target_Child`", "Mother", "Father", "Investigator"
    ///
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
    pub struct ParticipantRole,
    interner: crate::model::participant_interner()
}

/// The text is not one `@Participants` word.
///
/// A word is what the grammar's `participant_word` matches: nonempty, with
/// no space, tab, comma or line break (`[^, \r\n\t]+`). A name of several
/// parts is written as one word, its parts joined with `_` (`Sue_Day`).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "not one @Participants word (empty, or contains a space, tab, comma or line break; join a name's parts with _): {0:?}"
)]
pub struct NotOneParticipantWord(pub String);

/// Whether `text` is exactly one `@Participants` word. A `const fn`, so a
/// literal can be checked when the program is compiled.
const fn is_one_participant_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        if matches!(bytes[index], b' ' | b'\t' | b',' | b'\r' | b'\n') {
            return false;
        }
        index += 1;
    }
    true
}

/// A string newtype whose every value is one `@Participants` word: built
/// only through `new`, which refuses anything else, and deserialized
/// through it, so no route can carry a space into the type.
macro_rules! participant_word_newtype {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, SemanticEq, SpanShift)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(smol_str::SmolStr);

        impl $name {
            /// Admit `text` as written.
            ///
            /// # Errors
            ///
            /// [`NotOneParticipantWord`] when `text` is empty or contains a
            /// space, tab, comma or line break.
            pub fn new(text: impl AsRef<str>) -> Result<Self, NotOneParticipantWord> {
                let text = text.as_ref();
                if is_one_participant_word(text) {
                    Ok(Self(smol_str::SmolStr::new(text)))
                } else {
                    Err(NotOneParticipantWord(text.to_owned()))
                }
            }
        }

        impl $name {
            /// A word written in the program, checked when it is compiled.
            ///
            /// Use it only to initialize a `const` item: there the check runs
            /// at compile time, so a literal that is not one word fails the
            /// build instead of a run.
            #[must_use]
            pub const fn literal(text: &'static str) -> Self {
                assert!(
                    is_one_participant_word(text),
                    "a participant word literal is one word"
                );
                Self(smol_str::SmolStr::new_static(text))
            }
        }

        crate::string_newtype_read_impls!($name);

        impl TryFrom<String> for $name {
            type Error = NotOneParticipantWord;
            fn try_from(text: String) -> Result<Self, Self::Error> {
                Self::new(text)
            }
        }

        impl TryFrom<&str> for $name {
            type Error = NotOneParticipantWord;
            fn try_from(text: &str) -> Result<Self, Self::Error> {
                Self::new(text)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0.to_string()
            }
        }

        impl JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }

            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "type": "string",
                    "minLength": 1,
                    "pattern": "^[^ \t,\r\n]+$"
                })
            }
        }
    };
}

participant_word_newtype!(
    /// The name (or specific role) in an `@Participants` entry: one word.
    ///
    /// Untrusted strings must cross admission.
    /// ```compile_fail
    /// use talkbank_model::model::ParticipantName;
    /// let name: ParticipantName = "Rose Marie".into();
    /// ```
    ///
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
    ParticipantName
);

participant_word_newtype!(
    /// One word of an `@Participants` entry, as the grammar reads it.
    ParticipantWord
);

impl ParticipantName {
    /// Two names joined as one, `First` and `Investigator` giving
    /// `First_Investigator`: the CHAT way to write a name of several parts,
    /// and one word by construction, since `_` is a word character.
    #[must_use]
    pub fn joined(first: &Self, second: &Self) -> Self {
        Self(smol_str::format_smolstr!("{}_{}", first.0, second.0))
    }

    /// A decimal numeral as a name part: digits only, so one word by
    /// construction.
    #[must_use]
    pub fn from_number(number: usize) -> Self {
        Self(smol_str::format_smolstr!("{number}"))
    }
}

impl From<ParticipantWord> for ParticipantName {
    /// A participant word in the name position is a name: both carry the
    /// same one-word invariant, so nothing is checked again.
    fn from(word: ParticipantWord) -> Self {
        Self(word.0)
    }
}

/// Three or more words, the shape no position can read: the payload of
/// [`ParticipantWords::ExtraWords`]. Its list is private and built only by
/// [`ParticipantWords::try_assign`] and `TryFrom<Vec<T>>`, which both refuse
/// fewer than three, so no value holds fewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParticipantOverflow<T>(Vec<T>);

impl<T> ParticipantOverflow<T> {
    /// The words in source order.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }

    /// How many words there are; always three or more.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Never empty; present for the `len`/`is_empty` pairing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }
}

impl crate::model::SemanticEq for ParticipantOverflow<ParticipantWord> {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.0.semantic_eq(&other.0)
    }
}

impl crate::model::SemanticDiff for ParticipantOverflow<ParticipantWord> {
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut crate::model::SemanticPath,
        report: &mut crate::model::SemanticDiffReport,
        ctx: &mut crate::model::SemanticDiffContext,
    ) {
        self.0.semantic_diff_into(&other.0, path, report, ctx);
    }
}

impl crate::SpanShift for ParticipantOverflow<ParticipantWord> {
    fn try_map_spans<E>(
        self,
        _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(self)
    }
}

/// Fewer than three words were offered as an overflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("an @Participants entry with extra words has at least three words after its code, not {0}")]
pub struct TooFewForOverflow(pub usize);

impl<T> TryFrom<Vec<T>> for ParticipantOverflow<T> {
    type Error = TooFewForOverflow;
    fn try_from(words: Vec<T>) -> Result<Self, Self::Error> {
        match words.len() {
            0..=2 => Err(TooFewForOverflow(words.len())),
            _ => Ok(Self(words)),
        }
    }
}

impl Serialize for ParticipantOverflow<ParticipantWord> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for ParticipantOverflow<ParticipantWord> {
    /// Reads the word list and admits it only with three or more words.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let words = Vec::<ParticipantWord>::deserialize(deserializer)?;
        Self::try_from(words).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for ParticipantOverflow<ParticipantWord> {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ParticipantOverflow".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let word = generator.subschema_for::<ParticipantWord>();
        schemars::json_schema!({
            "type": "array",
            "items": word,
            "minItems": 3
        })
    }
}

/// The positional reading of the words after a speaker code in an
/// `@Participants` entry: `CODE Role` or `CODE Name Role`.
///
/// The one owner of that reading, generic over what a word is: both parsers
/// assign admitted [`ParticipantWord`]s, the pseudonymizer assigns
/// source-bound nodes. Three or more words have no positional reading, so
/// they stay together as [`ParticipantWords::ExtraWords`] instead of being
/// joined into a name with spaces, which CHAT cannot write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParticipantWords<T> {
    /// No word follows the speaker code.
    MissingRole,
    /// A role, with the name before it when there is one.
    Complete {
        /// The word before the role.
        name: Option<T>,
        /// The last word.
        role: T,
    },
    /// Three or more words: no position identifies the name or the role.
    ExtraWords(ParticipantOverflow<T>),
}

impl<T> ParticipantWords<T> {
    /// Assign `words`, in source order, to their positions.
    #[must_use]
    pub fn assign(words: impl IntoIterator<Item = T>) -> Self {
        match Self::try_assign(words.into_iter().map(Ok::<_, std::convert::Infallible>)) {
            Ok(assigned) => assigned,
            Err(never) => match never {},
        }
    }

    /// Assign words during admission. Only the overflow variant collects a list.
    ///
    /// # Errors
    /// Returns the first failed word admission.
    pub fn try_assign<E>(words: impl IntoIterator<Item = Result<T, E>>) -> Result<Self, E> {
        let mut words = words.into_iter();
        Ok(
            match (
                words.next().transpose()?,
                words.next().transpose()?,
                words.next().transpose()?,
            ) {
                (None, _, _) => Self::MissingRole,
                (Some(role), None, _) => Self::Complete { name: None, role },
                (Some(name), Some(role), None) => Self::Complete {
                    name: Some(name),
                    role,
                },
                (Some(first), Some(second), Some(third)) => Self::ExtraWords(ParticipantOverflow(
                    [Ok(first), Ok(second), Ok(third)]
                        .into_iter()
                        .chain(words)
                        .collect::<Result<_, _>>()?,
                )),
            },
        )
    }
}

impl ParticipantWords<ParticipantWord> {
    /// The model's state for these admitted words.
    #[must_use]
    pub fn details(self) -> ParticipantDetails {
        match self {
            Self::MissingRole => ParticipantDetails::MissingRole {},
            Self::Complete { name, role } => ParticipantDetails::Complete {
                name: name.map(ParticipantName::from),
                role: ParticipantRole::new(role.as_str()),
            },
            Self::ExtraWords(words) => ParticipantDetails::ExtraWords { words },
        }
    }
}

/// The observed name and role of a participant, an explicit missing role,
/// or the words of an entry no position can read.
///
/// The positional syntax cannot identify a name without a final role token.
/// Keeping the optional name inside Complete prevents an omitted role from
/// turning an alleged name into a different role during serialization.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticipantDetails {
    /// Observed role token and optional preceding name; validity is separate.
    Complete {
        /// Optional name preceding the role.
        name: Option<ParticipantName>,
        /// Observed role token, not an inferred value from ID metadata.
        role: ParticipantRole,
    },
    /// Only a speaker code was observed.
    MissingRole {},
    /// More words than a name and a role, kept as observed (E554).
    ExtraWords {
        /// Every word after the speaker code, in source order.
        words: ParticipantOverflow<ParticipantWord>,
    },
}

impl ParticipantDetails {
    /// Borrow an observed name, if the positional syntax identifies one.
    #[must_use]
    pub const fn name(&self) -> Option<&ParticipantName> {
        match self {
            Self::Complete { name, .. } => name.as_ref(),
            Self::MissingRole {} | Self::ExtraWords { .. } => None,
        }
    }

    /// Borrow the observed role without inventing text for an omission.
    #[must_use]
    pub const fn role(&self) -> Option<&ParticipantRole> {
        match self {
            Self::Complete { role, .. } => Some(role),
            Self::MissingRole {} | Self::ExtraWords { .. } => None,
        }
    }

    /// Remove a name without altering role evidence.
    pub fn clear_name(&mut self) {
        match self {
            Self::Complete { name, .. } => *name = None,
            Self::MissingRole {} | Self::ExtraWords { .. } => {}
        }
    }
}

/// Participant entry in @Participants header
///
/// Format: `SPEAKER_CODE [Optional Name] Role`
/// Example: `CHI Alex Target_Child` or `MOT Mother`
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct ParticipantEntry {
    /// Observed speaker code.
    pub speaker_code: super::SpeakerCode,
    /// The name and role, an explicit role omission, or extra words.
    pub details: ParticipantDetails,
}

impl ParticipantEntry {
    /// Construct observed name/role syntax; vocabulary validation is separate.
    #[must_use]
    pub const fn new(
        speaker_code: super::SpeakerCode,
        name: Option<ParticipantName>,
        role: ParticipantRole,
    ) -> Self {
        Self {
            speaker_code,
            details: ParticipantDetails::Complete { name, role },
        }
    }

    /// The entry a parser observed: a speaker code and the positional
    /// reading of the words after it.
    #[must_use]
    pub fn from_words(
        speaker_code: super::SpeakerCode,
        words: ParticipantWords<ParticipantWord>,
    ) -> Self {
        Self {
            speaker_code,
            details: words.details(),
        }
    }

    /// The name established by the positional syntax.
    #[must_use]
    pub const fn name(&self) -> Option<&ParticipantName> {
        self.details.name()
    }

    /// The role token, if one was observed.
    #[must_use]
    pub const fn role(&self) -> Option<&ParticipantRole> {
        self.details.role()
    }
}

impl crate::model::WriteChat for ParticipantEntry {
    /// Writes one entry, without the enclosing header label or list separator.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        crate::model::WriteChat::write_chat(&self.speaker_code, w)?;
        match &self.details {
            ParticipantDetails::Complete { name, role } => {
                if let Some(name) = name {
                    w.write_str(" ")?;
                    crate::model::WriteChat::write_chat(name, w)?;
                }
                w.write_str(" ")?;
                crate::model::WriteChat::write_chat(role, w)
            }
            ParticipantDetails::MissingRole {} => Ok(()),
            ParticipantDetails::ExtraWords { words } => words.iter().try_for_each(|word| {
                w.write_str(" ")?;
                crate::model::WriteChat::write_chat(word, w)
            }),
        }
    }
}

impl crate::validation::Validate for ParticipantEntry {
    /// Validates speaker-code formatting and role membership against CHAT role vocabulary.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        self.report_issues_at(context.field_location, errors);
    }
}

impl ParticipantEntry {
    pub(crate) fn report_issues_at(&self, field: crate::Location, errors: &impl crate::ErrorSink) {
        let location = crate::DiagnosticLocation::from(field);
        // A declaration: only the character rule applies, never the
        // main-tier length limit. An empty code has its own code (E512).
        match crate::validation::SpeakerSpelling::admit(self.speaker_code.clone()) {
            Ok(_) => {}
            Err(crate::validation::UnspellableSpeaker::Empty) => {
                errors.report(crate::ParseError::new(
                    crate::ErrorCode::EmptyParticipantCode,
                    location,
                    crate::ErrorContext::new("", crate::Span::new(0, 0), "speaker_code"),
                    "Participant speaker code cannot be empty",
                ));
            }
            Err(refusal @ crate::validation::UnspellableSpeaker::ReservedCharacter(_)) => {
                crate::validation::report_invalid_speaker(
                    &self.speaker_code,
                    &refusal,
                    field,
                    errors,
                );
            }
        }

        let role = match &self.details {
            ParticipantDetails::Complete { role, .. } => role,
            ParticipantDetails::MissingRole {} => {
                errors.report(crate::ParseError::at_location(
                    crate::ErrorCode::EmptyParticipantRole,
                    field,
                    "Participant declaration has no role",
                ));
                return;
            }
            ParticipantDetails::ExtraWords { words } => {
                errors.report(crate::ParseError::at_location(
                    crate::ErrorCode::ParticipantEntryExtraWords,
                    field,
                    format!(
                        "Participant {} has {} words after its code; an entry is the code, \
                         an optional name and the role",
                        self.speaker_code.as_str(),
                        words.len()
                    ),
                ));
                return;
            }
        };
        if role.as_str().is_empty() {
            errors.report(crate::ParseError::new(
                crate::ErrorCode::EmptyParticipantRole,
                location,
                crate::ErrorContext::new(role.as_str(), crate::Span::new(0, 0), "role"),
                "Participant role cannot be empty",
            ));
        } else if !crate::validation::header::participant::is_allowed_participant_role(
            role.as_str(),
        ) {
            let suggested =
                crate::validation::header::participant::suggest_similar_role(role.as_str());
            errors.report(
                crate::ParseError::new(
                    crate::ErrorCode::InvalidParticipantRole,
                    location,
                    crate::ErrorContext::new(role.as_str(), crate::Span::new(0, 0), "role"),
                    format!("Invalid participant role: '{}'", role.as_str()),
                )
                .with_suggestion(format!("Use a valid CHAT role such as: {suggested}")),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    // Test concurrency codes-participant-isolation: interners synchronize access. Tests neither
    // reset shared tables nor assert global counts or insertion order.

    // Test state codes-participant-state: the synchronized participant and speaker interners are
    // used by their public constructors. JSON values and diagnostic collectors are local.

    /// Guards: Explicit missing-role JSON rejects contradictory fields, preserves omission and
    ///   reports `EmptyParticipantRole`.
    /// Kind: wire
    /// Not a type: `ParticipantDetails` has disjoint complete and missing-role states, and
    ///   participant tokens retain their own typed identities. External JSON can omit required
    ///   evidence or contradict its state tag before enum admission.
    /// State: [codes-participant-state]
    /// Concurrency: [codes-participant-isolation]
    #[test]
    fn omitted_role_requires_explicit_wire_evidence_and_remains_invalid()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::validation::Validate;
        let wire = serde_json::json!({"speaker_code":"CHI", "details":{"state":"missing_role"}});
        let entry: ParticipantEntry = serde_json::from_value(wire.clone())
            .map_err(|error| format!("explicit omission: {error:?}"))?;
        assert_eq!(entry.details, ParticipantDetails::MissingRole {});
        assert_eq!(
            serde_json::to_value(&entry).map_err(|error| format!("wire: {error:?}"))?,
            wire
        );
        for field in ["name", "role"] {
            let mut contradictory = wire.clone();
            contradictory["details"][field] = serde_json::json!("Mother");
            assert!(
                serde_json::from_value::<ParticipantEntry>(contradictory).is_err(),
                "missing-role syntax cannot carry a {field}"
            );
        }
        let errors = crate::ErrorCollector::new();
        entry.validate(&crate::validation::ValidationContext::new(), &errors);
        assert_eq!(
            errors
                .into_vec()
                .iter()
                .map(|error| error.code)
                .collect::<Vec<_>>(),
            vec![crate::ErrorCode::EmptyParticipantRole]
        );
        let mut absent = wire;
        absent.as_object_mut().ok_or("object")?.remove("details");
        assert!(
            serde_json::from_value::<ParticipantEntry>(absent).is_err(),
            "missing wire data must not default"
        );
        Ok(())
    }

    /// Repeated participant-role labels reuse the same interned allocation.
    ///
    /// This test guards the memory-sharing contract for frequent role strings.
    /// Guards: Repeated Mother roles share backing storage.
    /// Kind: measurement
    /// Not a type: `ParticipantDetails` has disjoint complete and missing-role states, and
    ///   participant tokens retain their own typed identities. An interned-role type cannot
    ///   establish actual deduplication across constructor calls.
    /// State: [codes-participant-state]
    /// Concurrency: [codes-participant-isolation]
    #[test]
    fn test_participant_role_interning() {
        let mother1 = ParticipantRole::new("Mother");
        let mother2 = ParticipantRole::new("Mother");

        // Same Arc (pointer equality) - strings should be interned
        assert!(Arc::ptr_eq(&mother1.0, &mother2.0));
        assert_eq!(mother1.as_str(), "Mother");
        assert_eq!(mother2.as_str(), "Mother");
    }

    /// Distinct participant roles must not alias to the same interned pointer.
    ///
    /// Avoiding aliasing keeps equality and diagnostics semantically correct.
    /// Guards: Mother and Father roles retain distinct strings and allocations.
    /// Kind: measurement
    /// Not a type: `ParticipantDetails` has disjoint complete and missing-role states, and
    ///   participant tokens retain their own typed identities. The real lookup adapter must
    ///   preserve the meaning and storage identity of different keys.
    /// State: [codes-participant-state]
    /// Concurrency: [codes-participant-isolation]
    #[test]
    fn test_participant_role_different_values() {
        let mother = ParticipantRole::new("Mother");
        let father = ParticipantRole::new("Father");

        // Different values - different Arcs
        assert!(!Arc::ptr_eq(&mother.0, &father.0));
        assert_eq!(mother.as_str(), "Mother");
        assert_eq!(father.as_str(), "Father");
    }

    /// Display output preserves the exact role label text.
    ///
    /// This ensures header serialization remains lossless for participant roles.
    /// Guards: The `Target_Child` role displays with its exact underscore spelling.
    /// Kind: transcript
    /// Not a type: `ParticipantDetails` has disjoint complete and missing-role states, and
    ///   participant tokens retain their own typed identities. The Display implementation must emit
    ///   the chosen external role label.
    /// State: [codes-participant-state]
    /// Concurrency: [codes-participant-isolation]
    #[test]
    fn test_participant_role_display() {
        let role = ParticipantRole::new("Target_Child");
        assert_eq!(role.to_string(), "Target_Child");
        assert_eq!(format!("{role}"), "Target_Child");
    }
}
