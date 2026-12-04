#![deny(clippy::wildcard_enum_match_arm)]

//! Core [`Word`] model and related helper types.
//!
//! This module defines the canonical typed representation of one parsed CHAT
//! word token, including structured content and optional marker fields.
//!
//! # CHAT Format References
//!
//! - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
//! - [Special Form Markers](https://talkbank.org/0info/manuals/CHAT.html#SpecialForm_Marker)
//! - [Compounds](https://talkbank.org/0info/manuals/CHAT.html#Compounds)
//! - [Clitics](https://talkbank.org/0info/manuals/CHAT.html#Clitics)
//! - [Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching)
//! - [Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking)

use crate::model::WriteChat;
use serde::Deserialize;
use talkbank_derive::{SemanticEq, SpanShift};

use super::body::WordBody;
use super::category::{PrefixCategory, TextWriting, WordCategory};
use super::content::{WordContent, WordText};
use super::form::FormType;
use super::language::{LanguageSlotRefusal, WordLanguageMarker};
use super::pos_tag::WordPosTag;
use super::spelling::{SpellingConflict, WordSpelling};
use super::suffix::WordSuffix;
use super::untranscribed::UntranscribedStatus;
use super::word_contents::{GlueFreeContents, WordContents, WrittenWordRefusal};
use super::written_body::WrittenWordBody;
use crate::model::Bullet;

/// A word in a CHAT transcript with optional markers and internal structure.
///
/// Words are the fundamental units of CHAT transcripts. They can be simple dictionary
/// forms, compounds, cliticizations, or include special markers indicating dialectal
/// variations, child-invented forms, and other linguistic phenomena.
///
/// # CHAT Format Examples
///
/// ```text
/// dog                 Simple word
/// ice+cream          Compound (legacy format)
/// gonna              Cliticization (going to)
/// sit(ting)          Shortening (incomplete word)
/// gumma@c            Child-invented form (@c marker)
/// younz@d            Dialect form (@d marker)
/// istenem@s:hu       Second language (@s:code marker)
/// bana:nas           Lengthened syllable (: marker)
/// ```
///
/// # Special Markers
///
/// - **Form markers** (`@b`, `@c`, `@d`, etc.) - See [`FormType`]
/// - **Language markers** (`@s`, `@s:code`) - See [`WordLanguageMarker`]
/// - **Category prefixes** (`&`, `&-`, etc.) - See [`WordCategory`]
/// - **Untranscribed status** - See [`UntranscribedStatus`]
///
/// # References
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
/// - [Special Form Markers](https://talkbank.org/0info/manuals/CHAT.html#SpecialForm_Marker)
/// - [Compounds](https://talkbank.org/0info/manuals/CHAT.html#Compounds)
/// - [Shortenings](https://talkbank.org/0info/manuals/CHAT.html#Shortenings)
/// - [Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching)
/// - [Media Linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking)
///
/// # Alignment
///
/// Words participate in tier alignment with %mor, %pho, and other dependent
/// tiers. **Do not hand-roll the walk or the filter.** Use
/// [`walk_words`](crate::alignment::helpers::walk_words) to visit them and
/// [`TierWord::admit`](crate::alignment::helpers::TierWord::admit) to decide
/// which ones a given tier domain aligns against.
///
/// Deciding which words align splits into two questions, and only one of them
/// is easy to guess. WHICH CATEGORIES count is a short list a careful reader
/// will reproduce. WHICH PARTS OF THE TREE you visit is spread across a dozen
/// content variants, differs by tier domain, and a `match` arm you forget to
/// write compiles cleanly and drops a whole subtree in silence.
///
/// A downstream implementation that guessed the category list correctly and
/// hand-rolled the traversal shipped three bugs it had not diagnosed: words
/// inside `‹…›` phonological groups vanished from its token stream, `[e]`
/// -excluded material was counted so valid utterances reported false
/// mismatches, and every CA separator was counted although only tag, vocative
/// and comma carry `%mor` items. Its own tests passed throughout, because on
/// flat utterances the two implementations agree.
#[derive(Clone, Debug, PartialEq, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "super::word_wire::WordWire")]
pub struct Word {
    /// Source location (byte offsets in original input).
    #[serde(skip, default = "crate::Location::unlocated")]
    pub location: crate::Location,

    /// Unique identifier for tier alignment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word_id: Option<smol_str::SmolStr>,

    /// Authored body, its prefix, and derived lexical evidence.
    body: WordBody,

    /// Part-of-speech tag ($adj, $n, $v, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_of_speech: Option<WordPosTag>,

    /// Inline timing bullet parsed directly from %wor tier.
    ///
    /// When a %wor word has an inline bullet (e.g., `word •start_end•`), this field
    /// preserves the parsed bullet as a first-class entity with its span and timing data.
    ///
    /// A consumer timing a main tier in memory sets this field before
    /// `MainTier::generate_wor_tier`. Set on a word, it is that word's time.
    /// Set on a main-tier `xxx`, `yyy` or `www`, it is the time of that
    /// untranscribed stretch and is generated as the stretch's own `%wor`
    /// item, never as a word's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_bullet: Option<Bullet>,
}

// Keep the common word layout bounded on 64-bit builds. The inline body
// makes a change to leaf storage a cost paid by every word.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<Word>() <= 34 * std::mem::size_of::<usize>());

impl Word {
    /// Builds a plain word from nonempty lexical text. Both surface spelling
    /// and cleaned text are derived from the resulting structure.
    ///
    /// Use [`WordText::new`] for dynamic text or convert
    /// [`crate::non_empty_literal!`] output to `WordText`. This constructs a
    /// plain lexical leaf, not parsed CHAT syntax. Deserialized recovery
    /// payloads still require validation.
    ///
    /// ```compile_fail,E0308
    /// let word = talkbank_model::Word::new(talkbank_model::Location::Unlocated, "");
    /// ```
    pub fn new(location: impl Into<crate::Location>, text: WordText) -> Self {
        Self::from_spelling(location.into(), WordSpelling::plain(text), None)
    }

    /// Construct from explicit structured content. Surface spelling and cleaned
    /// text are derived from this single owner; no temporary lexical text is
    /// needed. This does not certify CHAT validity or require spoken material.
    ///
    /// # Errors
    /// [`WrittenWordRefusal`] as [`Self::from_marked_content`] refuses it.
    pub fn from_content(
        location: impl Into<crate::Location>,
        content: WordContents,
    ) -> Result<Self, WrittenWordRefusal> {
        Self::from_marked_content(location, content, None, None)
    }

    /// Construct a word from its complete typed parts.
    ///
    /// An authored `@u` folds the written body into opaque phonetic material.
    /// General builders can supply any model leaf and spelling admission
    /// checks those leaves against the marker. Parser producers can use
    /// [`Self::from_written_body`] with their already admitted pieces.
    ///
    /// # Errors
    /// [`WrittenWordRefusal`] when, as a word of `category` writes it, the
    /// leaves read back as another word: an unindexed overlap point directly
    /// followed by text beginning with a digit the grammar would read as the
    /// point's index, or a CA omission whose leaves are not one parenthesized
    /// shortening body.
    pub fn from_marked_content(
        location: impl Into<crate::Location>,
        content: WordContents,
        category: Option<WordCategory>,
        suffix: Option<WordSuffix>,
    ) -> Result<Self, WrittenWordRefusal> {
        WrittenWordRefusal::find(&content, TextWriting::of(category.as_ref()))?;
        Ok(Self::from_spelling(
            location.into(),
            WordSpelling::authored(content, suffix),
            category,
        ))
    }

    /// [`Self::from_marked_content`] for leaves no written form can glue
    /// together, which therefore needs no refusal.
    pub(crate) fn from_glue_free(
        location: impl Into<crate::Location>,
        content: GlueFreeContents,
        category: Option<WordCategory>,
        suffix: Option<WordSuffix>,
    ) -> Self {
        Self::from_spelling(
            location.into(),
            WordSpelling::authored(content.into_contents(), suffix),
            category,
        )
    }

    /// Construct from written pieces admitted by a producer. The pieces have
    /// no opaque phonetic leaf until the authored suffix selects that form.
    ///
    /// The category is one a prefix spells ([`PrefixCategory`]), never a CA
    /// omission, so the pieces are written as they were appended and the
    /// builder's checks are the whole admission.
    pub fn from_written_body(
        location: impl Into<crate::Location>,
        body: WrittenWordBody,
        category: Option<PrefixCategory>,
        suffix: Option<WordSuffix>,
    ) -> Self {
        Self::from_spelling(
            location.into(),
            WordSpelling::written(body, suffix),
            category.map(WordCategory::from),
        )
    }

    /// A word read from JSON, admitted as [`Self::from_marked_content`]
    /// admits one, with the category beside its content.
    pub(super) fn from_decoded_parts(
        location: crate::Location,
        content: WordContents,
        category: Option<WordCategory>,
        suffix: Option<WordSuffix>,
    ) -> Result<Self, WrittenWordRefusal> {
        WrittenWordRefusal::find(&content, TextWriting::of(category.as_ref()))?;
        Ok(Self::from_spelling(
            location,
            WordSpelling::decoded(content, suffix),
            category,
        ))
    }

    fn from_spelling(
        location: crate::Location,
        spelling: WordSpelling,
        category: Option<WordCategory>,
    ) -> Self {
        Self {
            location,
            word_id: None,
            body: WordBody::new(spelling, category),
            part_of_speech: None,
            inline_bullet: None,
        }
    }

    /// Derives the current CHAT spelling from typed structure.
    /// Original source spelling belongs to the source-bound parser, not the word.
    pub fn raw_text(&self) -> String {
        self.to_chat()
    }

    /// Returns the typed elements that make up this word.
    pub fn content(&self) -> &[WordContent] {
        self.body.content()
    }

    /// The CA overlap points inside this word (`butt⌈er⌉`), in content
    /// order, lent for setting their indices: the overlap query's typed
    /// writer is the caller. Unlike [`Self::replace_content`], which
    /// re-admits a whole spelling, this changes nothing but the points.
    pub(crate) fn overlap_points_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut crate::model::OverlapPoint> {
        self.body.overlap_points_mut()
    }

    /// This word's elements as an owned, admitted [`WordContents`], for
    /// building another word with the same spelling.
    #[must_use]
    pub fn contents(&self) -> WordContents {
        self.body.contents()
    }

    /// Returns cleaned lexical text suitable for downstream NLP.
    ///
    /// The first access joins lexical contributions and classifies marker
    /// spelling. Text inside CA segment-repetition delimiters (`↫…↫`)
    /// remains in the typed body and is skipped in the cleaned projection.
    pub fn cleaned_text(&self) -> &str {
        self.body.cleaned().text()
    }

    /// Share the exact storage selected by cleaned-text projection.
    pub(crate) fn shared_cleaned_text(&self) -> smol_str::SmolStr {
        self.body.cleaned().shared_storage()
    }

    /// The authored category prefix, if present.
    #[must_use]
    pub const fn category(&self) -> Option<&WordCategory> {
        self.body.category()
    }

    /// The single authored form or language marker, if present.
    #[must_use]
    pub const fn suffix(&self) -> Option<&WordSuffix> {
        self.body.suffix()
    }

    /// What this word's letters represent, independent of tier policy.
    #[must_use]
    pub const fn material(&self) -> crate::model::WordMaterial {
        self.authored_role().material()
    }

    /// The role admitted with this body's written leaves and prefix.
    #[must_use]
    pub const fn authored_role(&self) -> &super::AuthoredWordRole {
        self.body.role()
    }

    /// Marker evidence in the cleaned spelling, including on recovered or
    /// prefixed material. Tier admission decides what the body can contribute.
    pub fn untranscribed(&self) -> Option<UntranscribedStatus> {
        self.marker_spelling().recognized()
    }

    /// Inspect the spelling evidence used by marker validation.
    pub(crate) fn marker_spelling(&self) -> super::MarkerSpelling {
        self.body.cleaned().marker_spelling()
    }

    /// Borrow the observed nonempty projection.
    pub(crate) fn nonempty_cleaned_text(&self) -> Option<crate::model::NonEmptyStr<'_>> {
        self.body.cleaned().admitted_text()
    }

    /// Borrow projected text after the untranscribed-marker policy.
    /// The word's lexical reading (see `CleanedSpelling::lexical_reading`),
    /// for the comparison key.
    pub(super) fn lexical_reading(
        &self,
    ) -> Result<crate::model::NonEmptyStr<'_>, super::NoLexicalKey> {
        self.body.cleaned().lexical_reading()
    }

    pub(crate) fn lexical_cleaned_text(&self) -> Option<crate::model::NonEmptyStr<'_>> {
        self.body.cleaned().lexical_text()
    }

    /// Sets an optional stable identifier used by alignment/metadata pipelines.
    ///
    /// This ID is treated as auxiliary metadata and does not participate in text rendering.
    #[must_use]
    pub fn with_word_id(mut self, id: impl Into<smol_str::SmolStr>) -> Self {
        self.word_id = Some(id.into());
        self
    }

    /// Replaces structured internal word content.
    ///
    /// Invalidates cached lexical text. Surface spelling is always derived
    /// from the current structure and needs no separate update.
    ///
    /// # Errors
    /// [`WrittenWordRefusal`] as [`Self::replace_content`] refuses it.
    pub fn with_content(mut self, content: WordContents) -> Result<Self, WrittenWordRefusal> {
        self.replace_content(content)?;
        Ok(self)
    }

    /// Replace complete typed content and invalidate derived lexical text.
    ///
    /// Build the replacement before calling this method; the word never
    /// exposes an intermediate empty content sequence during a rewrite.
    ///
    /// # Errors
    /// [`WrittenWordRefusal`] when, as this word's category writes it, the
    /// content would read back as another word (see
    /// [`Self::from_marked_content`]). A CA omission word's own leaves
    /// ([`Self::contents`]) are admitted back into a CA omission word, never
    /// into a word that writes them bare.
    pub fn replace_content(&mut self, content: WordContents) -> Result<(), WrittenWordRefusal> {
        WrittenWordRefusal::find(&content, TextWriting::of(self.category()))?;
        self.body.replace(content);
        Ok(())
    }

    /// Remove an existing word-level language marker during a tier rewrite.
    pub(crate) fn clear_language_marker(&mut self) {
        self.body.clear_language_marker();
    }

    /// Whether this word can take a word-level language marker: a phonetic
    /// form has no language slot, and a form marker (`@b`, `@c`, ...)
    /// occupies the one suffix slot a language marker would need.
    ///
    /// # Errors
    /// The [`LanguageSlotRefusal`] that keeps a marker off this word.
    pub const fn language_slot(&self) -> Result<(), LanguageSlotRefusal> {
        self.body.language_slot()
    }

    /// Write the word-level language marker `mark` stands for (or remove
    /// the marker, when it stands for none).
    ///
    /// THE ONE WRITER of a word's language for transforms. It takes a
    /// [`WordLanguageMark`](crate::model::WordLanguageMark), made only from
    /// the declaration the word is read under, so the marker written is
    /// the smallest one that resolves to the language decided.
    ///
    /// # Errors
    /// [`LanguageSlotRefusal`] when the word cannot take a marker
    /// ([`Self::language_slot`]); nothing is changed.
    pub fn write_language(
        &mut self,
        mark: &crate::model::WordLanguageMark,
    ) -> Result<(), LanguageSlotRefusal> {
        self.body.write_language_marker(mark.marker())
    }

    pub(super) fn normalize_structured_ca_omission(&mut self) {
        self.body.normalize_ca_omission();
    }

    /// The phonetic leaf when spelling admission read this word as a phonetic
    /// form (`tʃɛ:@u`), the decision its authored role is derived from.
    pub(crate) const fn phonetic_leaf(&self) -> Option<&WordContent> {
        self.body.phonetic_leaf()
    }

    pub(super) const fn spelling_conflict(&self) -> Option<SpellingConflict> {
        self.body.conflict()
    }

    /// Borrow a form marker from the single suffix slot.
    pub fn form_type(&self) -> Option<&FormType> {
        self.suffix().and_then(WordSuffix::form_type)
    }

    /// Borrow a language marker from the single suffix slot.
    pub fn language_marker(&self) -> Option<&WordLanguageMarker> {
        self.suffix().and_then(WordSuffix::language_marker)
    }

    /// Mutate only an existing language payload, preserving suffix exclusivity.
    pub fn language_marker_mut(&mut self) -> Option<&mut WordLanguageMarker> {
        self.body.language_marker_mut()
    }

    /// Sets an optional part-of-speech tag (`$...`).
    ///
    /// The admitted payload preserves transcript spelling without imposing a vocabulary.
    #[must_use]
    pub fn with_part_of_speech(mut self, pos: WordPosTag) -> Self {
        self.part_of_speech = Some(pos);
        self
    }

    /// Sets an inline timing bullet parsed from `%wor`.
    ///
    /// Inline bullets are timing metadata only; lexical text continues to come from `content`.
    #[must_use]
    pub const fn with_inline_bullet(mut self, bullet: Bullet) -> Self {
        self.inline_bullet = Some(bullet);
        self
    }

    /// Inspect lexical contributions without losing the original typed leaves.
    ///
    /// This view preserves compound and clitic boundaries
    /// and distinguishes repeated sounds from spoken lexical text. It does not
    /// parse raw spelling or infer morphology such as an apostrophe suffix.
    pub fn lexical_parts(&self) -> super::WordLexicalParts<'_> {
        super::WordLexicalParts::new(self.content())
    }

    /// Replace the content with leaves no written form glues together (a
    /// `%wor` display spelling, a redaction's letters): no refusal is
    /// possible, whatever this word's category.
    pub fn replace_glue_free(&mut self, content: GlueFreeContents) {
        self.body.replace(content.into_contents());
    }

    /// Replaces content with one plain-text segment.
    ///
    /// The verb for rewriting a word's whole text (capitalizing a pronoun,
    /// substituting an ASR word): one text leaf is glue-free, and inside a CA
    /// omission's parentheses it is the whole body, so this has no refusal,
    /// and a caller's one refusal is [`crate::model::WordTextRefusal`], from
    /// admitting the new text with [`WordText::new`]. The same content given
    /// to [`Self::replace_content`] returns a [`WrittenWordRefusal`] that
    /// cannot occur.
    ///
    /// Like [`Self::new`], accepts the typed lexical payload
    /// rather than constructing it unchecked from a raw string. Phonetic
    /// forms retain their interpretation and derive their `@u` marker.
    /// JSON recovery payloads still require validation.
    ///
    /// ```compile_fail,E0308
    /// fn replace(word: &mut talkbank_model::Word) {
    ///     word.replace_simple_text("");
    /// }
    /// ```
    pub fn replace_simple_text(&mut self, text: WordText) {
        // One leaf has nothing before it to be read as part of.
        self.replace_glue_free(GlueFreeContents::single(WordContent::Text(text)));
    }

    /// This word's first leaf, lent for replacing, when that leaf is text
    /// (`hello`, `ice+cream`, `butt⌈er`); `None` when the word begins with
    /// anything else (a shortening, a CA mark, a stress mark, an overlap
    /// point) or its body is a phonetic form. The [`LeadingText`] is the
    /// proof that the word starts with text, so replacing it cannot fail.
    pub fn leading_text_mut(&mut self) -> Option<LeadingText<'_>> {
        let Some(WordContent::Text(current)) = self.content().first() else {
            return None;
        };
        let current = current.clone();
        Some(LeadingText {
            word: self,
            current,
        })
    }

    /// Serializes this word to an owned CHAT string.
    ///
    /// This is a convenience wrapper over [`WriteChat`] for callers that need
    /// an owned value instead of writing into an existing buffer.
    pub fn to_chat(&self) -> String {
        crate::model::ChatString::render(|w| self.write_chat(w))
    }
}

/// A word whose first leaf is text, lent by [`Word::leading_text_mut`]:
/// the edit that changes that leaf and keeps every other leaf, such as
/// giving a split utterance's first word its capital (`so` to `So` in
/// `so+what`).
///
/// [`Self::replace`] has no refusal. A [`WordText`] already holds only
/// word-segment characters and never begins with the omission prefix `0`
/// (that is [`WordText::new`]'s one admission, which it shares with
/// [`Word::replace_simple_text`]), and putting one text leaf where another
/// was cannot break any rule of the written form:
///
/// - an index digit after an unindexed overlap point
///   ([`super::IndexDigitAfterPoint`]) needs a point before the text, and
///   the first leaf has nothing before it;
/// - adjacent leaves of one run ([`super::AdjacentRunLeaves`]): the leaf
///   after it was not text, since the word's leaves already held one leaf
///   per run, and the replacement is text as the old leaf was;
/// - a CA omission's parenthesized span ([`super::CaOmissionNotOneSpan`])
///   runs from the first text leaf to the last, and both stay where they
///   were.
pub struct LeadingText<'word> {
    word: &'word mut Word,
    /// The text the first leaf holds now.
    current: WordText,
}

impl LeadingText<'_> {
    /// The text the word begins with.
    #[must_use]
    pub const fn text(&self) -> &WordText {
        &self.current
    }

    /// Replace the first leaf's text with `text`, keeping every other leaf,
    /// the category and the suffix. The word's derived spelling and cleaned
    /// text are recomputed from the new leaves.
    pub fn replace(self, text: WordText) {
        let rest = self.word.contents().0.into_iter().skip(1);
        let contents = WordContents(
            std::iter::once(WordContent::Text(text))
                .chain(rest)
                .collect(),
        );
        self.word.body.replace(contents);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Word JSON rejects a simultaneous form and language suffix.
    /// Kind: wire
    /// Not a type: `WordSuffix` has disjoint form/language states, admitted lexical fields and
    ///   private content mutation that withdraws its cleaned-text cache. Outside JSON can express a
    ///   contradiction that the closed suffix enum forbids after admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn word_suffix_wire_refuses_conflicting_form_and_language()
    -> Result<(), Box<dyn std::error::Error>> {
        let word = Word::new(crate::Location::Unlocated, WordText::new("word")?);
        let mut wire = serde_json::to_value(word)?;
        wire["form_type"] = serde_json::json!("b");
        wire["lang"] = serde_json::json!({ "type": "explicit", "code": "eng" });
        assert!(serde_json::from_value::<Word>(wire).is_err());
        Ok(())
    }

    /// Guards: A wire word with mismatched phonetic leaves and marker retains both fields and
    ///   reports E212 after deserialization.
    /// Kind: wire
    /// Not a type: Admitted spelling variants bind the phonetic leaf and marker. External JSON
    ///   can still disagree in either direction, so validation must see the submitted leaves.
    /// State: none
    /// Concurrency: none
    #[test]
    fn word_wire_retains_phonetic_spelling_conflicts() -> Result<(), serde_json::Error> {
        use crate::validation::Validate;

        let cases = [
            (
                r#"{"content":[{"type":"phonetic","content":"tʃɛ:"}]}"#,
                "A phonetic word leaf requires an @u suffix",
            ),
            (
                r#"{"content":[{"type":"text","content":"tʃɛ"}],"form_type":"u"}"#,
                "An @u word must contain one opaque phonetic leaf",
            ),
        ];
        for (input, message) in cases {
            let wire: serde_json::Value = serde_json::from_str(input)?;
            let word: Word = serde_json::from_str(input)?;
            let written = serde_json::to_value(&word)?;
            assert_eq!(written["content"], wire["content"]);
            assert_eq!(written["form_type"], wire["form_type"]);

            let errors = crate::ErrorCollector::new();
            word.validate(&crate::validation::ValidationContext::default(), &errors);
            let format_errors: Vec<_> = errors
                .into_vec()
                .into_iter()
                .filter(|error| error.code == crate::ErrorCode::InvalidWordFormat)
                .map(|error| error.message)
                .collect();
            assert_eq!(format_errors, [message]);
        }
        Ok(())
    }

    /// Guards: A present but empty phonetic JSON leaf retains its wire shape and reports E251.
    /// Kind: wire
    /// Not a type: The successful phonetic spelling carries nonempty text. Actual incoming JSON
    ///   can still supply an empty phonetic leaf with @u. It must enter recovery without losing
    ///   the distinction between a present empty leaf and a missing leaf.
    /// State: none, local wire bytes, model and diagnostics.
    /// Concurrency: none, all inputs and outputs are owned by this case.
    #[test]
    fn empty_phonetic_wire_leaf_retains_shape_and_recovers_role() -> Result<(), serde_json::Error> {
        use crate::model::{AuthoredWordRole, WordRecoveryKind};
        use crate::validation::Validate;

        let wire: serde_json::Value = serde_json::from_str(
            r#"{"content":[{"type":"phonetic","content":""}],"form_type":"u"}"#,
        )?;
        let word: Word = serde_json::from_value(wire.clone())?;
        assert!(
            matches!(word.authored_role(), AuthoredWordRole::Recovery(role)
            if role.kind() == WordRecoveryKind::EmptyPhonetic)
        );
        let written = serde_json::to_value(&word)?;
        assert_eq!(written["content"], wire["content"]);
        assert_eq!(written["form_type"], wire["form_type"]);

        let errors = crate::ErrorCollector::new();
        word.validate(&crate::validation::ValidationContext::default(), &errors);
        let diagnostics = errors.into_vec();
        assert!(
            diagnostics
                .iter()
                .any(|error| error.code == crate::ErrorCode::EmptyWordContentText)
        );
        assert!(
            !diagnostics
                .iter()
                .any(|error| error.code == crate::ErrorCode::InvalidWordFormat)
        );
        Ok(())
    }

    /// Guards: Undeclared form payloads retain their spelling and one invalid-form finding through
    ///   JSON.
    /// Kind: wire
    /// Not a type: `WordSuffix` has disjoint form/language states, admitted lexical fields and
    ///   private content mutation that withdraws its cleaned-text cache. Recovery import preserves
    ///   actual malformed bytes for contextual validation.
    /// State: none
    /// Concurrency: none
    #[test]
    fn word_suffix_recovery_invalidity_survives_json() -> Result<(), Box<dyn std::error::Error>> {
        use crate::validation::Validate;
        for payload in ["zz", "c@d", "c@s:spa", "@c"] {
            let word = Word::from_marked_content(
                crate::Location::Unlocated,
                WordContents::single(WordContent::Text(WordText::new("word")?)),
                None,
                Some(WordSuffix::Form(FormType::Undeclared(payload.to_owned()))),
            )?;
            let wire = serde_json::to_value(word)?;
            let readback: Word = serde_json::from_value(wire)?;
            let errors = crate::ErrorCollector::new();
            readback.validate(&crate::validation::ValidationContext::default(), &errors);
            let diagnostics = errors.into_vec();
            let form_errors: Vec<_> = diagnostics
                .iter()
                .filter(|error| error.code == crate::ErrorCode::InvalidFormType)
                .collect();
            assert_eq!(form_errors.len(), 1, "{payload}: {diagnostics:?}");
            assert!(form_errors[0].message.contains(payload));
        }
        Ok(())
    }

    /// Guards: Word JSON rejects POS text containing whitespace, suffix syntax, digits or
    ///   non-ASCII.
    /// Kind: wire
    /// Not a type: `WordSuffix` has disjoint form/language states, admitted lexical fields and
    ///   private content mutation that withdraws its cleaned-text cache. The outside string must be
    ///   judged by its lexical admission edge.
    /// State: none
    /// Concurrency: none
    #[test]
    fn word_json_refuses_pos_payloads_that_change_chat_structure()
    -> Result<(), Box<dyn std::error::Error>> {
        let word = Word::new(
            crate::Location::Unlocated,
            WordText::new("hello").map_err(|error| format!("word: {error:?}"))?,
        );
        let original =
            serde_json::to_value(word).map_err(|error| format!("word JSON: {error:?}"))?;
        for payload in ["", "n v", "n\tv", "n\n@End", "n$adj", "n@f", "n1", "名"] {
            let mut wire = original.clone();
            wire["part_of_speech"] = serde_json::json!(payload);
            assert!(
                serde_json::from_value::<Word>(wire).is_err(),
                "accepted POS payload {payload:?}"
            );
        }
        Ok(())
    }

    /// Guards: The shared replacement edge withdraws the warm spelling and marker evidence.
    ///   Replacing a phonetic word still writes the retained phonetic suffix.
    /// Kind: contract
    /// Not a type: Borrowing prevents use of the old view after mutation. The private replacement
    ///   edge still has to supply the renewed lexical value from the new spelling. The phonetic
    ///   observation also crosses the CHAT writer.
    /// State: none
    /// Concurrency: none
    #[test]
    fn content_replacement_paths_invalidate_cleaned_text() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut edited = Word::new(
            crate::Location::Unlocated,
            crate::WordText::from(crate::word_text!("old")),
        );
        assert_eq!(edited.cleaned_text(), "old");
        edited.replace_content(WordContents::single(WordContent::Text(WordText::from(
            crate::word_text!("whole"),
        ))))?;
        assert_eq!(edited.cleaned_text(), "whole");

        edited.replace_simple_text(WordText::from(crate::word_text!("XXX")));
        assert_eq!(edited.cleaned_text(), "XXX");
        assert_eq!(
            edited.untranscribed(),
            Some(UntranscribedStatus::Unintelligible)
        );
        edited.replace_simple_text(WordText::from(crate::word_text!("ordinary")));
        assert_eq!(edited.untranscribed(), None);

        let mut phonetic = Word::from_marked_content(
            crate::Location::Unlocated,
            WordContents::single(WordContent::Text(WordText::from(crate::word_text!("tʃɛ")))),
            None,
            Some(WordSuffix::Form(FormType::U)),
        )?;
        assert_eq!(phonetic.cleaned_text(), "tʃɛ");
        phonetic.replace_simple_text(WordText::from(crate::word_text!("ŋa")));
        assert_eq!(phonetic.cleaned_text(), "ŋa");
        assert_eq!(phonetic.to_chat(), "ŋa@u");
        Ok(())
    }

    /// Guards: Replacing a CA omission's leading text keeps it inside the one pair of parentheses
    ///   the omission is written in, and keeps a mark beside them, so the CA-omission span rule
    ///   cannot be broken by this edit; a word that begins with a mark offers no such edit.
    /// Kind: contract
    /// Not a type: `LeadingText` is offered only for a word that begins with text, and the span
    ///   rule is held by the word's constructors; that the edit keeps the first and last text
    ///   leaves in place is what this checks on the written form.
    /// State: none
    /// Concurrency: none
    #[test]
    fn leading_text_replacement_keeps_a_ca_omission_in_its_parentheses()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut omission = Word::from_marked_content(
            crate::Location::Unlocated,
            WordContents::new([
                WordContent::Text(WordText::from(crate::word_text!("all"))),
                crate::model::Join::Linkage.unlocated_item(),
                WordContent::Text(WordText::from(crate::word_text!("right"))),
                WordContent::Lengthening(super::super::WordLengthening::new(
                    crate::Location::Unlocated,
                )),
            ])?,
            Some(WordCategory::CAOmission),
            None,
        )?;
        assert_eq!(omission.to_chat(), "(all_right):");
        let leading = omission
            .leading_text_mut()
            .ok_or("a CA omission that begins with text")?;
        assert_eq!(&**leading.text(), "all");
        leading.replace(WordText::from(crate::word_text!("All")));
        assert_eq!(omission.to_chat(), "(All_right):");

        let mut marked = Word::from_marked_content(
            crate::Location::Unlocated,
            WordContents::new([
                WordContent::Lengthening(super::super::WordLengthening::new(
                    crate::Location::Unlocated,
                )),
                WordContent::Text(WordText::from(crate::word_text!("ah"))),
            ])?,
            None,
            None,
        )?;
        assert!(marked.leading_text_mut().is_none());
        Ok(())
    }
}
