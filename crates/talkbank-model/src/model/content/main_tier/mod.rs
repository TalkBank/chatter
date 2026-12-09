//! Main-tier model (`*SPK:` lines) for CHAT transcripts.
//!
//! This type combines speaker identity with shared utterance payload
//! ([`TierContent`]) and span metadata used during validation/reporting.
//!
//! # CHAT Format Structure
//!
//! ```text
//! *SPEAKER:\tCONTENT TERMINATOR [+ postcode] •timestamp•
//! ```
//!
//! The main tier consists of:
//! 1. Speaker code (e.g., `*CHI:`, `*MOT:`)
//! 2. Linkers (optional discourse markers like `++`, `+<`, `+^`)
//! 3. Language code (optional, for code-switching: `[- zho]`)
//! 4. Content (words, events, pauses, groups, etc.)
//! 5. Terminator (punctuation like `.`, `?`, `!`)
//! 6. Postcodes (optional utterance-level annotations)
//! 7. Bullet (optional media timestamp)
//!
//! # CHAT Format Examples
//!
//! ```text
//! *CHI: I want cookie .
//! *MOT: do you want a cookie ?
//! *CHI: ++ yeah !
//! *CHI: [- spa] hola ! [+ code-switching]
//! *CHI: I want &-uh cookie . •12345_23456•
//! ```
//!
//! # References
//!
//! - [Main Tier](https://talkbank.org/0info/manuals/CHAT.html#Utterances)
//! - [Speaker Codes](https://talkbank.org/0info/manuals/CHAT.html#Speaker_Codes)
//! - [Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers)
//! - [Postcodes](https://talkbank.org/0info/manuals/CHAT.html#Postcodes)

mod language_switch;
pub use language_switch::UnspannedSwitchTarget;
#[cfg(test)]
mod tests;
mod wor;

use super::{
    LanguagePrecode, Linker, Postcode, SpeakerCode, Terminator, TierContent, TierContentItems,
    UtteranceContent, WriteChat,
};
use crate::alignment::helpers::{WordItem, walk_words};
use crate::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Typed representation of one main-tier utterance line.
///
/// Main tiers are the alignment anchor for dependent tiers (`%mor`, `%gra`,
/// `%pho`, `%wor`, ...).
///
/// # CHAT Format Examples
///
/// ```text
/// *CHI: I want cookie .
/// *MOT: do you want a cookie ?
/// *CHI: ++ yeah !
/// *FAT: [- spa] hola ! [+ code-switching]
/// *CHI: the dog &=barks ! •12345_23456•
/// ```
///
/// # Components
///
/// - **Speaker**: Three-letter code identifying the participant (e.g., `CHI`, `MOT`, `INV`)
/// - **Linkers**: Optional discourse markers (`++`, `+<`, `+^`) appearing after the speaker
/// - **Language code**: Optional marker for code-switching (`[- code]`)
/// - **Content**: Sequence of words, events, pauses, groups, and other elements
/// - **Terminator**: Punctuation (`.`, `?`, `!`, `+...`, etc.) marking utterance end
/// - **Postcodes**: Optional annotations after terminator (`[+ text]`, `[+bch]`, etc.)
/// - **Bullet**: Optional media timestamp (`•start_end•`)
///
/// # References
///
/// - [Main Tier](https://talkbank.org/0info/manuals/CHAT.html#Utterances)
/// - [Speaker Codes](https://talkbank.org/0info/manuals/CHAT.html#Speaker_Codes)
/// - [Utterance Linkers](https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers)
/// - [Postcodes](https://talkbank.org/0info/manuals/CHAT.html#Postcodes)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
pub struct MainTier {
    /// Speaker code (for example `CHI`, `MOT`, `INV`).
    pub speaker: SpeakerCode,
    /// Shared tier payload (content, markers, terminator, postcodes, bullet).
    pub content: TierContent,
    /// The tier's ending from the first stretch in or past it that the
    /// grammar could not read, to the last byte the author wrote on the
    /// line, kept as written. The terminator, postcodes and bullet the
    /// parser read before it are in `content`; nothing after its start is.
    /// A tier holding one did not parse, like one holding an unreadable
    /// content item: JSON admission refuses it, and the CHAT writer writes
    /// it after the ending.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    #[schemars(skip)]
    pub unreadable_ending: Option<super::UnreadableContent>,
    /// Source span for the full main-tier line.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
    /// Source span for speaker token only.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub speaker_location: crate::Location,
    /// The parser's record of what it recovered from in this tier (and in
    /// its utterance where no other tier holds the damage): private, so it
    /// travels with every copy and move of the tier, and only a parser's
    /// finishing step or a read of the utterance's wire adds to it. The
    /// utterance writes it, joined with its dependent tiers' records, as
    /// `recovered`; a main tier serialized alone does not carry it.
    #[serde(skip, default = "crate::model::TierRecord::none")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    recovery: crate::model::TierRecord,
    /// Where the recoveries this tier holds for content no kept tier of its
    /// utterance holds lie in the source: parse-phase evidence the funnel's
    /// sweep reads (see `UnheldRegions`). Private, never serialized.
    #[serde(skip, default = "crate::model::UnheldRegions::none")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    unheld: crate::model::UnheldRegions,
}

/// Where a main tier sits in its source: the whole line, the speaker label
/// and the content region after the separator.
///
/// Three locations of one type travelled positionally through
/// [`MainTier::new`] until 2026-10-18, so swapping the line and the speaker
/// compiled and only misplaced diagnostics. Named fields carry the meaning
/// with the value. A builder with no source writes [`Self::UNLOCATED`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MainTierLocations {
    /// The whole `*SPK:\tcontent` line, including its line ending when the
    /// source has one (both parser backends measure a line this way, as
    /// they do a header or a dependent tier).
    pub line: crate::Location,
    /// The speaker label only.
    pub speaker: crate::Location,
    /// The content after the separator's colon, through the end of `line`:
    /// the tab is content, as in the grammar, so a content offset can be
    /// compared across backends byte for byte.
    pub content: crate::Location,
}

impl MainTierLocations {
    /// A main tier built without source: every part unlocated.
    pub const UNLOCATED: Self = Self {
        line: crate::Location::Unlocated,
        speaker: crate::Location::Unlocated,
        content: crate::Location::Unlocated,
    };
}

impl MainTier {
    /// Builds a main tier from required fields with empty optional components.
    pub fn new(
        locations: MainTierLocations,
        speaker: impl Into<SpeakerCode>,
        content: Vec<UtteranceContent>,
        terminator: impl Into<Option<Terminator>>,
    ) -> Self {
        Self {
            speaker: speaker.into(),
            content: TierContent::with_all(
                locations.content,
                Vec::new(),
                None,
                content,
                terminator.into(),
                Vec::new(),
                None,
            ),
            unreadable_ending: None,
            location: locations.line,
            speaker_location: locations.speaker,
            recovery: crate::model::TierRecord::NONE,
            unheld: crate::model::UnheldRegions::NONE,
        }
    }

    /// Copy this tier's metadata and take ownership of a replacement body.
    ///
    /// The old body is neither walked nor copied. Locations, unreadable
    /// endings and parser recovery evidence are retained as in a normal
    /// clone. The returned model has no new validation or source admission.
    #[must_use]
    pub fn clone_with_content(&self, content: TierContentItems) -> Self {
        Self {
            speaker: self.speaker.clone(),
            content: TierContent {
                linkers: self.content.linkers.clone(),
                language_code: self.content.language_code.clone(),
                content,
                terminator: self.content.terminator.clone(),
                postcodes: self.content.postcodes.clone(),
                bullet: self.content.bullet.clone(),
                location: self.content.location,
            },
            unreadable_ending: self.unreadable_ending.clone(),
            location: self.location,
            speaker_location: self.speaker_location,
            recovery: self.recovery,
            unheld: self.unheld.clone(),
        }
    }

    /// The parser's recovery record for this tier, when it recorded one.
    ///
    /// The record travels with every move and copy of this value. A tier
    /// value built anew (from copied content, say) or read from JSON on its
    /// own carries none, as any newly constructed value carries none: only an
    /// utterance's wire carries the record, and reading an utterance places
    /// it back on its tiers.
    #[must_use]
    pub const fn recovery(&self) -> Option<crate::model::RecoveryRecord> {
        self.recovery.get()
    }

    /// Add `record` to this tier's recovery record: never lowered.
    pub(crate) fn record(&mut self, record: crate::model::RecoveryRecord) {
        self.recovery.add(record);
    }

    /// Add `record` for a recovery in content no kept tier of the utterance
    /// holds, which lies at `region` in the source.
    pub(crate) fn record_unheld(
        &mut self,
        record: crate::model::RecoveryRecord,
        region: crate::Span,
    ) {
        self.recovery.add(record);
        self.unheld.add(region);
    }

    /// Whether `span` lies in a region of a recovery this tier holds for
    /// content no kept tier holds, by `holds`.
    pub(crate) fn unheld_holds(&self, holds: impl FnMut(&crate::Span) -> bool) -> bool {
        self.unheld.any(holds)
    }

    /// Record what a parser's lowering of this tier reported (`parse`): a
    /// damaged tier records a recovery in the main tier's domain, a clean
    /// one records nothing. Both backends record their main tier here, from
    /// the shared [`crate::TierFindings`] recorder.
    pub fn record_parse(&mut self, parse: crate::TierParse) {
        match parse {
            crate::TierParse::Damaged(_) => self.record(crate::model::RecoveryRecord::of_tier(
                crate::model::ParseHealthTier::Main,
            )),
            crate::TierParse::Clean => {}
        }
    }

    /// Keeps `stretch` as the tier's unreadable ending (see
    /// [`Self::unreadable_ending`]).
    #[must_use]
    pub fn with_unreadable_ending(mut self, stretch: super::UnreadableContent) -> Self {
        self.unreadable_ending = Some(stretch);
        self
    }

    /// Replaces linker list.
    #[must_use]
    pub fn with_linkers(mut self, linkers: Vec<Linker>) -> Self {
        self.content = self.content.with_linkers(linkers);
        self
    }

    /// Appends one linker.
    #[must_use]
    pub fn with_linker(mut self, linker: Linker) -> Self {
        self.content.linkers.push(linker);
        self
    }

    /// Sets utterance-scoped language code (`[- code]`).
    #[must_use]
    pub fn with_language_code(mut self, precode: LanguagePrecode) -> Self {
        self.content = self.content.with_language_code(precode);
        self
    }

    /// Replaces postcode list.
    #[must_use]
    pub fn with_postcodes(mut self, postcodes: Vec<Postcode>) -> Self {
        self.content = self.content.with_postcodes(postcodes);
        self
    }

    /// Appends one postcode.
    #[must_use]
    pub fn with_postcode(mut self, postcode: Postcode) -> Self {
        self.content.postcodes.push(postcode);
        self
    }

    /// Sets utterance-level terminal bullet.
    #[must_use]
    pub fn with_bullet(mut self, bullet: impl Into<super::BulletState>) -> Self {
        self.content = self.content.with_bullet(bullet);
        self
    }

    /// Serialize this main tier to an owned CHAT string.
    #[must_use]
    pub fn to_chat(&self) -> String {
        crate::model::ChatString::render(|w| self.write_chat(w))
    }

    /// The location of the first context-dependent CA omission in this main
    /// tier, if there is one.
    ///
    /// Fragment parsers use this to reject parenthesized omission shorthand
    /// when they do not have file-level `@Options: CA` context. This matches
    /// both explicit `CAOmission` words and standalone shortening-only forms.
    /// The word's PRESENCE is the answer; its location, which a front end
    /// may not have recorded, only says where to point. Until 2026-10-18 this
    /// returned the span and skipped an unlocated word, so a front end that
    /// recorded no offset for the word would have admitted the shorthand.
    #[must_use]
    pub fn find_context_dependent_ca_omission(&self) -> Option<crate::Location> {
        use crate::model::content::word::ca::requires_ca_omission_context;

        let mut found = None;
        walk_words(&self.content.content, None, &mut |leaf| match leaf {
            WordItem::Word(word) if found.is_none() && requires_ca_omission_context(word) => {
                found = Some(word.location);
            }
            WordItem::ReplacedWord(replaced) if found.is_none() => {
                if requires_ca_omission_context(&replaced.word) {
                    found = Some(replaced.word.location);
                } else {
                    found = replaced
                        .replacement
                        .words
                        .iter()
                        .find(|word| requires_ca_omission_context(word))
                        .map(|word| word.location);
                }
            }
            WordItem::Word(_) | WordItem::ReplacedWord(_) | WordItem::Separator(_) => {}
        });

        found
    }
}

impl WriteChat for MainTier {
    /// Serialize one main tier line as CHAT text.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('*')?;
        self.speaker.write_chat(w)?;
        w.write_str(":\t")?;
        self.content.write_tier_content(w)?;
        if let Some(ending) = &self.unreadable_ending {
            w.write_char(' ')?;
            ending.write_chat(w)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for MainTier {
    /// Formats this main tier as one canonical CHAT utterance line.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

impl MainTier {
    /// Whether any content item, at any depth, or the tier's ending is a
    /// stretch kept as unreadable. Parse health reads this to taint the main
    /// tier, and construction admission to refuse a document holding one.
    pub(crate) fn holds_unreadable(&self) -> bool {
        self.unreadable_ending.is_some()
            || self
                .content
                .content
                .iter()
                .any(|item| item.structure().holds_unreadable())
    }

    /// Whether the tier holds any content kept from parser recovery, at any
    /// depth: an unreadable stretch ([`Self::holds_unreadable`]), a media
    /// bullet kept as rejected source ([`crate::model::BulletState::Unparsed`],
    /// terminal or internal), or a freecode with no code text
    /// ([`crate::model::Freecode::text`] is `None`).
    ///
    /// Error-free admission refuses a document holding any of these, so no
    /// admitted owner holds one, whatever built it (a parse, an edit, JSON).
    /// The ending and terminal bullet are separate slots. The tier's
    /// structural walk checks all content nodes in one pass.
    pub(crate) fn holds_parser_recovery(&self) -> bool {
        use crate::model::{BulletState, ContentStructure, LeafContent, LeafRef};
        use std::ops::ControlFlow;

        self.unreadable_ending.is_some()
            || matches!(self.content.bullet, Some(BulletState::Unparsed { .. }))
            || self
                .content
                .try_walk_structure(|node, _| match node {
                    ContentStructure::Leaf(LeafRef {
                        content:
                            LeafContent::Unreadable(_)
                            | LeafContent::InternalBullet(BulletState::Unparsed { .. }),
                        ..
                    }) => ControlFlow::Break(()),
                    ContentStructure::Leaf(LeafRef {
                        content: LeafContent::Freecode(freecode),
                        ..
                    }) if freecode.text().is_none() => ControlFlow::Break(()),
                    ContentStructure::Word(_)
                    | ContentStructure::Retrace(_)
                    | ContentStructure::Group(_)
                    | ContentStructure::Leaf(_) => ControlFlow::Continue(()),
                })
                .is_break()
    }
}

impl crate::validation::Validate for MainTier {
    /// Validates speaker IDs, tier content, and delegation to nested validators.
    fn validate(&self, context: &crate::validation::ValidationContext, errors: &impl ErrorSink) {
        use crate::validation::main_tier::{
            check_no_pauses_in_pho_groups, report_unknown_annotations,
        };
        use crate::validation::retrace::check_retraces;

        self.content.postcodes.validate(context, errors);

        // Validate speaker: the character rule, then the main-tier length
        // limit, both steps of `MainTierSpeaker::admit`.
        let speaker_str = self.speaker.as_str();

        if let Err(refusal) = crate::validation::MainTierSpeaker::admit(self.speaker.clone()) {
            crate::validation::report_invalid_speaker(
                &self.speaker,
                &refusal,
                self.speaker_location,
                errors,
            );
        }

        // E308: Check if speaker is in participant list (unless speaker is "0" - unidentified).
        // E308 is the one report of this fact: W108, its warning-severity
        // duplicate, was retired on 2026-11-25.
        if let Some(declared_codes) = context.shared().participant_roster().declared_codes()
            && !declared_codes.contains(&self.speaker)
            && speaker_str != "0"
        {
            errors.report(
                ParseError::at_location(
                    ErrorCode::UndeclaredSpeaker,
                    self.speaker_location,
                    format!("Speaker '{speaker_str}' is not in the participant list"),
                )
                .with_suggestion("Add this speaker to the @Participants header"),
            );
        }

        let tier_content = &self.content;
        let content_items = &tier_content.content;

        crate::validation::main_tier::check_leading_bullets(self, context, errors);

        self.check_missing_terminator(context, errors);

        // Validate content at the content region's own location (the portion
        // after the colon) for precise highlighting; programmatic content
        // falls back to the tier's location.
        let content_location = tier_content.location.or(self.location);
        let content_context = context
            .clone()
            .with_field_location(content_location)
            .with_field_text(""); // the location, not text, is the context
        tier_content.content.validate(&content_context, errors);

        // The utterance's baseline language, decided once: its `[- code]`
        // precode, else the declaration's primary language. Words validate
        // against it, and the same decision says whether the precode names
        // the language already in force (W780, a warning by maintainer ruling
        // 2026-12-04; spec/rules/W780/).
        let baseline = crate::model::UtteranceBaseline::of(
            tier_content.language_code.as_ref(),
            context.shared().language_declaration(),
        );
        if let crate::model::UtteranceBaseline::Redundant(precode) = baseline {
            let code = precode.code.as_str();
            errors.report(
                ParseError::at_location(
                    ErrorCode::RedundantUtteranceLanguage,
                    precode.location,
                    format!(
                        "Utterance precode [- {code}] names '{code}', the language already in force (the first language of @Languages)"
                    ),
                )
                .with_suggestion(format!("Remove [- {code}]")),
            );
        }
        let word_context = context.clone().with_tier_language(baseline.code().cloned());

        // Validate every word at EVERY depth with the appropriate language.
        //
        // This iterated flatly until 2026-07-27, matching only the three
        // word-like variants with a `_ => {}` catch-all swallowing every
        // container. Words nested in a retrace, a reformulation, or an angle
        // group were therefore never word-validated at all: not for digits,
        // not for illegal characters, not for anything. The same token was
        // rejected outside a group and accepted inside one, and E220 carried
        // that hole for as long as the rule has existed.
        crate::validation::main_tier::validate_content_at_every_depth(
            content_items,
            &word_context,
            errors,
        );

        crate::alignment::helpers::walk_content(content_items, None, &mut |item| {
            if let crate::alignment::helpers::ContentItem::OrphanAnnotation(raw) = item {
                raw.validate_recovery(errors);
            }
            if let crate::alignment::helpers::ContentItem::Freecode(code) = item {
                code.validate_recovery(errors);
            }
        });

        // Every media bullet, internal and terminal, by the one definition
        // of the tier's bullets: a rejected one is reported as recovery, and
        // a parsed one is held to the interval rule (E362; CLAN CHECK error
        // 82 checks both positions).
        tier_content.for_each_media_bullet(|bullet| {
            let state = bullet.state();
            state.validate_recovery(errors);
            if let Some(parsed) = state.as_parsed() {
                crate::validation::check_bullet(parsed, errors);
            }
        });

        // E370 and E377, over one traversal of the tier.
        check_retraces(self, errors);

        // E371: Validate no pauses inside phonological groups
        check_no_pauses_in_pho_groups(self, errors);

        // E207: an unrecognised scoped annotation, on ANY construct; the same
        // walk reports a group that holds only freecodes (E370).
        report_unknown_annotations(self, errors);

        if let Some(target_lang) = self
            .whole_utterance_language_switch_target(word_context.shared().language_declaration())
        {
            errors.report(
                ParseError::new(
                    ErrorCode::WholeUtteranceLanguageSwitchShouldUsePrecode,
                    DiagnosticLocation::from(content_location),
                    None,
                    format!(
                        "Whole-utterance language switch to '{}' should use utterance precode [- {}] instead of tagging every lexical word with @s",
                        target_lang.language().as_str(),
                        target_lang.language().as_str()
                    ),
                )
                .with_suggestion(format!(
                    "Rewrite the utterance as '[- {}] ...' and remove the per-word @s markers",
                    target_lang.language().as_str()
                )),
            );
        }

        // Style-level whitespace checks are intentionally disabled in core
        // validation to avoid false positives on valid reference CHAT corpora.
    }
}

impl MainTier {
    /// E305: an utterance needs a terminator, unless the transcript's mode
    /// waives it and the utterance has no postcode.
    fn check_missing_terminator(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl ErrorSink,
    ) {
        // E305: missing terminator. A main tier utterance ends with a
        // terminator unless the mode waives that requirement. Skipped on a
        // parse-recovered tier: the terminator may sit inside the unparsed
        // region, so its absence from the model is unknowable, not a finding
        // (the E316 recovery diagnostic already marks the utterance invalid).
        if self.content.terminator.is_none()
            && matches!(
                context.main_tier_parse,
                crate::validation::MainTierParse::Read
            )
        {
            let waived = context
                .shared()
                .conversation_mode()
                .has_effect(crate::model::CaOptionEffect::TerminatorRequirementWaived);
            // The CA waiver covers an utterance that simply stops. A postcode
            // is defined as following the terminator, so a tier with a
            // postcode needs one even in CA (CLAN CHECK error 75); the
            // waiver never reaches it. Matched on both facts, so each of the
            // four combinations states its outcome.
            let missing = match (waived, self.content.postcodes.first()) {
                (false, _) => Some((
                    "Expected terminator not found",
                    "Add a terminator at the end, such as . ? ! or +... or +/.; a final CA arrow (\u{2197} \u{2192} \u{2198}) or \u{2248} \u{224B} is a separator and does not end the utterance",
                )),
                (true, Some(_)) => Some((
                    "A postcode follows the utterance's terminator, and this utterance has none; Conversation Analysis waives the terminator only for an utterance without postcodes",
                    "Add the terminator before the first postcode, such as `hello . [+ bch]`",
                )),
                (true, None) => None,
            };
            if let Some((message, suggestion)) = missing {
                // The suggestion names examples rather than copying the
                // terminator list: a hand copy drifted (it named a `+/??`
                // that does not exist, omitted `+!?`, and listed CA arrows,
                // which the model keeps as separators or linkers).
                errors.report(
                    ParseError::at_location(ErrorCode::MissingTerminator, self.location, message)
                        .with_suggestion(suggestion),
                );
            }
        }
    }
}
