//! Convenience accessors over participant header-derived fields.
//!
//! These methods keep `Participant` usages shallow by exposing the most common
//! header-derived fields without forcing external code to dig through the
//! `IdHeader` structure.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#ID_Header>

use super::Participant;

impl Participant {
    /// Returns canonical speaker code (`CHI`, `MOT`, ...).
    ///
    /// This is the stable key used for cross-referencing utterances and headers.
    #[must_use]
    pub fn speaker_code(&self) -> &str {
        self.code.as_str()
    }

    /// Returns `true` when a birth date from `@Birth of` is attached.
    ///
    /// This is a convenience predicate for callers that branch on optional age-era metadata.
    #[must_use]
    pub const fn has_birth_date(&self) -> bool {
        self.birth_date.is_some()
    }

    /// Returns the optional `@ID` age field.
    ///
    /// The value is preserved verbatim (for example `2;6.0`) for downstream tooling.
    #[must_use]
    pub fn age(&self) -> Option<&str> {
        self.id.age.as_ref().map(crate::AgeValue::as_str)
    }

    /// Returns the optional `@ID` sex field.
    ///
    /// Values are preserved as parsed and may be absent in corpora with partial metadata.
    #[must_use]
    pub const fn sex(&self) -> Option<&super::super::Sex> {
        self.id.sex.as_ref()
    }

    /// Returns the participant's `@ID` language code.
    ///
    /// This is not necessarily the transcript default language.
    #[must_use]
    pub fn languages(&self) -> &crate::model::LanguageCodes {
        &self.id.language
    }

    /// Returns the `@ID` corpus field, `None` when the line left it blank.
    ///
    /// The corpus field is required (a blank one is reported as E514), but
    /// the model keeps a blank one as [`crate::model::RequiredIdField::Blank`]
    /// for recovery, so dataset-level routing and corpus-specific policy
    /// toggles see a present-or-absent corpus name.
    #[must_use]
    pub fn corpus(&self) -> Option<&str> {
        self.id.corpus.written().map(crate::CorpusName::as_str)
    }
}
