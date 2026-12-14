//! Top-level orchestration.

use smallvec::SmallVec;
use talkbank_model::alignment::helpers::{ContentItemMut, walk_content_mut};
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{
    ChatFile, DependentTier, ErrorFreeChatFile, ErrorFreeDocument, ErrorSink, EventType, Freecode,
    Line, MainTier, OtherSpokenEvent, Word, WriteChat,
};

use super::dependent_tier::{keep_dependent_tier, sanitize_dependent_tier};
use super::error::{RedactError, SourceSanitizationError};
use super::header::sanitize_header;
use super::placeholder::PlaceholderState;
use super::policy::SanitizationPolicy;
use super::wor::WorRedaction;
use super::word::sanitize_word;

/// The result of sanitizing a valid transcript: itself a valid transcript,
/// validated under the source's rules and name after redaction, so it is
/// written by the canonical writer like any other.
///
/// Spans become stale after sanitization; the writer doesn't depend on
/// them, but downstream JSON consumers should treat sanitized output as
/// a fresh document with no offsets back into the original.
pub struct SanitizedDocument {
    inner: ValidChatFile,
}

impl SanitizedDocument {
    /// Writes CHAT surface form, preserving the destination's error type.
    pub fn write_chat<W: talkbank_model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.inner.write_chat(w)
    }

    /// Serializes the sanitized document to a fresh `String`.
    pub fn to_chat_string(&self) -> String {
        self.inner.to_chat_string()
    }
}

/// Sanitizes a valid transcript according to `policy`, then validates the
/// redacted result under the input's rules and name. Redaction diagnostics
/// and the result's validation diagnostics are reported to `errors`.
pub fn sanitize(
    input: ErrorFreeChatFile<ValidChatFile>,
    policy: &SanitizationPolicy,
    errors: &impl ErrorSink,
) -> Result<SanitizedDocument, SourceSanitizationError> {
    let rules = input.rules();
    let name = input.name().to_owned_name();
    let mut edit = input.into_editable();
    redact(edit.document_mut(), policy)?;
    let inner = edit
        .validate(rules, errors, name.borrow())
        .map_err(|failure| SourceSanitizationError::InvalidResult(Box::new(failure)))?;
    Ok(SanitizedDocument { inner })
}

/// Redact the model borrowed from the unfinished edit.
fn redact(input: &mut ChatFile, _policy: &SanitizationPolicy) -> Result<(), RedactError> {
    let mut state = PlaceholderState::new();
    let event_replacement = EventType::new("redacted")?;

    for line in input.lines_mut().as_mut_slice().iter_mut() {
        match line {
            // The bytes are not read, so nothing in them can be sanitized.
            Line::Unreadable(_) | Line::Record(_) => return Err(RedactError::UnreadableLine),
            Line::Header(header) => {
                sanitize_header(header.header_mut())?;
            }
            Line::Utterance(utt) => {
                let utt = utt.edit_tiers();
                if utt
                    .main
                    .content
                    .ending
                    .postcodes()
                    .iter()
                    .any(|code| code.text().is_none())
                {
                    return Err(RedactError::UnparsedPostcode);
                }
                for header in utt.preceding_headers.iter_mut() {
                    sanitize_header(header)?;
                }

                utt.dependent_tiers
                    .retain(|entry| keep_dependent_tier(&entry.tier));
                TierRedaction::plan(
                    &mut utt.main,
                    utt.dependent_tiers.iter_mut().map(|e| &mut e.tier),
                )
                .apply(&mut state, &event_replacement)?;
            }
        }
    }

    Ok(())
}

/// An utterance's exact edit targets, selected while the source words are intact.
///
/// The placeholder stream follows the main tier, ordinary dependents in file
/// order, then timing dependents in file order. Each timing verdict retains
/// its own target across those phases.
struct TierRedaction<'tier> {
    main: &'tier mut MainTier,
    ordinary: SmallVec<[&'tier mut DependentTier; 4]>,
    timing: SmallVec<[WorRedaction<'tier>; 1]>,
}

impl<'tier> TierRedaction<'tier> {
    fn plan(
        main: &'tier mut MainTier,
        dependents: impl Iterator<Item = &'tier mut DependentTier>,
    ) -> Self {
        let mut ordinary = SmallVec::new();
        let mut timing = SmallVec::new();
        for tier in dependents {
            if let DependentTier::Wor(target) = tier {
                timing.push(WorRedaction::decide(main, target));
            } else {
                ordinary.push(tier);
            }
        }
        Self {
            main,
            ordinary,
            timing,
        }
    }

    fn apply(
        self,
        state: &mut PlaceholderState,
        event_replacement: &EventType,
    ) -> Result<(), RedactError> {
        let mut rejection = None;
        walk_content_mut(
            self.main.content.content.as_mut_slice(),
            None,
            &mut |item| {
                if let Err(error) = sanitize_content_item(item, state, event_replacement) {
                    rejection = Some(error);
                }
            },
        );
        if let Some(error) = rejection {
            return Err(error);
        }
        for target in self.ordinary {
            sanitize_dependent_tier(target, state)?;
        }
        for target in self.timing {
            target.apply(self.main, state);
        }
        Ok(())
    }
}

/// Single-pass redaction of every leaf item visited by `walk_content_mut`.
fn sanitize_content_item(
    item: ContentItemMut<'_>,
    state: &mut PlaceholderState,
    event_replacement: &EventType,
) -> Result<(), RedactError> {
    match item {
        ContentItemMut::OrphanAnnotation(_) => return Err(RedactError::OrphanAnnotation),
        ContentItemMut::Unreadable(_) => return Err(RedactError::UnreadableContent),
        ContentItemMut::Word(word) => sanitize_word(word, state),
        ContentItemMut::ReplacedWord(replaced) => {
            sanitize_word(&mut replaced.word, state);
            for word in replaced.replacement.words.as_mut_slice().iter_mut() {
                sanitize_word(word, state);
            }
        }
        ContentItemMut::Event(event) => event.event_type = event_replacement.clone(),
        ContentItemMut::Freecode(fc) => {
            if fc.text().is_none() { return Err(RedactError::UnparsedFreecode); }
            InlineRedaction::Freecode(fc).apply();
        },
        ContentItemMut::OtherSpokenEvent(ose) => InlineRedaction::OtherSpokenEvent(ose).apply(),
        ContentItemMut::Separator(_)
        | ContentItemMut::Pause(_)
        | ContentItemMut::Action(_)
        | ContentItemMut::OverlapPoint(_)
        // Both parsed timing and explicit rejected source survive redaction.
        | ContentItemMut::InternalBullet(_)
        | ContentItemMut::LongFeatureBegin(_)
        | ContentItemMut::LongFeatureEnd(_)
        | ContentItemMut::UnderlineBegin(_)
        | ContentItemMut::UnderlineEnd(_)
        | ContentItemMut::NonvocalBegin(_)
        | ContentItemMut::NonvocalEnd(_)
        | ContentItemMut::NonvocalSimple(_) => {}
    }
    Ok(())
}

/// An exclusive inline target, distinct from free-text header/tier payloads.
/// Consuming this target applies a delimiter-free token: square brackets belong
/// to the enclosing CHAT syntax and cannot be nested into these payloads.
enum InlineRedaction<'a> {
    Freecode(&'a mut Freecode),
    OtherSpokenEvent(&'a mut OtherSpokenEvent),
}

impl InlineRedaction<'_> {
    fn apply(self) {
        const TOKEN: &str = "redacted";
        match self {
            Self::Freecode(code) => *code = Freecode::new(code.location, TOKEN),
            Self::OtherSpokenEvent(event) => {
                let word = event.word_mut();
                *word = Word::new(word.location, talkbank_model::word_text!("redacted").into());
            }
        }
    }
}
