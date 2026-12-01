//! Admission of the current file's language declaration, without a stale cache.

use super::ChatFile;
use crate::model::{Header, LanguageCode};

/// A nonempty ordered declaration, distinct from an observed header's raw list.
/// Individual code validity remains the language-code validator's job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredLanguages {
    primary: LanguageCode,
    additional: Vec<LanguageCode>,
}

/// Borrowed evidence that an ordered language declaration has a primary code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeclaredLanguagesRef<'a> {
    primary: &'a LanguageCode,
    additional: &'a [LanguageCode],
}

impl DeclaredLanguages {
    /// Admit an owned declaration without inventing a primary code for emptiness.
    pub fn new(codes: Vec<LanguageCode>) -> Result<Self, LanguageDeclarationError> {
        let mut codes = codes.into_iter();
        let primary = codes.next().ok_or(LanguageDeclarationError::Empty)?;
        Ok(Self {
            primary,
            additional: codes.collect(),
        })
    }

    /// Borrow the already admitted declaration without repeating admission.
    #[must_use]
    pub fn as_ref(&self) -> DeclaredLanguagesRef<'_> {
        DeclaredLanguagesRef {
            primary: &self.primary,
            additional: &self.additional,
        }
    }

    /// Read the admitted ordered codes.
    pub fn iter(&self) -> impl Iterator<Item = &LanguageCode> + Clone {
        self.as_ref().iter()
    }

    /// Append declarations without removing or replacing the required primary.
    pub fn extend(&mut self, codes: impl IntoIterator<Item = LanguageCode>) {
        self.additional.extend(codes);
    }
}

impl<'a> DeclaredLanguagesRef<'a> {
    /// Admit a raw list at a public or mutable-header boundary.
    pub fn new(codes: &'a [LanguageCode]) -> Result<Self, LanguageDeclarationError> {
        let (primary, additional) = codes.split_first().ok_or(LanguageDeclarationError::Empty)?;
        Ok(Self {
            primary,
            additional,
        })
    }

    /// The first declared language always exists.
    #[must_use]
    pub const fn primary(self) -> &'a LanguageCode {
        self.primary
    }

    /// Remaining declarations, in source order; the first is secondary.
    #[must_use]
    pub const fn additional(self) -> &'a [LanguageCode] {
        self.additional
    }

    /// Read every declared code, preserving order and repeated values.
    pub fn iter(self) -> impl Iterator<Item = &'a LanguageCode> + Clone {
        std::iter::once(self.primary).chain(self.additional.iter())
    }

    /// Test membership without changing declaration order.
    #[must_use]
    pub fn contains(self, code: &LanguageCode) -> bool {
        self.iter().any(|declared| declared == code)
    }

    /// Copy the codes for an explicitly mutable transformation.
    #[must_use]
    pub fn to_vec(self) -> Vec<LanguageCode> {
        self.iter().cloned().collect()
    }

    /// Own the admitted declaration without checking its cardinality again.
    #[must_use]
    pub fn to_owned(self) -> DeclaredLanguages {
        DeclaredLanguages {
            primary: self.primary.clone(),
            additional: self.additional.to_vec(),
        }
    }
}

impl serde::Serialize for DeclaredLanguagesRef<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl serde::Serialize for DeclaredLanguages {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(&self.as_ref(), serializer)
    }
}

/// Why a transcript cannot supply an ordered language declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[talkbank_derive::chat_model(infrastructure)]
pub enum LanguageDeclarationError {
    /// No declaration was observed.
    #[error("missing @Languages declaration")]
    Absent,
    /// A declaration was observed but its syntax could not be admitted.
    #[error("malformed @Languages declaration")]
    Rejected,
    /// A structured declaration has no codes (including imported JSON).
    #[error("empty @Languages declaration")]
    Empty,
    /// More than one declaration was observed; no one of them is authoritative.
    #[error("repeated @Languages declarations")]
    Repeated,
}

/// Admission of the ordered declaration shared by whole-file validation and
/// callers that only need the file's language codes.
pub(crate) struct LanguageDeclarationScan<'source> {
    declaration: Result<DeclaredLanguagesRef<'source>, LanguageDeclarationError>,
}

impl<'source> LanguageDeclarationScan<'source> {
    pub(crate) const fn new() -> Self {
        Self {
            declaration: Err(LanguageDeclarationError::Absent),
        }
    }

    pub(crate) fn record(&mut self, header: &'source Header) {
        let next = match header {
            Header::Languages { codes } => DeclaredLanguagesRef::new(codes),
            Header::UnparsedLanguages(_) => Err(LanguageDeclarationError::Rejected),
            Header::Utf8
            | Header::Begin
            | Header::End
            | Header::UnparsedParticipants(_)
            | Header::UnparsedID(_)
            | Header::Participants { .. }
            | Header::ID(_)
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
            | Header::T { .. } => return,
        };
        self.declaration = match self.declaration {
            Err(LanguageDeclarationError::Absent) => next,
            Ok(_)
            | Err(
                LanguageDeclarationError::Rejected
                | LanguageDeclarationError::Empty
                | LanguageDeclarationError::Repeated,
            ) => Err(LanguageDeclarationError::Repeated),
        };
    }

    pub(crate) const fn finish(
        self,
    ) -> Result<DeclaredLanguagesRef<'source>, LanguageDeclarationError> {
        self.declaration
    }
}

impl<'a> DeclaredLanguagesRef<'a> {
    /// Observe one captured header set through canonical declaration admission.
    pub(crate) fn from_headers(
        headers: impl Iterator<Item = &'a Header>,
    ) -> Result<Self, LanguageDeclarationError> {
        let mut scan = LanguageDeclarationScan::new();
        for header in headers {
            scan.record(header);
        }
        scan.finish()
    }
}

impl ChatFile {
    /// Admit exactly one nonempty, structurally parsed language declaration.
    /// Rejected and repeated declarations retain their actual refusal.
    /// Individual code validity belongs to language-code validation.
    pub fn language_declaration(
        &self,
    ) -> Result<DeclaredLanguagesRef<'_>, LanguageDeclarationError> {
        DeclaredLanguagesRef::from_headers(self.headers())
    }
}

#[cfg(test)]
mod admission_tests {
    use super::*;

    /// Guards: Language declarations reject emptiness and preserve primary order including
    ///   duplicates.
    /// Kind: wire
    /// Not a type: Nonempty owned and borrowed declarations carry cardinality while individual code
    ///   validity remains a separate proof. External vectors and JSON projections must retain eng
    ///   spa eng order through borrowing ownership and extension.
    /// State: none
    /// Concurrency: none
    #[test]
    fn declaration_admission_preserves_order_and_refuses_empty_lists()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            DeclaredLanguages::new(Vec::new()),
            Err(LanguageDeclarationError::Empty)
        );
        assert_eq!(
            DeclaredLanguagesRef::new(&[]),
            Err(LanguageDeclarationError::Empty)
        );
        let codes = [
            LanguageCode::new("eng")?,
            LanguageCode::new("spa")?,
            LanguageCode::new("eng")?,
        ];
        let borrowed = DeclaredLanguagesRef::new(&codes)?;
        assert_eq!(borrowed.primary(), &codes[0]);
        assert_eq!(borrowed.additional(), &codes[1..]);
        assert_eq!(borrowed.to_vec(), codes);
        let owned = DeclaredLanguages::new(codes.to_vec())?;
        assert_eq!(owned.as_ref(), borrowed);
        assert_eq!(borrowed.to_owned(), owned);
        assert_eq!(
            serde_json::to_value(borrowed)?,
            serde_json::json!(["eng", "spa", "eng"])
        );
        assert_eq!(
            serde_json::to_value(&owned)?,
            serde_json::to_value(borrowed)?
        );
        let mut extended = owned;
        extended.extend([LanguageCode::new("fra")?]);
        assert_eq!(extended.as_ref().primary(), borrowed.primary());
        assert_eq!(
            serde_json::to_value(extended)?,
            serde_json::json!(["eng", "spa", "eng", "fra"])
        );
        Ok(())
    }

    /// Guards: A one-element recovery declaration retains an invalid imported code.
    /// Kind: wire
    /// Not a type: Nonempty owned and borrowed declarations carry cardinality while individual code
    ///   validity remains a separate proof. The JSON empty language string proves that cardinality
    ///   admission alone cannot claim code validity.
    /// State: none
    /// Concurrency: none
    #[test]
    fn declaration_cardinality_does_not_replace_individual_code_validation()
    -> Result<(), Box<dyn std::error::Error>> {
        let empty_code: LanguageCode = serde_json::from_str("\"\"")?;
        let declaration = DeclaredLanguages::new(vec![empty_code])?;
        assert_eq!(declaration.as_ref().primary().as_str(), "");
        Ok(())
    }
}
