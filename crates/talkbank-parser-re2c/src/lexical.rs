//! The lexical boundary: where the lexer's own vocabulary becomes the
//! model's meaning, one function per concept.
//!
//! The lexer (`talkbank-lexer-re2c`) depends on no workspace crate. Its
//! tokens say what was written: a byte range, the gem marker `@Bg`, a colon
//! and tab, a speaker code glued to its label, the word prefix `&-`. What
//! each of those is in the CHAT model is decided here, and nowhere else in
//! this parser. Every enum mapping is an exhaustive match with no catch-all,
//! so a new variant on either side fails to compile until it is placed.
//!
//! Which model header kind a known header name routes to is the same kind of
//! decision, kept beside the header lowering that consumes it:
//! `parser/file/headers/route.rs`.

use crate::token::{ByteRange, ColonTab, GemMarker, LabelGap, WordPrefix};
use talkbank_model::Span;
use talkbank_model::model::{GemKind, ParticipantGap, PrefixCategory, WrittenSeparator};

/// The model span of a range the lexer matched.
pub(crate) const fn span(range: ByteRange) -> Span {
    Span::new(range.start(), range.end())
}

/// The gem a gem marker writes.
pub(crate) const fn gem_kind(marker: GemMarker) -> GemKind {
    match marker {
        GemMarker::Bg => GemKind::Begin,
        GemMarker::Eg => GemKind::End,
        GemMarker::G => GemKind::Lazy,
    }
}

/// The model's account of what separated a qualified header's label from
/// its participant.
pub(crate) const fn participant_gap(gap: LabelGap) -> ParticipantGap {
    match gap {
        LabelGap::Whitespace => ParticipantGap::Written,
        LabelGap::Glued(range) => ParticipantGap::Missing(span(range)),
    }
}

/// The category of a word written with this prefix.
pub(crate) const fn word_category(prefix: WordPrefix) -> PrefixCategory {
    match prefix {
        WordPrefix::AmpersandDash => PrefixCategory::Filler,
        WordPrefix::AmpersandTilde => PrefixCategory::Nonword,
        WordPrefix::AmpersandPlus => PrefixCategory::PhonologicalFragment,
        WordPrefix::Zero => PrefixCategory::Omission,
    }
}

/// The model's written separator for the colon and tab a lexer rule
/// matched.
///
/// Total: only a rule matching the lexer's `sep` (a colon, a tab, then only
/// spaces and tabs, the set the model's [`WrittenSeparator::admit`] accepts)
/// makes a [`ColonTab`], so there is no text left to admit or refuse. The
/// evidence is consumed here.
pub(crate) const fn written_separator(colon_tab: ColonTab) -> WrittenSeparator {
    let ColonTab { .. } = colon_tab;
    WrittenSeparator::lexed()
}
