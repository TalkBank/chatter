//! Structural CHAT-file sanitizer.
//!
//! Replaces supported lexical fields in a parsed `ChatFile` while
//! preserving supported timing, structure and speaker-code values. It does
//! not validate the input or certify output validity. The
//! output is intended for engineering use (debugging, validator
//! reproduction, structural analysis) where the original transcript is
//! protected by contributor consent. This is not a complete de-identification
//! guarantee: unsupported fields and preserved metadata require privacy review
//! before any disclosure.
//!
//! When starting from source text, use [`crate::parse_source_with_parser`] and
//! [`crate::ParsedSourceChat::sanitize`]. That consumes the source-bound parse and
//! checks the unedited serialization for source loss before redaction. The
//! model-only [`sanitize`] function cannot establish source preservation.
//!
//! # Quick Start
//!
//! ```no_run
//! use talkbank_transform::redact::{sanitize, SanitizationPolicy};
//! # fn parse_input() -> talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> { unimplemented!() }
//! let input = parse_input();
//! let policy = SanitizationPolicy::strict();
//! let sanitized = sanitize(input, &policy, &talkbank_model::NullErrorSink)
//!     .expect("structurally sound");
//! let chat_text = sanitized.to_chat_string();
//! ```
//!
//! # What Is Preserved vs. Replaced
//!
//! See the chatter book chapter `user-guide/sanitize.md` for the full leak-surface inventory. The
//! short version:
//!
//! - **Preserved model values** (not original formatting): timing bullets, `%wor` per-word bullets,
//!   speaker codes, `@Languages`, `@Birth`, `@Date`, `@Media`, `@PID`,
//!   `@L1Of`, structural markers (`+`, `~`, CA elements, `@n`, POS tags).
//! - **Replaced**: every `WordContent::Text`, `Shortening` text, `%wor`
//!   words (the paired main-tier word's placeholder when the tier
//!   corroborates the main tier, fresh ones otherwise; `wor.rs`), `%mor`
//!   lemmas, `%pho`/`%sin`/`%mod` tiers (dropped), free-text dependent
//!   tiers, the free-text header payloads listed in the sanitizer guide,
//!   `@Participants` names, `@ID` `custom_field`/`education`, free-text
//!   annotations.
//!
//! [`sanitize`] takes a valid transcript
//! (`ErrorFreeChatFile<ValidChatFile>`), so a file with parse or validation
//! errors never reaches it: fix the CHAT source first. The redacted result is
//! validated again before it can be written. Content
//! it still cannot classify returns a [`RedactError`] rather than a guessed
//! lexical field. Unknown headers remain raw and require manual privacy review.
//!
//! # Determinism + Idempotence
//!
//! Placeholders come from one alphabetic sequence advanced in document
//! order (`placeholder.rs`), so sanitizing the same input always produces
//! byte-identical output, and re-sanitizing a sanitized file reproduces
//! it.
//!
//! Out of scope for v1: speaker-code anonymization, `@Birth`/`@Date`
//! fuzzing, `@Media` filename redaction, audio-side sanitization,
//! unsanitize/round-trip mapping. See the chatter book chapter `user-guide/sanitize.md` for the full inventory.

mod dependent_tier;
mod document;
mod error;
mod header;
mod placeholder;
mod policy;
mod wor;
mod word;

/// Marker text emitted in place of redacted free-text content.
pub(crate) const REDACTED_TEXT: &str = "[redacted]";

/// The placeholder's plain-text proof is checked once at compile time.
pub(crate) const REDACTED_BULLET_TEXT: talkbank_model::BulletContentText =
    talkbank_model::BulletContentText::from_literal(
        match talkbank_model::BulletTextLiteral::new(REDACTED_TEXT) {
            Ok(text) => text,
            Err(_) => panic!("the redaction placeholder has no structural CHAT bytes"),
        },
    );

/// [`REDACTED_TEXT`] admitted as header content, at compile time, for the
/// header payload types that cannot hold blank text.
pub(crate) const REDACTED_CONTENT: talkbank_model::model::HeaderText<'static> =
    match talkbank_model::model::HeaderContent::classify_literal(REDACTED_TEXT) {
        Ok(text) => text,
        Err(_) => panic!("the redaction placeholder is not blank"),
    };

/// The placeholder for a free description (`@Situation`, `@Location`,
/// `@Activities`, `@Bck`, `@Room Layout`, `@Tape Location`,
/// `@Transcriber`): a plain word, because a bracket there begins a code
/// (E556). `@Comment` and `@Warning` take bracketed text and keep
/// [`REDACTED_TEXT`].
pub(crate) const REDACTED_DESCRIPTION: talkbank_model::model::HeaderText<'static> =
    match talkbank_model::model::HeaderContent::classify_literal("redacted") {
        Ok(text) => text,
        Err(_) => panic!("the description placeholder is not blank"),
    };

pub use document::{SanitizedDocument, sanitize};
pub use error::{RedactError, SourceSanitizationError};
pub use placeholder::{PlaceholderIndex, PlaceholderToken};
pub use policy::SanitizationPolicy;
