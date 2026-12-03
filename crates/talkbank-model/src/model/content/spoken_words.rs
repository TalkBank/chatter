//! The words of an utterance that were said: one selection, for a caller
//! that matches a transcript's words against words from outside CHAT (a
//! speech recognizer's transcript of the same recording).
//!
//! [`LexicalKey`] answers "are these the same word?". It deliberately does
//! not answer "was this word said?": an omitted word (`0is`) keys as `is`,
//! and a replaced word (`goed [: went]`) has two words to choose from.
//! [`SpokenWords`] is that second answer, one reviewed policy with one
//! owner, so every caller offers the same words for matching.
//!
//! # The policy
//!
//! Speech is a named traversal domain, [`TierDomain::Speech`], so every
//! decision it makes is a row in the tables that decide the same questions
//! for `%mor`, `%pho`, `%sin` and `%wor`:
//!
//! - which containers are entered, and whether an annotation excludes what
//!   it scopes (`helpers::descent`): speech enters every container and
//!   excludes nothing, so retraced and reformulated material, `[e]` words,
//!   quotations and phonological and sign groups all count;
//! - which word roles are taken (the `(domain, role)` table behind
//!   [`TierWord::admit`]): an omission was not said; every other word was;
//! - which side of a replacement is taken ([`spoken_replacement`], shared
//!   with `%pho` and `%sin`): the said form, not the correction.
//!
//! The content kinds are decided in [`SpokenItem::select`], one exhaustive
//! match with no catch-all arm:
//!
//! | Content | Example | Selection |
//! | --- | --- | --- |
//! | word | `dog`, `dog [!]`, `dog [e]` | a word |
//! | retraced word | `<a dog> [/] a cat` | a word |
//! | filler, fragment, nonword | `&-um`, `&+fr`, `&~gaga` | a word |
//! | phonetic word | `bababa@u` | a word |
//! | untranscribed word | `xxx`, `yyy`, `www` | an untranscribed placeholder, by kind |
//! | omitted word | `0is`, CA `(word)` | nothing: it was not said |
//! | word that spells nothing | CA `&-↫w-w-w↫` | nothing: no key to compare |
//! | replaced word | `goed [: went]` | the said form (`goed`), decided as a word |
//! | free code | `[^ c]` | a code: a position between words |
//! | event, action | `&=laughs`, `0` | nothing |
//! | other speaker's event | `&*MOT:yeah` | nothing |
//! | pause, separator, overlap point | `(.)`, `,`, `⌈` | nothing |
//! | internal bullet | a mid-tier timing bullet | nothing |
//! | long feature, nonvocal, underline marks | `&{l=X`, `&{n=X}` | nothing |
//! | unreadable content, orphan annotation | (invalid input only) | nothing |
//!
//! The placeholders stay visible to matching rather than being dropped: an
//! untranscribed word asserts a vocalization without naming it, so a word
//! from outside CHAT may correspond to it even though no key can equal it.
//!
//! # Why a callback and not an `Iterator`
//!
//! The content walker is a recursive callback walk, and a pulled iterator
//! over the same tree would be a second walker with its own copy of the
//! container rules. [`SpokenWords`] streams items through the one walker
//! instead; nothing is collected unless the caller collects it.

use std::ops::ControlFlow;

use super::{
    Freecode, LexicalKey, MainTier, NoLexicalKey, UntranscribedStatus, UtteranceContent, Word,
};
use crate::alignment::helpers::{
    ContentItem, TierDomain, TierWord, spoken_replacement, try_walk_content, walk_content,
};

/// The spoken-word selection over one stretch of main-tier content.
///
/// Holds only the content it will walk; each `for_each` call walks it once,
/// in document order.
#[derive(Clone, Copy, Debug)]
pub struct SpokenWords<'a> {
    content: &'a [UtteranceContent],
}

/// One item of the selection, in document order.
#[derive(Clone, Debug, PartialEq)]
pub enum SpokenItem<'a> {
    /// A word that was said.
    Word(SaidWord<'a>),
    /// A free code (`[^ c]`): a position between the said words, which a
    /// caller that places codes by word reads from the stream they share.
    Code(&'a Freecode),
}

/// A word that was said: the word node, and how it compares.
///
/// Made only by the selection, so holding one is the proof that the policy
/// offered this word; its reading is lent, never handed out on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct SaidWord<'a> {
    word: &'a Word,
    reading: SpokenReading,
}

/// How a said word takes part in matching.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpokenReading {
    /// A word with a spelling: it matches exactly the words whose
    /// [`LexicalKey`] equals this one.
    Lexical(LexicalKey),
    /// An untranscribed placeholder (`xxx`, `yyy`, `www`): something was said
    /// and not written down, so no key can equal it, but it still holds a
    /// place among the words.
    Untranscribed(UntranscribedStatus),
}

impl<'a> SpokenWords<'a> {
    /// The selection over a stretch of main-tier content.
    #[must_use]
    pub const fn of(content: &'a [UtteranceContent]) -> Self {
        Self { content }
    }

    /// Hand each selected item to `f`, in document order, until `f` breaks.
    pub fn try_for_each<B>(
        self,
        mut f: impl FnMut(SpokenItem<'a>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        try_walk_content(self.content, Some(TierDomain::Speech), &mut |item| {
            match SpokenItem::select(item) {
                Some(selected) => f(selected),
                None => ControlFlow::Continue(()),
            }
        })
    }

    /// Hand each selected item to `f`, in document order.
    pub fn for_each(self, mut f: impl FnMut(SpokenItem<'a>)) {
        walk_content(self.content, Some(TierDomain::Speech), &mut |item| {
            if let Some(selected) = SpokenItem::select(item) {
                f(selected);
            }
        });
    }

    /// Hand each said word to `f`, in document order, skipping the codes.
    pub fn for_each_word(self, mut f: impl FnMut(SaidWord<'a>)) {
        self.for_each(|item| match item {
            SpokenItem::Word(word) => f(word),
            SpokenItem::Code(_) => {}
        });
    }
}

impl<'a> SpokenItem<'a> {
    /// The policy for one content leaf: every kind the walker yields, by
    /// name, with no catch-all, so a new kind does not compile until it is
    /// decided here.
    fn select(item: ContentItem<'a>) -> Option<Self> {
        let said = match item {
            // Its key first, which refuses a word that spells nothing; then
            // the speech row of the `(domain, role)` table, which refuses an
            // omission, because it was not said.
            ContentItem::Word(word) => {
                SaidWord::read(word).filter(|_| TierWord::admit(word, TierDomain::Speech).is_some())
            }
            // The said form, not the replacement, which is what the
            // transcriber took it to mean; the role table it shares with
            // `%pho` and `%sin` refuses an omission there too.
            ContentItem::ReplacedWord(replaced) => {
                SaidWord::read(spoken_replacement(replaced)?.word())
            }
            ContentItem::Freecode(code) => return Some(Self::Code(code)),
            // Not words: sounds and gestures that are not words (several are
            // not sounds at all), another speaker's contribution, timing,
            // structure and scope marks; and material that is not valid CHAT.
            ContentItem::Event(_)
            | ContentItem::Action(_)
            | ContentItem::OtherSpokenEvent(_)
            | ContentItem::Pause(_)
            | ContentItem::Separator(_)
            | ContentItem::OverlapPoint(_)
            | ContentItem::InternalBullet(_)
            | ContentItem::LongFeatureBegin(_)
            | ContentItem::LongFeatureEnd(_)
            | ContentItem::NonvocalBegin(_)
            | ContentItem::NonvocalEnd(_)
            | ContentItem::NonvocalSimple(_)
            | ContentItem::UnderlineBegin(_)
            | ContentItem::UnderlineEnd(_)
            | ContentItem::OrphanAnnotation(_)
            | ContentItem::Unreadable(_) => return None,
        };
        said.map(Self::Word)
    }
}

impl<'a> SaidWord<'a> {
    /// How a said word compares, or nothing for a word that spells nothing
    /// (CA `&-↫w-w-w↫`): it has no key, and no outside word can match it.
    fn read(word: &'a Word) -> Option<Self> {
        let reading = match word.lexical_key() {
            Ok(key) => SpokenReading::Lexical(key),
            Err(NoLexicalKey::Untranscribed(kind)) => SpokenReading::Untranscribed(kind),
            Err(NoLexicalKey::SpellsNothing) => return None,
        };
        Some(Self { word, reading })
    }

    /// The word node, for its location, its cleaned text
    /// ([`Word::cleaned_text`]) or its identity in the model.
    #[must_use]
    pub const fn word(&self) -> &'a Word {
        self.word
    }

    /// How the word takes part in matching.
    #[must_use]
    pub const fn reading(&self) -> &SpokenReading {
        &self.reading
    }
}

impl MainTier {
    /// The words of this main tier that were said (see [`SpokenWords`]).
    #[must_use]
    pub fn spoken_words(&self) -> SpokenWords<'_> {
        SpokenWords::of(&self.content.content)
    }
}
