//! Shared tier content structure used by both main tiers and %wor tiers.
//!
//! This module defines the shared payload shape used by utterance-like tiers:
//! main tiers (`*SPEAKER:`) and `%wor` timing tiers.
//!
//! Both tier types share the same structure:
//! - Optional linkers (discourse markers)
//! - Optional language code
//! - Content (words, events, pauses, groups, etc.)
//! - The ending: no terminator, or a terminator with its postcodes
//! - Optional bullet (media timestamp)
//!
//! CHAT reference anchors:
//! - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
//! - [Dependent tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)
//! - [Word tier](https://talkbank.org/0info/manuals/CHAT.html#Word_Tier)

use super::{
    BulletState, ContentNesting, ContentStructure, LanguageCode, LeafContent, LeafRef, Linker,
    Postcode, Terminator, UtteranceContent, WriteChat,
};
use crate::validation::{Validate, ValidationContext};
use crate::{ErrorCode, ErrorSink, ParseError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::{ControlFlow, Deref};
use talkbank_derive::{SemanticEq, SpanShift};

/// One media bullet of a main tier, with the role its position gives it.
///
/// Yielded by [`TierContent::try_for_each_media_bullet`] in document order:
/// every [`Self::Internal`] bullet, then the [`Self::Terminal`] one. The role
/// is a closed pair, so a consumer that treats the two positions differently
/// matches it rather than comparing a position against the terminal slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MainTierBullet<'a> {
    /// A bullet inside the tier's content, at any depth.
    Internal(&'a BulletState),
    /// The bullet after the terminator and postcodes.
    Terminal(&'a BulletState),
}

impl<'a> MainTierBullet<'a> {
    /// The bullet, parsed or rejected, whichever position holds it.
    #[must_use]
    pub const fn state(self) -> &'a BulletState {
        match self {
            Self::Internal(state) | Self::Terminal(state) => state,
        }
    }
}

/// Shared utterance-like content structure.
///
/// Used by:
/// - `MainTier` (with speaker field)
/// - `WorTier` (without speaker field)
///
/// This structure contains all the components of an utterance except the speaker code.
///
/// # References
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
/// - [Word tier](https://talkbank.org/0info/manuals/CHAT.html#Word_Tier)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(deny_unknown_fields)]
pub struct TierContent {
    /// Discourse linkers at the start of the tier (for example `++`, `+<`, `+^`).
    #[serde(skip_serializing_if = "TierLinkers::is_empty", default)]
    pub linkers: TierLinkers,

    /// Optional utterance-scoped language precode (`[- code]`), with its
    /// source location.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub language_code: Option<LanguagePrecode>,

    /// Ordered tier content items (words, groups, events, pauses, etc.).
    pub content: TierContentItems,

    /// The utterance ending: no terminator, or a terminator with the
    /// postcodes written after it. A postcode cannot exist without one, so
    /// the two are one value rather than independent fields.
    #[serde(skip_serializing_if = "TierEnding::is_unterminated", default)]
    pub ending: TierEnding,

    /// Optional terminal media bullet (`start_end`) after postcodes.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub bullet: Option<BulletState>,

    /// Source location of the content region (after the colon). Skipped in
    /// JSON output; programmatic content is unlocated.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    pub location: crate::Location,
}

/// The ending of an utterance-like tier.
///
/// A postcode is defined as following the terminator (CLAN CHECK error 75),
/// so the two are one value: either nothing was written, or a terminator was,
/// with the postcodes after it. A postcode with no terminator has no
/// representation here, and every route into the model (both parsers, the
/// builders, JSON read) goes through this type.
///
/// The terminal media bullet is not part of the ending: it is a separate slot
/// on [`TierContent`], and an unterminated tier may still carry one.
///
/// # Reference
///
/// - [Terminators](https://talkbank.org/0info/manuals/CHAT.html#Terminators)
/// - [Postcodes](https://talkbank.org/0info/manuals/CHAT.html#Postcodes)
#[derive(
    Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum TierEnding {
    /// No terminator was written.
    #[default]
    Unterminated,
    /// A terminator, with the postcodes that follow it.
    Terminated(TerminatedEnding),
}

/// A written terminator and the postcodes after it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
pub struct TerminatedEnding {
    terminator: Terminator,
    #[serde(skip_serializing_if = "TierPostcodes::is_empty", default)]
    postcodes: TierPostcodes,
}

impl TierEnding {
    /// No terminator.
    #[must_use]
    pub const fn unterminated() -> Self {
        Self::Unterminated
    }

    /// A terminator with no postcodes yet.
    #[must_use]
    pub fn terminated(terminator: Terminator) -> Self {
        Self::Terminated(TerminatedEnding {
            terminator,
            postcodes: TierPostcodes::new(Vec::new()),
        })
    }

    /// A terminator with the postcodes written after it.
    ///
    /// Takes the terminator by value, so it cannot build the invalid
    /// postcode-only ending.
    #[must_use]
    pub fn terminated_with(terminator: Terminator, postcodes: Vec<Postcode>) -> Self {
        Self::Terminated(TerminatedEnding {
            terminator,
            postcodes: postcodes.into(),
        })
    }

    /// Whether no terminator was written.
    #[must_use]
    pub const fn is_unterminated(&self) -> bool {
        matches!(self, Self::Unterminated)
    }

    /// The terminator, if one was written.
    #[must_use]
    pub const fn terminator(&self) -> Option<&Terminator> {
        match self {
            Self::Unterminated => None,
            Self::Terminated(ending) => Some(&ending.terminator),
        }
    }

    /// The postcodes, in written order (empty when unterminated).
    #[must_use]
    pub fn postcodes(&self) -> &[Postcode] {
        match self {
            Self::Unterminated => &[],
            Self::Terminated(ending) => ending.postcodes.as_slice(),
        }
    }

    /// The postcodes for element mutation, when a terminator was written.
    pub fn postcodes_mut(&mut self) -> Option<&mut TierPostcodes> {
        match self {
            Self::Unterminated => None,
            Self::Terminated(ending) => Some(ending.postcodes_mut()),
        }
    }

    /// End this tier as `later` ends: `later`'s terminator, then this
    /// ending's postcodes, then `later`'s. For a tier whose content continues
    /// into another's (a retrace joined to its successor). Taking a
    /// terminated `later` makes it total: every postcode on either side is
    /// kept, under a terminator.
    pub fn conclude_with(&mut self, later: TerminatedEnding) {
        let (terminator, later_postcodes) = later.into_parts();
        match self {
            Self::Unterminated => {
                *self = Self::Terminated(TerminatedEnding {
                    terminator,
                    postcodes: later_postcodes,
                });
            }
            Self::Terminated(ending) => {
                ending.terminator = terminator;
                for postcode in later_postcodes {
                    ending.postcodes.push(postcode);
                }
            }
        }
    }

    /// Replace the terminator, keeping any postcodes already gathered.
    #[must_use]
    pub fn with_terminator(self, terminator: Terminator) -> Self {
        match self {
            Self::Unterminated => Self::terminated(terminator),
            Self::Terminated(mut ending) => {
                ending.terminator = terminator;
                Self::Terminated(ending)
            }
        }
    }
}

impl TerminatedEnding {
    /// The written terminator.
    #[must_use]
    pub const fn terminator(&self) -> &Terminator {
        &self.terminator
    }

    /// The postcodes after it.
    #[must_use]
    pub const fn postcodes(&self) -> &TierPostcodes {
        &self.postcodes
    }

    /// The postcodes for element mutation.
    pub fn postcodes_mut(&mut self) -> &mut TierPostcodes {
        &mut self.postcodes
    }

    /// Split into the terminator and its postcodes.
    #[must_use]
    pub fn into_parts(self) -> (Terminator, TierPostcodes) {
        (self.terminator, self.postcodes)
    }
}

impl From<TerminatedEnding> for TierEnding {
    fn from(ending: TerminatedEnding) -> Self {
        Self::Terminated(ending)
    }
}

impl From<Terminator> for TierEnding {
    fn from(terminator: Terminator) -> Self {
        Self::terminated(terminator)
    }
}

impl From<Option<Terminator>> for TierEnding {
    /// The absent case is an unterminated ending, so a caller holding the old
    /// optional terminator keeps its meaning and can have no postcodes.
    fn from(terminator: Option<Terminator>) -> Self {
        terminator.map_or(Self::Unterminated, Self::terminated)
    }
}

impl crate::validation::Validate for TierEnding {
    /// The postcodes' own recovery is invalid independently of the terminator.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        if let Self::Terminated(ending) = self {
            ending.postcodes.validate(context, errors);
        }
    }
}

/// The `[- code]` utterance-language precode: a real leading source token
/// whose classification is a shared [`LanguageCode`] (also used by the
/// `@Languages` and `@ID` headers, where a position is meaningless), so the
/// POSITION lives here, beside it.
///
/// `location` covers the token from its
/// opening `[`. Serializes as the bare code, so the wire format is unchanged.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct LanguagePrecode {
    /// The language the utterance is in.
    pub code: LanguageCode,
    /// Where the precode token sits; unlocated when built programmatically.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    pub location: crate::Location,
}

/// How [`TierContent::set_utterance_language`] expressed an utterance's
/// language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UtteranceLanguageWrite {
    /// The language switches away from the one in force: the tier carries
    /// `[- code]`.
    Precode,
    /// The language is already in force: the tier carries no precode.
    InForce,
}

/// What [`TierContent::reexpress_utterance_language`] did with a precode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrecodeReexpression {
    /// The utterance has no precode; nothing to re-express.
    Absent,
    /// The precode still switches languages and was written again.
    Kept,
    /// The precode now names the language in force and was removed.
    Removed,
    /// The precode names a code the declaration does not hold; left as is.
    Undeclared,
}

impl LanguagePrecode {
    /// A precode for `code` at `location`.
    pub fn new(location: impl Into<crate::Location>, code: LanguageCode) -> Self {
        Self {
            code,
            location: location.into(),
        }
    }
}
impl TierContent {
    /// Builds tier content with required body items and empty optional components.
    pub fn new(location: impl Into<crate::Location>, content: Vec<UtteranceContent>) -> Self {
        Self {
            linkers: TierLinkers::new(Vec::new()),
            language_code: None,
            content: content.into(),
            ending: TierEnding::Unterminated,
            bullet: None,
            location: location.into(),
        }
    }

    /// Builds tier content with all fields explicitly provided.
    ///
    /// The ending is already an admitted value, so the caller cannot hand
    /// over a postcode with no terminator: it was built by one of
    /// [`TierEnding`]'s transitions, each of which keeps them together.
    pub fn with_all(
        location: impl Into<crate::Location>,
        linkers: Vec<Linker>,
        language_code: Option<LanguagePrecode>,
        content: Vec<UtteranceContent>,
        ending: TierEnding,
        bullet: Option<BulletState>,
    ) -> Self {
        Self {
            linkers: linkers.into(),
            language_code,
            content: content.into(),
            ending,
            bullet,
            location: location.into(),
        }
    }

    /// Replaces linker list.
    #[must_use]
    pub fn with_linkers(mut self, linkers: Vec<Linker>) -> Self {
        self.linkers = linkers.into();
        self
    }

    /// Sets the utterance-scoped language precode (`[- code]`).
    #[must_use]
    pub fn with_language_code(mut self, precode: LanguagePrecode) -> Self {
        self.language_code = Some(precode);
        self
    }

    /// Put the whole utterance in a declared language.
    ///
    /// THE ONE WRITER of an utterance language for transforms. It takes a
    /// [`DeclaredLanguage`](crate::model::DeclaredLanguage), the proof that the
    /// code is declared, split by its role, so it cannot write an undeclared
    /// precode (E755). A caller that already holds one side of the split
    /// calls that side's writer directly ([`Self::write_switch_language`],
    /// [`Self::write_in_force_language`]) and gets no outcome to re-check.
    pub fn set_utterance_language(
        &mut self,
        language: crate::model::DeclaredLanguage<'_>,
    ) -> UtteranceLanguageWrite {
        match language {
            crate::model::DeclaredLanguage::InForce(language) => {
                self.write_in_force_language(language);
                UtteranceLanguageWrite::InForce
            }
            crate::model::DeclaredLanguage::Switch(language) => {
                self.write_switch_language(language);
                UtteranceLanguageWrite::Precode
            }
        }
    }

    /// Put the whole utterance in a language other than the one in force:
    /// the tier carries `[- code]`, keeping the old precode's location.
    pub fn write_switch_language(&mut self, language: crate::model::SwitchLanguage<'_>) {
        let location = self
            .language_code
            .as_ref()
            .map_or(crate::Location::Unlocated, |precode| precode.location);
        self.language_code = Some(LanguagePrecode::new(location, language.code().clone()));
    }

    /// Put the whole utterance in the language already in force: it needs
    /// no precode, so any precode is removed rather than written as one W780
    /// warns about. The proof is what makes the removal lossless: the utterance
    /// is in that language without it.
    pub fn write_in_force_language(&mut self, _language: crate::model::InForceLanguage<'_>) {
        self.language_code = None;
    }

    /// Re-express this utterance's precode under a changed declaration.
    ///
    /// For a transform that reorders or relabels `@Languages`: the precode's
    /// language is unchanged, but whether it still needs writing is decided
    /// again through [`Self::set_utterance_language`], so a precode now naming
    /// the primary language is removed rather than left for W780.
    pub fn reexpress_utterance_language(
        &mut self,
        declaration: crate::model::DeclaredLanguagesRef<'_>,
    ) -> PrecodeReexpression {
        let Some(precode) = &self.language_code else {
            return PrecodeReexpression::Absent;
        };
        let Some(language) = declaration.member(&precode.code) else {
            return PrecodeReexpression::Undeclared;
        };
        match self.set_utterance_language(language) {
            UtteranceLanguageWrite::Precode => PrecodeReexpression::Kept,
            UtteranceLanguageWrite::InForce => PrecodeReexpression::Removed,
        }
    }

    /// Sets terminator token, keeping any postcodes already gathered.
    #[must_use]
    pub fn with_terminator(mut self, terminator: Terminator) -> Self {
        self.ending = self.ending.with_terminator(terminator);
        self
    }

    /// Sets terminal bullet marker.
    #[must_use]
    pub fn with_bullet(mut self, bullet: impl Into<BulletState>) -> Self {
        self.bullet = Some(bullet.into());
        self
    }

    /// Visit content nodes in written order with their nesting. A break
    /// carries the visitor's result out across all remaining content.
    /// The separate terminal bullet belongs to the tier, outside this walk.
    pub fn try_walk_structure<'a, B>(
        &'a self,
        mut visit: impl FnMut(ContentStructure<'a>, ContentNesting) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        for item in &self.content {
            item.structure().try_walk(&mut visit)?;
        }
        ControlFlow::Continue(())
    }

    /// Whether any occupied main-tier bullet position contains rejected source.
    #[must_use]
    pub fn has_unparsed_bullets(&self) -> bool {
        let found = self.try_for_each_media_bullet(|bullet| match bullet.state() {
            BulletState::Unparsed { .. } => ControlFlow::Break(()),
            BulletState::Parsed(_) => ControlFlow::Continue(()),
        });
        found.is_break()
    }

    /// Visit every media bullet of the tier, in document order, with its
    /// role: each internal bullet, then the terminal one.
    ///
    /// The one definition of "the tier's media bullets". The structural walk
    /// ([`Self::try_walk_structure`]) enters every container at any depth,
    /// including groups, quotations and retraces. The terminal bullet (after
    /// the terminator and postcodes) comes last. Rejected bullets are
    /// visited too ([`BulletState::Unparsed`]); whether one matters is the
    /// caller's question.
    ///
    /// The interval rule (E362), the media-timing search,
    /// [`Self::first_written_media_bullet`] and [`Self::has_unparsed_bullets`]
    /// all use this sequence.
    ///
    /// Not the same scope as the bullet an utterance is TIMED by
    /// ([`crate::model::Utterance::selected_media_bullet`]): that selection
    /// reads only internal bullets directly in the tier's top-level content.
    ///
    /// Closure-driven rather than an `Iterator`, deliberately: it reuses the
    /// content walk itself instead of a second traversal of the tree, so its
    /// scope is that walk's by construction.
    pub fn try_for_each_media_bullet<'a, B>(
        &'a self,
        mut visit: impl FnMut(MainTierBullet<'a>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        self.try_walk_structure(|structure, _| {
            if let ContentStructure::Leaf(LeafRef {
                content: LeafContent::InternalBullet(state),
                ..
            }) = structure
            {
                visit(MainTierBullet::Internal(state))
            } else {
                ControlFlow::Continue(())
            }
        })?;
        match &self.bullet {
            Some(state) => visit(MainTierBullet::Terminal(state)),
            None => ControlFlow::Continue(()),
        }
    }

    /// [`Self::try_for_each_media_bullet`] for a visitor that never stops.
    pub fn for_each_media_bullet<'a>(&'a self, mut visit: impl FnMut(MainTierBullet<'a>)) {
        let ControlFlow::Continue(()) = self.try_for_each_media_bullet(|bullet| {
            visit(bullet);
            ControlFlow::<std::convert::Infallible>::Continue(())
        });
    }

    /// The first written main-tier bullet in source order, at any depth.
    ///
    /// An unreadable first bullet still occupies that position. Consumers
    /// adapting the written tier can read its state without scanning the
    /// source text again. Utterance timing has its own priority rule in
    /// [`Utterance::selected_media_position`](crate::model::Utterance::selected_media_position).
    #[must_use]
    pub fn first_written_media_bullet(&self) -> Option<MainTierBullet<'_>> {
        match self.try_for_each_media_bullet(ControlFlow::Break) {
            ControlFlow::Break(first) => Some(first),
            ControlFlow::Continue(()) => None,
        }
    }

    /// Move at most one trailing internal bullet to an unoccupied terminal slot.
    ///
    /// A terminator fixes the content boundary: bullets preceding it remain
    /// internal. Without a terminator, the final content bullet can represent
    /// the terminal marker. Earlier bullets retain their independent scopes.
    /// Call after installing any grammar-routed terminal bullet; an occupied
    /// slot is never replaced and no content is removed in that case.
    pub fn extract_terminal_bullet(&mut self) {
        if !self.ending.is_unterminated() || self.bullet.is_some() {
            return;
        }
        self.bullet = self.content.take_trailing_bullet();
    }

    /// Writes only the payload region (everything after tier prefix).
    ///
    /// This writes: linkers, `language_code`, content, terminator, postcodes, bullet
    /// The caller is responsible for writing the prefix (*SPEAKER:\t or %wor:\t)
    pub(crate) fn write_tier_content<W: crate::model::ChatWriter>(
        &self,
        w: &mut W,
    ) -> Result<(), W::Error> {
        // Write linkers if present (after tab, before content)
        for (i, linker) in self.linkers.iter().enumerate() {
            if i > 0 {
                w.write_char(' ')?;
            }
            linker.write_chat(w)?;
        }

        // Write language code if present (after linkers, before content)
        if let Some(ref lang_code) = self.language_code {
            if !self.linkers.is_empty() {
                w.write_char(' ')?;
            }
            w.write_str("[- ")?;
            lang_code.code.write_chat(w)?;
            w.write_char(']')?;
        }

        // Write content
        for (i, item) in self.content.iter().enumerate() {
            // Add space before item, EXCEPT:
            // - First item (when i==0 and no linkers/language_code)
            //
            // NOTE: Overlap markers at content level are ALWAYS standalone and serialized
            // with canonical spacing: space AFTER opening, space BEFORE closing.
            // Word-internal overlaps are handled inside Word serialization (no extra spaces).
            // The model is spacing-agnostic, so we normalize to canonical form here.
            let needs_space = i > 0 || !self.linkers.is_empty() || self.language_code.is_some();

            if needs_space {
                w.write_char(' ')?;
            }
            item.write_chat(w)?;
        }

        // Write the terminator and its postcodes, if any
        if let TierEnding::Terminated(ending) = &self.ending {
            // Add space before terminator if there's content, linkers, or language code
            if !self.content.is_empty() || !self.linkers.is_empty() || self.language_code.is_some()
            {
                w.write_char(' ')?;
            }
            ending.terminator.write_chat(w)?;
            for postcode in &ending.postcodes {
                w.write_char(' ')?;
                postcode.write_chat(w)?;
            }
        }

        // Write bullet if present (terminal timing marker)
        if let Some(ref bullet) = self.bullet {
            w.write_char(' ')?;
            bullet.write_chat(w)?;
        }

        Ok(())
    }

    /// Render the tier content portion (everything after the tier prefix) to a String.
    ///
    /// Preconditions:
    /// - `self` satisfies the `TierContent` invariants (well-formed linkers, content, and markers).
    ///
    /// Postconditions:
    /// - Returns the canonical CHAT serialization of this tier content without a prefix.
    ///
    /// Invariants:
    /// - Does not mutate `self`.
    ///
    /// Complexity:
    /// - Time: O(n) in the number of content items and annotations.
    /// - Space: O(n) for the output string.
    #[must_use]
    pub fn to_content_string(&self) -> String {
        crate::model::ChatString::render(|w| self.write_tier_content(w))
    }
}

#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift, Default,
)]
#[serde(transparent)]
#[schemars(transparent)]
/// Collection of linkers at the start of a tier.
///
/// # Reference
///
/// - [Utterance linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers)
pub struct TierLinkers(Vec<Linker>);

crate::collection_newtype_ops!(TierLinkers, Linker);

impl TierLinkers {
    /// Appends one item.
    pub fn push(&mut self, item: Linker) {
        self.0.push(item);
    }

    /// Wraps linker values while preserving caller-provided order.
    #[must_use]
    pub const fn new(linkers: Vec<Linker>) -> Self {
        Self(linkers)
    }

    /// Returns `true` if this contains no items.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for TierLinkers {
    type Target = Vec<Linker>;

    /// Borrows the underlying linker vector.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<Linker>> for TierLinkers {
    /// Wraps a linker vector without additional allocation.
    fn from(linkers: Vec<Linker>) -> Self {
        Self(linkers)
    }
}

impl<'a> IntoIterator for &'a TierLinkers {
    type Item = &'a Linker;
    type IntoIter = std::slice::Iter<'a, Linker>;

    /// Iterates immutably over linker entries.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut TierLinkers {
    type Item = &'a mut Linker;
    type IntoIter = std::slice::IterMut<'a, Linker>;

    /// Iterates mutably over linker entries.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

impl IntoIterator for TierLinkers {
    type Item = Linker;
    type IntoIter = std::vec::IntoIter<Linker>;

    /// Consumes the wrapper and yields owned linker entries.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl crate::validation::Validate for TierLinkers {
    /// Linker-level constraints are enforced by higher-level tier validation.
    fn validate(
        &self,
        _context: &crate::validation::ValidationContext,
        _errors: &impl crate::ErrorSink,
    ) {
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(transparent)]
#[schemars(transparent)]
/// Collection of utterance content items within a tier.
///
/// # References
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
/// - [Annotations](https://talkbank.org/0info/manuals/CHAT.html#Annotations)
pub struct TierContentItems(Vec<UtteranceContent>);

crate::collection_newtype_ops!(TierContentItems, UtteranceContent);

impl TierContentItems {
    /// Moves every item of `other` onto the end of this list.
    ///
    /// Takes `Self` rather than `Vec<_>` so the operation stays in domain
    /// types. A NAMED length-changing operation; see [`Self::pop`].
    pub fn append(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    /// Removes and returns the last item.
    ///
    /// A NAMED length-changing operation, which is the point: with `DerefMut`
    /// gone, shortening happens at sites the type can see. It does NOT follow
    /// that an invariant is enforceable here yet, and an earlier version of
    /// this comment overclaimed that it was: a future invariant COULD be enforced here, but note that none is enforced
    /// today and this is not yet the only door: `From<Vec<_>>` still
    /// constructs one of these from an arbitrary list in a single call. See
    /// the note on `collection_newtype_ops!` in `model/macros.rs`.
    pub fn pop(&mut self) -> Option<UtteranceContent> {
        self.0.pop()
    }

    /// Transfer one owned bullet, restoring a non-bullet tail unchanged.
    /// No independent peek can become detached from the value being removed.
    fn take_trailing_bullet(&mut self) -> Option<BulletState> {
        match self.0.pop() {
            Some(UtteranceContent::InternalBullet(bullet)) => Some(bullet),
            Some(other) => {
                self.0.push(other);
                None
            }
            None => None,
        }
    }

    /// Wraps utterance content items in their on-tier order.
    #[must_use]
    pub const fn new(content: Vec<UtteranceContent>) -> Self {
        Self(content)
    }

    /// Returns `true` if this contains no items.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for TierContentItems {
    type Target = Vec<UtteranceContent>;

    /// Borrows the underlying utterance-content vector.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<UtteranceContent>> for TierContentItems {
    /// Wraps content items without copying.
    fn from(content: Vec<UtteranceContent>) -> Self {
        Self(content)
    }
}

impl<'a> IntoIterator for &'a TierContentItems {
    type Item = &'a UtteranceContent;
    type IntoIter = std::slice::Iter<'a, UtteranceContent>;

    /// Iterates immutably over content items.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut TierContentItems {
    type Item = &'a mut UtteranceContent;
    type IntoIter = std::slice::IterMut<'a, UtteranceContent>;

    /// Iterates mutably over content items.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

impl IntoIterator for TierContentItems {
    type Item = UtteranceContent;
    type IntoIter = std::vec::IntoIter<UtteranceContent>;

    /// Consumes the wrapper and yields owned content items.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Validate for TierContentItems {
    /// Enforces minimum-content invariants before deeper item-level validation.
    fn validate(&self, context: &ValidationContext, errors: &impl ErrorSink) {
        let location = context.field_location;

        if self.0.is_empty() {
            // E306: no content after the speaker. Same code as the
            // "only separators" branch below. A parse-recovered main tier is
            // exempt: recovery empties the content list even when the source
            // line plainly has content, and "utterance is empty" on such a
            // line sends the reader hunting for a defect that does not exist
            // (in real transcripts, most spurious E306s had this shape).
            if let crate::validation::MainTierParse::Recovered = context.main_tier_parse {
                return;
            }
            errors.report(
                ParseError::at_location(
                    ErrorCode::EmptyUtterance,
                    location,
                    "Utterance is empty (no content after speaker)",
                )
                .with_suggestion("Add at least one word or content element to the utterance"),
            );
            return;
        }

        let has_meaningful_content = self
            .0
            .iter()
            .any(|item| !matches!(item, UtteranceContent::Separator(_)));

        if !has_meaningful_content {
            // Same exemption as the `is_empty()` branch above, for the same
            // reason: recovery can leave only authored separators after other
            // content was rejected. Their presence does not prove the source
            // contained no meaningful content. MISSING separator tokens are
            // not model values and must not be used to reach this branch.
            if let crate::validation::MainTierParse::Recovered = context.main_tier_parse {
                return;
            }
            errors.report(
                ParseError::at_location(
                    ErrorCode::EmptyUtterance,
                    location,
                    "Utterance has no meaningful content (only separators)",
                )
                .with_suggestion("Add at least one word or content element to the utterance"),
            );

            errors.report(
                ParseError::at_location(
                    ErrorCode::EmptyWordContent,
                    location,
                    "Utterance contains no word content",
                )
                .with_suggestion("Add at least one lexical word item to the utterance"),
            );
        }

        // Note: Separators CAN appear at the end of utterances (before terminators).
        // Per CHAT specification: "Separators can appear anywhere, including at start and before terminator."
        // See docs/index.md for the current content syntax references.
    }
}

#[derive(
    Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift, Default,
)]
#[serde(transparent)]
#[schemars(transparent)]
/// Collection of postcodes attached to a tier.
///
/// # Reference
///
/// - [Postcodes](https://talkbank.org/0info/manuals/CHAT.html#Postcodes)
pub struct TierPostcodes(Vec<Postcode>);

crate::collection_newtype_ops!(TierPostcodes, Postcode);

impl TierPostcodes {
    /// Appends one item.
    pub fn push(&mut self, item: Postcode) {
        self.0.push(item);
    }

    /// Wraps postcode annotations while preserving transcript order.
    #[must_use]
    pub const fn new(postcodes: Vec<Postcode>) -> Self {
        Self(postcodes)
    }

    /// Returns `true` if this contains no items.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for TierPostcodes {
    type Target = Vec<Postcode>;

    /// Borrows the underlying postcode vector.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<Postcode>> for TierPostcodes {
    /// Wraps a postcode vector without copying.
    fn from(postcodes: Vec<Postcode>) -> Self {
        Self(postcodes)
    }
}

impl<'a> IntoIterator for &'a TierPostcodes {
    type Item = &'a Postcode;
    type IntoIter = std::slice::Iter<'a, Postcode>;

    /// Iterates immutably over postcode entries.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut TierPostcodes {
    type Item = &'a mut Postcode;
    type IntoIter = std::slice::IterMut<'a, Postcode>;

    /// Iterates mutably over postcode entries.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

impl IntoIterator for TierPostcodes {
    type Item = Postcode;
    type IntoIter = std::vec::IntoIter<Postcode>;

    /// Consumes the wrapper and yields owned postcode entries.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl crate::validation::Validate for TierPostcodes {
    /// Retained recovery remains invalid independently of source coordinates.
    fn validate(
        &self,
        _context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        for postcode in self {
            postcode.validate_recovery(errors);
        }
    }
}
