//! Admission of the current file's language declaration, without a stale cache.

use super::ChatFile;
use crate::model::header::RelabelOutcome;
use crate::model::{Header, LanguageCode, Relabel};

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

    /// The declaration under `relabel`, by the one rule for ordered code
    /// lists ([`Relabel`]): a target already declared merges with the source
    /// at the EARLIER of the two positions, so `sun, swe, fin` relabelled
    /// `sun` to `fin` is `fin, swe` and the primary language stays the same
    /// language under its right name. The primary position always survives.
    /// An absent source leaves the declaration as written, including any
    /// repeated target.
    fn relabelled(&self, relabel: &Relabel) -> Option<Self> {
        if !self.as_ref().contains(relabel.source()) {
            return None;
        }
        let (primary, mut merge) = relabel.merge_after(&self.primary);
        Some(Self {
            primary: primary.clone(),
            additional: self
                .additional
                .iter()
                .filter_map(|code| merge.next(code))
                .cloned()
                .collect(),
        })
    }
}

/// One relabel planned on a file's own declaration, before and after.
///
/// Made only by [`ChatFile::plan_relabel`], and written by
/// [`ChatFile::write_relabel`], so the `@Languages` a caller decides by is the
/// one written, and the `@ID` fields move with it by the same rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelabelPlan {
    relabel: Relabel,
    before: DeclaredLanguages,
    replacement: Option<DeclaredLanguages>,
}

impl RelabelPlan {
    /// The relabel.
    #[must_use]
    pub const fn relabel(&self) -> &Relabel {
        &self.relabel
    }

    /// The declaration as the file has it.
    #[must_use]
    pub fn before(&self) -> DeclaredLanguagesRef<'_> {
        self.before.as_ref()
    }

    /// The declaration as the relabel leaves it.
    #[must_use]
    pub fn after(&self) -> DeclaredLanguagesRef<'_> {
        self.replacement.as_ref().unwrap_or(&self.before).as_ref()
    }

    /// Whether the declaration names the source, so writing changes it.
    #[must_use]
    pub const fn moves_declaration(&self) -> bool {
        self.replacement.is_some()
    }
}

/// What [`ChatFile::write_relabel`] changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelabelledHeaders {
    /// `@Languages` headers rewritten: 0 or 1.
    pub declarations: usize,
    /// `@ID` headers whose language field was rewritten.
    pub id_languages: usize,
}

impl<'a> DeclaredLanguagesRef<'a> {
    /// Borrow a list whose type already proves it nonempty: total, so a
    /// caller holding one never handles an emptiness refusal it cannot get.
    #[must_use]
    pub fn from_non_empty(codes: &'a crate::model::NonEmptyVec<LanguageCode>) -> Self {
        Self {
            primary: codes.first(),
            additional: codes.rest(),
        }
    }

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

    /// Evidence that `code` is declared here, split by what a precode for it
    /// does.
    ///
    /// THE ONE place a code's role in the declaration is decided: the
    /// primary language is [`DeclaredLanguage::InForce`] (the language of an
    /// utterance without a precode), the secondary (what a bare `@s` from the
    /// primary switches to) and every further language are
    /// [`DeclaredLanguage::Switch`]. `None` is an undeclared code. A caller
    /// matches the variant once and hands the proof it holds to a writer
    /// that takes exactly that proof, so no writer asks the role again.
    #[must_use]
    pub fn member(self, code: &LanguageCode) -> Option<DeclaredLanguage<'a>> {
        if self.primary == code {
            return Some(DeclaredLanguage::InForce(InForceLanguage {
                declaration: self,
                code: self.primary,
            }));
        }
        let at = self
            .additional
            .iter()
            .position(|declared| declared == code)?;
        let place = match at {
            0 => SwitchPlace::Secondary,
            _ => SwitchPlace::Further,
        };
        Some(DeclaredLanguage::Switch(SwitchLanguage {
            declaration: self,
            code: &self.additional[at],
            place,
        }))
    }

    /// The smallest word-level marker that puts a word in `target` inside
    /// an utterance whose language is `utterance` (a member of this
    /// declaration): [`DeclaredLanguage::word_mark_in`] for a declared
    /// code, and `@s:code` for an undeclared one, which a word-level
    /// explicit marker may name without a declaration.
    #[must_use]
    pub fn word_mark_for(
        self,
        target: &LanguageCode,
        utterance: DeclaredLanguage<'a>,
    ) -> WordLanguageMark {
        match self.member(target) {
            Some(target) => target.word_mark_in(utterance),
            None => WordLanguageMark::explicit(target.clone()),
        }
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

/// A code's role in the ordered declaration, for a report.
///
/// A writer never decides by this: it takes the proof
/// [`DeclaredLanguagesRef::member`] splits a role into
/// ([`InForceLanguage`] or [`SwitchLanguage`]). Serializes as `primary`,
/// `secondary` or `further`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclaredRole {
    /// The first code: the language in force without a precode.
    Primary,
    /// The second code: what a bare `@s` switches to from the primary.
    Secondary,
    /// Any later code: declared, but no bare `@s` reaches it or leaves it.
    Further,
}

/// Proof that a language is declared, split by what a whole-utterance
/// precode for it does.
///
/// Only [`DeclaredLanguagesRef::member`] makes one, so a holder cannot name an
/// undeclared code or guess a role. Writers of an utterance language take
/// one of the two proofs rather than a bare code, which is what keeps them
/// from writing an undeclared precode (E755) or one naming the language in
/// force (W780).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredLanguage<'a> {
    /// The primary language: already in force without a precode.
    InForce(InForceLanguage<'a>),
    /// A secondary or further language: a precode for it switches.
    Switch(SwitchLanguage<'a>),
}

/// Proof that a code is the primary language of a declaration: the one an
/// utterance without a precode is in. Made only by
/// [`DeclaredLanguagesRef::member`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InForceLanguage<'a> {
    declaration: DeclaredLanguagesRef<'a>,
    code: &'a LanguageCode,
}

/// Proof that a code is declared but is not the primary, so a whole-utterance
/// precode for it switches languages. Made only by
/// [`DeclaredLanguagesRef::member`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchLanguage<'a> {
    declaration: DeclaredLanguagesRef<'a>,
    code: &'a LanguageCode,
    place: SwitchPlace,
}

/// Where a switch language stands after the primary. Private: the public
/// reading is [`SwitchLanguage::role`], which cannot be `Primary`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwitchPlace {
    /// The second code.
    Secondary,
    /// A later code.
    Further,
}

impl<'a> InForceLanguage<'a> {
    /// The primary code.
    #[must_use]
    pub const fn code(self) -> &'a LanguageCode {
        self.code
    }
}

impl<'a> SwitchLanguage<'a> {
    pub(crate) const fn declaration(self) -> DeclaredLanguagesRef<'a> {
        self.declaration
    }

    /// The declared code.
    #[must_use]
    pub const fn code(self) -> &'a LanguageCode {
        self.code
    }

    /// Its role: secondary or further, never primary.
    #[must_use]
    pub const fn role(self) -> DeclaredRole {
        match self.place {
            SwitchPlace::Secondary => DeclaredRole::Secondary,
            SwitchPlace::Further => DeclaredRole::Further,
        }
    }
}

impl<'a> DeclaredLanguage<'a> {
    /// The declared code.
    #[must_use]
    pub const fn code(self) -> &'a LanguageCode {
        match self {
            Self::InForce(language) => language.code,
            Self::Switch(language) => language.code,
        }
    }

    /// The code's role in the declaration.
    #[must_use]
    pub const fn role(self) -> DeclaredRole {
        match self {
            Self::InForce(_) => DeclaredRole::Primary,
            Self::Switch(language) => language.role(),
        }
    }

    /// Whether a whole-utterance precode for this language would switch, or
    /// repeat the language already in force.
    #[must_use]
    pub(crate) const fn precode_effect(self) -> crate::model::PrecodeEffect {
        match self {
            Self::InForce(_) => crate::model::PrecodeEffect::Repeats,
            Self::Switch(_) => crate::model::PrecodeEffect::Switches,
        }
    }

    /// Make this language the primary, reporting the declaration that gives.
    ///
    /// The repair for a declaration listed in the wrong order: `ita, deu`
    /// where the utterances without a precode are German. This code takes
    /// first place, the former primary takes second (so a bare `@s` from the
    /// new primary switches to it), and every other code keeps its relative
    /// order after them: `ita, eng, deu` promoting `deu` gives `deu, ita, eng`.
    /// The proof decides the outcome, so an undeclared code cannot get here.
    #[must_use]
    pub fn promote(self) -> Promotion {
        match self {
            Self::InForce(_) => Promotion::AlreadyPrimary,
            Self::Switch(language) => {
                let declaration = language.declaration;
                // `language.code` borrows the very entry `member` found, so
                // identity, not equality, removes exactly that one even if a
                // code repeats.
                let rest = declaration
                    .additional()
                    .iter()
                    .filter(|code| !std::ptr::eq(*code, language.code))
                    .cloned();
                Promotion::Promoted(PromotedLanguages {
                    primary: language.code.clone(),
                    additional: crate::model::NonEmptyVec::new(declaration.primary().clone(), rest),
                })
            }
        }
    }

    /// What a bare `@s` switches to from this language: the secondary from
    /// the primary, the primary from the secondary, nothing from a further
    /// language (which needs an explicit code) or from a primary declared
    /// alone.
    #[must_use]
    pub fn shortcut_alternate(self) -> Option<&'a LanguageCode> {
        match self {
            Self::InForce(language) => language.declaration.additional().first(),
            Self::Switch(SwitchLanguage {
                declaration,
                place: SwitchPlace::Secondary,
                ..
            }) => Some(declaration.primary()),
            Self::Switch(SwitchLanguage {
                place: SwitchPlace::Further,
                ..
            }) => None,
        }
    }

    /// The smallest word-level marker that puts a word in this language,
    /// inside an utterance whose language is `utterance` (its precode's, or
    /// the primary): none when the two are the same language, a bare `@s`
    /// when this is the utterance language's shortcut alternate
    /// ([`Self::shortcut_alternate`]), `@s:code` otherwise.
    ///
    /// Both proofs come from [`DeclaredLanguagesRef::member`] of the one
    /// declaration the word is read under, so the marker cannot disagree
    /// with how the model resolves it.
    #[must_use]
    pub fn word_mark_in(self, utterance: Self) -> WordLanguageMark {
        let target = self.code();
        let mark = match (utterance.code() == target, utterance.shortcut_alternate()) {
            (true, _) => WordMark::Unmarked,
            (false, Some(alternate)) if alternate == target => WordMark::Shortcut,
            (false, Some(_) | None) => WordMark::Explicit(target.clone()),
        };
        WordLanguageMark(mark)
    }
}

/// The word-level language marker a writer puts on one word: none, a bare
/// `@s`, or `@s:code`.
///
/// The smallest marker for a decided language is made only by
/// [`DeclaredLanguage::word_mark_in`] and
/// [`DeclaredLanguagesRef::word_mark_for`], from the declaration the word is
/// read under; [`Self::explicit`] makes `@s:code`, which names its language
/// outright under any declaration. A mark is written only by
/// [`crate::model::LanguageSlot::write_language`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordLanguageMark(WordMark);

/// The three markers, private so a caller names one only through the
/// constructors above: a role proof, or an explicit code.
#[derive(Debug, Clone, PartialEq, Eq)]
enum WordMark {
    /// The utterance's own language: no marker.
    Unmarked,
    /// The utterance language's shortcut alternate: a bare `@s`.
    Shortcut,
    /// Any other language: `@s:code`.
    Explicit(LanguageCode),
}

impl WordLanguageMark {
    /// `@s:code`: the word is in `code`, whatever the utterance's language
    /// and the declaration. A word-level explicit marker may name a code
    /// the declaration does not list, so this needs no role proof; it is
    /// not always the smallest marker (see
    /// [`DeclaredLanguagesRef::word_mark_for`]).
    #[must_use]
    pub const fn explicit(code: LanguageCode) -> Self {
        Self(WordMark::Explicit(code))
    }

    /// The marker as the model stores it in a word's suffix slot; `None`
    /// is no marker.
    #[must_use]
    pub fn marker(&self) -> Option<crate::model::WordLanguageMarker> {
        match &self.0 {
            WordMark::Unmarked => None,
            WordMark::Shortcut => Some(crate::model::WordLanguageMarker::Shortcut),
            WordMark::Explicit(code) => {
                Some(crate::model::WordLanguageMarker::Explicit(code.clone()))
            }
        }
    }
}

/// For a person: the marker as CHAT writes it, or `no marker`.
impl std::fmt::Display for WordLanguageMark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.marker() {
            None => f.write_str("no marker"),
            Some(marker) => crate::model::WriteChat::write_chat(&marker, f),
        }
    }
}

/// What [`DeclaredLanguage::promote`] gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Promotion {
    /// The language was already primary; the declaration is unchanged.
    AlreadyPrimary,
    /// The declaration with the language promoted.
    Promoted(PromotedLanguages),
}

/// A declaration whose primary was just promoted, so it always has a
/// secondary: the former primary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotedLanguages {
    primary: LanguageCode,
    additional: crate::model::NonEmptyVec<LanguageCode>,
}

impl PromotedLanguages {
    /// The language that was primary before, now declared second.
    #[must_use]
    pub fn former_primary(&self) -> &LanguageCode {
        self.additional.first()
    }

    /// Borrow the promoted declaration.
    #[must_use]
    pub fn as_ref(&self) -> DeclaredLanguagesRef<'_> {
        DeclaredLanguagesRef {
            primary: &self.primary,
            additional: self.additional.as_slice(),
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

    /// Plan `relabel` on this file's declaration, changing nothing, so a
    /// caller can decide by the declaration as it will be before it writes.
    ///
    /// # Errors
    /// The file has no single usable `@Languages` declaration.
    pub fn plan_relabel(&self, relabel: Relabel) -> Result<RelabelPlan, LanguageDeclarationError> {
        let before = self.language_declaration()?.to_owned();
        let replacement = before.relabelled(&relabel);
        Ok(RelabelPlan {
            relabel,
            before,
            replacement,
        })
    }

    /// Write `plan`: `@Languages` as the plan leaves it, when it named the
    /// source, and every `@ID` language field relabelled by the same rule,
    /// so no participant is left declared in a language the file no longer
    /// names (E519).
    ///
    /// # Errors
    /// The file has no structured `@Languages` header to write.
    pub fn write_relabel(
        &mut self,
        plan: &RelabelPlan,
    ) -> Result<RelabelledHeaders, LanguageDeclarationError> {
        let declarations = match &plan.replacement {
            Some(replacement) => {
                self.replace_language_declaration(replacement.as_ref())?;
                1
            }
            None => 0,
        };
        let mut id_languages = 0;
        for line in self.lines_mut() {
            if let crate::model::Line::Header(header) = line
                && let Header::ID(id) = header.header_mut()
                && matches!(id.language.relabel(plan.relabel()), RelabelOutcome::Applied)
            {
                id_languages += 1;
            }
        }
        Ok(RelabelledHeaders {
            declarations,
            id_languages,
        })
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

    /// Guards: Relabelling merges a code already declared at the EARLIER of the two positions,
    ///   so the primary (and every role before the merge point) keeps its language; a
    ///   list that does not name the source retains all positions, even if it repeats the
    ///   target. The copied declaration and the in-place ID field preserve the same order.
    /// Kind: policy
    /// Not a type: The merge cursor preserves a single target in both writers. The concrete
    ///   positions of source and target decide which position survives, including the participant's
    ///   first language and the transcript's bare `@s` alternate.
    /// State: none
    /// Concurrency: none
    #[test]
    fn relabel_merges_at_the_earlier_position() -> Result<(), Box<dyn std::error::Error>> {
        use crate::model::{IdLanguages, LanguageCodes};

        let codes = |list: &[&str]| -> Result<DeclaredLanguages, Box<dyn std::error::Error>> {
            let parsed = list
                .iter()
                .map(|code| LanguageCode::new(*code))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(DeclaredLanguages::new(parsed)?)
        };
        let id_field = |declaration: &DeclaredLanguages| {
            IdLanguages::from(LanguageCodes::new(declaration.iter().cloned().collect()))
        };
        let (sun, fin) = (LanguageCode::new("sun")?, LanguageCode::new("fin")?);
        let relabel = Relabel::new(sun, fin)?;
        for (before, after) in [
            // The primary is relabelled into a later code: it keeps first place.
            (&["sun", "swe", "fin"][..], &["fin", "swe"][..]),
            // Relabelled into the primary: the later entry is the duplicate.
            (&["fin", "swe", "sun", "fin"][..], &["fin", "swe"][..]),
            // Two additional codes: the earlier place survives.
            (&["swe", "sun", "fin"][..], &["swe", "fin"][..]),
            (&["swe", "fin", "sun"][..], &["swe", "fin"][..]),
            // Not yet declared: replaced in place.
            (&["swe", "sun"][..], &["swe", "fin"][..]),
        ] {
            let declared = codes(before)?;
            let expected = codes(after)?;
            let mut id = id_field(&declared);
            assert_eq!(
                declared.relabelled(&relabel).as_ref(),
                Some(&expected),
                "{before:?}"
            );
            assert!(matches!(id.relabel(&relabel), RelabelOutcome::Applied));
            assert!(id.codes().iter().eq(expected.iter()), "{before:?}");
        }
        let absent_source = codes(&["fin", "swe", "fin"])?;
        let mut id = id_field(&absent_source);
        assert_eq!(absent_source.relabelled(&relabel), None);
        assert!(matches!(id.relabel(&relabel), RelabelOutcome::SourceAbsent));
        assert!(id.codes().iter().eq(absent_source.iter()));
        Ok(())
    }

    /// Guards: Promotion puts the chosen code first, the former primary second
    ///   and keeps every other code's relative order, the repair for a declaration
    ///   listed in the wrong order; the primary itself promotes to `AlreadyPrimary`.
    /// Kind: policy
    /// Not a type: The resulting order is a computed permutation of concrete codes
    ///   (two and three entries here); the role proof decides whether there is a
    ///   promotion, but which code lands where is data.
    /// State: none
    /// Concurrency: none
    #[test]
    fn promote_reorders_former_primary_second() -> Result<(), Box<dyn std::error::Error>> {
        let parse = |list: &[&str]| -> Result<Vec<LanguageCode>, Box<dyn std::error::Error>> {
            Ok(list
                .iter()
                .map(|code| LanguageCode::new(*code))
                .collect::<Result<Vec<_>, _>>()?)
        };
        let (ita, deu) = (LanguageCode::new("ita")?, LanguageCode::new("deu")?);
        for (before, after) in [
            (&["ita", "deu"][..], &["deu", "ita"][..]),
            (&["ita", "eng", "deu"][..], &["deu", "ita", "eng"][..]),
            (&["ita", "deu", "eng"][..], &["deu", "ita", "eng"][..]),
        ] {
            let codes = parse(before)?;
            let declared = DeclaredLanguagesRef::new(&codes)?;
            let Some(member) = declared.member(&deu) else {
                return Err(format!("deu declared in {before:?}").into());
            };
            let Promotion::Promoted(promoted) = member.promote() else {
                return Err(format!("deu not primary in {before:?}").into());
            };
            assert_eq!(promoted.former_primary(), &ita, "{before:?}");
            assert_eq!(promoted.as_ref().to_vec(), parse(after)?, "{before:?}");
        }
        let codes = parse(&["deu", "ita"])?;
        let declared = DeclaredLanguagesRef::new(&codes)?;
        assert_eq!(
            declared.member(&deu).map(DeclaredLanguage::promote),
            Some(Promotion::AlreadyPrimary)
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
