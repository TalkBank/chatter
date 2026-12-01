//! Word-level sanitization: replace each text leaf and each phonetic leaf
//! with a deterministic placeholder, replace a shortening's omitted sound
//! with `(x)`, and preserve all other structural elements verbatim.
//!
//! A word stores each text run and each phonetic run as one leaf (see
//! [`WordContents`]), so replacing leaf for leaf writes one placeholder per
//! run, and the sanitized word reads back as the same items.
//!
//! Word spelling and the JSON `raw_text` field derive from typed content.
//! Mutation therefore changes structure only; the replacement API invalidates
//! cached cleaned text without a separate raw-spelling synchronization step.

use talkbank_model::word_text;
use talkbank_model::{Word, WordContents, WordPhonetic, WordShortening, WordText};

use super::placeholder::{PlaceholderState, PlaceholderToken};

/// Each text and phonetic leaf becomes the placeholder; a shortening's
/// omitted sound, text and any linkage, becomes one `x` between its own
/// parentheses. A `@u` phonetic form is spoken content (it can encode a name
/// phonetically), so it is replaced like text. Every marker is kept, so each
/// redacted part stays a part of one word (`XXX_XXX`).
fn redacted(content: &WordContents, placeholder: &PlaceholderToken) -> WordContents {
    content.map_runs(
        |_| WordText::from(placeholder.letters().clone()),
        |_| WordPhonetic::from(placeholder.text().clone()),
        |shortening| {
            WordShortening::single(
                shortening.open().clone(),
                talkbank_model::ShorteningItem::Text(WordText::from(word_text!("x"))),
                shortening.close().clone(),
            )
        },
    )
}

/// Sanitizes a single `Word` in place.
///
/// Untranscribed markers (`xxx`/`yyy`/`www`) are passed through
/// unchanged, replacing them changes their semantic meaning.
pub(crate) fn sanitize_word(word: &mut Word, state: &mut PlaceholderState) {
    if word.untranscribed().is_some() {
        return;
    }

    let placeholder = PlaceholderToken::word(state.next());
    word.replace_content(redacted(&word.contents(), &placeholder));
}

#[cfg(test)]
mod tests {
    use talkbank_model::ChatParser;
    use talkbank_model::WordCategory;
    use talkbank_parser::TreeSitterParser;

    use super::*;

    // Test concurrency redact-word-isolation: placeholder counters and word mutation are local to
    // each test without shared state.

    // Test state redact-word-state: the filler control owns a native parser and word because
    // preservation of real marker lowering is observed; the plain-word control uses only owned
    // values.

    /// `untranscribed()` reads and caches cleaned text before redaction. The
    /// cache must not preserve the original lexical value after typed content
    /// is replaced.
    /// Guards: Replacing lexical content also removes the original cleaned spelling.
    /// Kind: boundary
    /// Not a type: Sanitization replaces lexical spelling through one mutable Word owner and
    ///   derives cleaned text from the resulting structure. PlaceholderState issues the replacement
    ///   token rather than accepting arbitrary replacement strings. The private-name word must
    ///   expose worda through both raw and cleaned text after mutation.
    /// State: [redact-word-state]
    /// Concurrency: [redact-word-isolation]
    #[test]
    fn lexical_redaction_cannot_retain_untrusted_cleaned_text() {
        let mut word = Word::new(
            talkbank_model::Location::Unlocated,
            talkbank_model::WordText::from(talkbank_model::word_text!("private-name")),
        );
        let mut state = PlaceholderState::new();

        sanitize_word(&mut word, &mut state);

        assert_eq!(word.raw_text(), "worda");
        assert_eq!(word.cleaned_text(), "worda");
    }

    /// Derived JSON spelling must serialize the complete typed
    /// word, not just its lexical leaves, or privacy redaction would silently
    /// discard category and suffix markers from that representation.
    /// Guards: Lexical redaction preserves a native filler category and its source marker.
    /// Kind: boundary
    /// Not a type: Sanitization replaces lexical spelling through one mutable Word owner and
    ///   derives cleaned text from the resulting structure. PlaceholderState issues the replacement
    ///   token rather than accepting arbitrary replacement strings. The actually parsed
    ///   ampersand-minus word must serialize as &-worda after replacement.
    /// State: [redact-word-state]
    /// Concurrency: [redact-word-isolation]
    #[test]
    fn derived_spelling_preserves_nonlexical_word_markers() {
        // PARSED, not fabricated. The pair `("&-private-name", "private-name")`
        // stated the input twice with nothing forcing the second to be what
        // cleaning the first produces, and `.with_category(Filler)` restated
        // in Rust what the `&-` prefix already says in CHAT. The parse carries
        // all three, so this test now asserts against a word the toolchain can
        // actually make.
        let parser = TreeSitterParser::new().expect("the grammar is linked in");
        let mut word = parser
            .parse_word("&-private-name", 0, &talkbank_model::NullErrorSink)
            .into_option()
            .expect("`&-private-name` is a word this grammar admits");
        assert_eq!(
            word.category(),
            Some(&WordCategory::Filler),
            "the `&-` prefix is what makes this a filler; the fabrication used \
             to assert it by hand"
        );
        let mut state = PlaceholderState::new();

        sanitize_word(&mut word, &mut state);

        assert_eq!(word.raw_text(), "&-worda");
    }
}
