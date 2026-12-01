//! Structural/prosodic validators for main-tier word tokens.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#WordInternalPause_Marker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Part_of_Speech>

use crate::model::content::word::{
    NoSpelling, PartEdge, PartPosition, PartSlot, UntranscribedStatus, WordLeaf, part_slots,
};
use crate::model::{Join, Word, WordContent, WordMaterial, WordStressMarkerType};
use crate::{ErrorCode, ErrorSink, ParseError};

/// Enforce character-level hygiene for the normalized word surface.
///
/// Words may NOT contain:
/// - Whitespace (spaces, tabs, newlines)
/// - Bullet markers (U+0015 / byte 0x15)
/// - Other control characters
///
/// NOTE: Validates `cleaned_text`, NOT `raw_text`. Raw text may contain formatting markers
/// (underline U+0001, U+0002, etc.) that are parsed into word content structure.
///
/// This validation catches parser bugs where word boundaries are incorrectly determined.
pub(crate) fn check_word_characters(word: &Word, errors: &impl ErrorSink) {
    let cleaned = word.cleaned_text();

    // Word text cannot hold `@`, `(` or `)`: `WordText` admission refuses
    // them on every route, so no text leaf carries structure as text.

    // Check for whitespace
    if cleaned.chars().any(char::is_whitespace) {
        errors.report(
            ParseError::at_location(
                ErrorCode::IllegalCharactersInWord,
                word.location,
                "Word contains illegal whitespace characters",
            )
            .with_suggestion(
                "Words must not contain spaces, tabs, or newlines. Check word boundaries in %wor tiers and main tier.",
            ),
        );
    }

    // Check for bullet marker (unit separator U+0015)
    if cleaned.as_bytes().contains(&0x15) {
        errors.report(
            ParseError::at_location(
                ErrorCode::IllegalCharactersInWord,
                word.location,
                "Word contains illegal bullet marker (U+0015)",
            )
            .with_suggestion(
                "Bullet markers should not be part of word text. This is likely a parser bug.",
            ),
        );
    }

    // Check for the %mor tier delimiter `|` (CLAN CHECK 48, bare-pipe shape;
    // spec/rules/E243/a-bare-pipe-as-a-word.cha): it has no meaning in main-tier word text.
    if cleaned.contains('|') {
        errors.report(
            ParseError::at_location(
                ErrorCode::IllegalCharactersInWord,
                word.location,
                "Word contains reserved tier-delimiter character '|'",
            )
            .with_suggestion(
                "The pipe character belongs to %mor tier syntax; remove it from main-tier word text.",
            ),
        );
    }

    // A repetition annotation is typed syntax, not a slash Word. Free-text
    // comments do not enter word validation; embedded slashes are a separate
    // policy and are not rejected by this standalone-token rule.
    if cleaned == "/" {
        errors.report(
            ParseError::at_location(
                ErrorCode::IllegalCharactersInWord,
                word.location,
                "Standalone slash is not a spoken word",
            )
            .with_suggestion(
                "Use [/] for repetition; a bare slash does not encode a CHAT annotation.",
            ),
        );
    }

    // Unicode punctuation is not the CHAT trailing-off terminator `+...`.
    // Keep the parsed Word and its source span intact: validation is not repair.
    if cleaned.contains('\u{2026}') {
        errors.report(
            ParseError::at_location(
                ErrorCode::IllegalCharactersInWord,
                word.location,
                "Word contains Unicode ellipsis (U+2026)",
            )
            .with_suggestion(
                "Use the CHAT terminator +... for trailing off, not a Unicode ellipsis in word text.",
            ),
        );
    }

    // Check for other control characters (excluding those that are part of CHAT syntax)
    for (idx, ch) in cleaned.char_indices() {
        if ch.is_control() && ch != '\u{0015}' {
            // Already checked bullet separately
            errors.report(
                ParseError::at_location(
                    ErrorCode::IllegalCharactersInWord,
                    word.location,
                    format!("Word contains illegal control character U+{:04X} at position {}", ch as u32, idx),
                )
                .with_suggestion(
                    "Words must contain only printable characters (Unicode alphabetic, numbers, and CHAT-allowed symbols).",
                ),
            );
        }
    }

    // Lexical scalar policy, independent of CHECK's encoded-byte predicate.
    // Control characters retain their separate diagnostics above.
    for (idx, ch) in cleaned.char_indices() {
        if let Some(rejected) = RejectedLexicalScalar::admit(ch) {
            let (character, category) = rejected.into_parts();
            errors.report(
                ParseError::at_location(
                    ErrorCode::IllegalCharactersInWord,
                    word.location,
                    format!(
                        "Word contains a Unicode {category} U+{:04X} at position {idx}",
                        character as u32,
                    ),
                )
                .with_suggestion(
                    "Use the intended standard Unicode transcription character; do not silently delete or normalize this scalar.",
                ),
            );
        }
    }
}

/// A scalar admitted as forbidden lexical content, retaining its category.
/// Rust `char` already excludes surrogates and out-of-range integers.
/// Unicode defines these stable ranges; CHAT chooses to reject them in words.
/// <https://www.unicode.org/faq/private_use.html>
enum RejectedLexicalScalar {
    PrivateUse(char),
    Noncharacter(char),
}

impl RejectedLexicalScalar {
    const fn admit(character: char) -> Option<Self> {
        let cp = character as u32;
        if matches!(cp, 0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x0010_0000..=0x0010_FFFD) {
            Some(Self::PrivateUse(character))
        } else if matches!(cp, 0xFDD0..=0xFDEF) || cp & 0xFFFF >= 0xFFFE {
            Some(Self::Noncharacter(character))
        } else {
            None
        }
    }

    const fn into_parts(self) -> (char, &'static str) {
        match self {
            Self::PrivateUse(character) => (character, "private-use character"),
            Self::Noncharacter(character) => (character, "noncharacter"),
        }
    }
}

/// Validate a word's joins (E232, E233): each part that a compound `+`, a
/// linkage `_` or a clitic boundary `~` joins holds pronounced material, and
/// each side of a `_` is lexical material, never a mark.
///
/// The shared slot reader classifies material before judging it against
/// the neighboring joins. A linkage admits a wholly omitted component.
/// Compound and clitic joins require pronunciation in each component.
/// Word-level pronunciation (E209) is [`ProsodicWord`]'s measurement, which
/// reads the same leaves.
///
/// The first part empty before a `+` is E232 (nothing before the compound
/// marker); every other empty part is E233. A word with no join has one
/// part, and an empty word is other rules' to report (E209).
pub(crate) fn check_word_joins(word: &Word, errors: &impl ErrorSink) {
    let (mut part, joined) = part_slots::<NoSpelling>(word);
    for (join, next) in joined {
        report_inadmissible_part(word, &part, errors);
        // An absent slot is already reported. Judge the spelling at the
        // join only when both components contain lexical material.
        if join == Join::Linkage && part.has_material() && next.has_material() {
            check_linkage_sides(word, &part, &next, errors);
        }
        part = next;
    }
    report_inadmissible_part(word, &part, errors);
}

/// Report a slot that lacks the material required by its joins.
fn report_inadmissible_part(word: &Word, part: &PartSlot<'_, NoSpelling>, errors: &impl ErrorSink) {
    if part.admitted().is_some() {
        return;
    }
    let (code, message, suggestion) = match part.position {
        PartPosition::Only => return,
        PartPosition::First(Join::Compound) => (
            ErrorCode::InvalidCompoundMarkerPosition,
            "Compound marker '+' has no preceding spoken part",
            "Add spoken material before '+' or remove the marker",
        ),
        PartPosition::Last(Join::Compound) => (
            ErrorCode::EmptyCompoundPart,
            "Compound marker '+' cannot have an empty trailing part",
            "Add content after '+' or remove the trailing marker",
        ),
        PartPosition::Between(Join::Linkage, _)
        | PartPosition::Between(_, Join::Linkage)
        | PartPosition::First(Join::Linkage)
        | PartPosition::Last(Join::Linkage) => (
            ErrorCode::EmptyCompoundPart,
            "An underscore '_' must join two written components of a word",
            "Remove the extra '_', or write the mark after the whole word (Lady_and_the_Tramp, Hong_Kong-s)",
        ),
        PartPosition::Between(Join::Clitic, _)
        | PartPosition::Between(_, Join::Clitic)
        | PartPosition::First(Join::Clitic)
        | PartPosition::Last(Join::Clitic) => (
            ErrorCode::EmptyCompoundPart,
            "A clitic boundary '~' must stand between two parts of a word, with spoken material on both sides",
            "Remove the extra '~', or add the clitic it joins (le~ha)",
        ),
        PartPosition::Between(Join::Compound, Join::Compound) => (
            ErrorCode::EmptyCompoundPart,
            "Compound markers '+' enclose an empty spoken part",
            "Remove one '+' or add content between compound markers",
        ),
    };
    errors
        .report(ParseError::at_location(code, word.location, message).with_suggestion(suggestion));
}

/// A mark a `_` may not touch: not lexical material (`Kong-`, `Claus'`).
const fn is_mark(byte: u8) -> bool {
    matches!(byte, b'-' | b'\'' | b'"')
}

/// Each side of the `_` between `left` and `right` is lexical material, never
/// a mark: CHECK (error 65) refuses `_` beside a suffix dash (`Hong_Kong_-s`),
/// an apostrophe (`Santa_Claus_'s`), a quotation mark, or a shortening's inner
/// edge (`(be_)cause`, `be(_c)ause`), and so does Chatter. A shortening's
/// outer edge is lexical (`(be)cause_x`, `x_(be)cause`). An empty side is
/// [`report_inadmissible_part`]'s. The edges are
/// the slot reader's, read in its one pass.
fn check_linkage_sides(
    word: &Word,
    left: &PartSlot<'_, NoSpelling>,
    right: &PartSlot<'_, NoSpelling>,
    errors: &impl ErrorSink,
) {
    let marked_before = match left.last_edge() {
        PartEdge::Text(byte) => is_mark(byte),
        PartEdge::Opening => true,
        PartEdge::Closing | PartEdge::Phonetic | PartEdge::Absent => false,
    };
    let marked_after = match right.first_edge() {
        PartEdge::Text(byte) => is_mark(byte),
        PartEdge::Closing => true,
        PartEdge::Opening | PartEdge::Phonetic | PartEdge::Absent => false,
    };
    if marked_before || marked_after {
        errors.report(
            ParseError::at_location(
                ErrorCode::EmptyCompoundPart,
                word.location,
                "An underscore '_' must stand between two parts of a word, with letters on both sides (not a suffix, apostrophe, clitic or parenthesis)",
            )
            .with_suggestion("Remove the extra '_', or write the mark after the whole word (Lady_and_the_Tramp, Hong_Kong-s)"),
        );
    }
}

/// The marker a word was meant to spell, when its text is one written wrongly.
///
/// `None` means E241 has nothing to say about this word: either the spelling is
/// canonical, or the word is not a marker at all, or it is not the kind of word
/// whose letters are orthography in the first place.
///
/// # This takes the WORD, and that is the fix rather than a style choice
///
/// It used to take a `&str`, and the caller passed `cleaned_text()`. Cleaning a
/// word strips its category prefix, so `&+xx` arrived here as `xx`,
/// indistinguishable from a bare mistyped marker, and E241 fired on it. That
/// was shipped behaviour: `chatter validate` on a file containing `&+xx`
/// reported `"xx" is not legal; did you mean to use "xxx"?` against a line
/// whose word is `&+xx`, which is the standing tell that a diagnostic is the
/// tool's defect and not the data's. A phonological fragment is sound rather
/// than spelling, and its letters mean nothing to a lexical rule.
///
/// WHICH categories are exempt is [`crate::model::WordCategory::material`]'s
/// answer, not this rule's. Three other places had each written out their own
/// version of that subset, and the reason a lexical rule must not judge a
/// fragment's letters is the same reason in all four, so it has one owner.
pub(crate) fn illegal_untranscribed_marker(word: &Word) -> Option<UntranscribedStatus> {
    match word.material() {
        // The letters approximate a noise. There is no spelling to be wrong.
        WordMaterial::Sound => None,
        // Orthography, spoken or not: `0xx` and `(xx)` are ordinary words that
        // were not uttered, and the letters are still a spelling.
        WordMaterial::Orthography => word.marker_spelling().misspelled(),
    }
}

/// Word content measured for prosodic placement checks.
///
/// Construction and checking take linear time with constant-time neighbor
/// queries, plus the cost of emitted diagnostics. The former
/// per-marker prefix/suffix scans were quadratic on marker-heavy words.
/// The immutable borrow prevents mutation between measurement and checking.
///
/// Rules:
/// - E244: Multiple consecutive stress markers are invalid (ˈˌtest)
/// - E245: Stress must be before spoken material, not at word end or before another marker;
///   and a word's spoken material must hold a letter, number or mark (a lone `-` holds none)
/// - E246: Lengthening (colon) must be after spoken material, not at word start
/// - E247: Only one primary stress per word allowed
/// - E250: Secondary stress requires primary stress in the same word
/// - E252: Syllable pause (^) must be between spoken material
pub(crate) struct ProsodicWord<'a> {
    word: &'a Word,
    spoken: SpokenExtent,
    primary_stress_count: usize,
    secondary_stress_count: usize,
}

/// The first and last spoken segments, measured from the borrowed word.
/// Absence is distinct from a segment at index zero.
///
/// Also the whole-word evidence [`ProsodicWord::check`] hands back for E209
/// and CA omission: `Absent` is a word with no spoken or repeated material
/// in any leaf.
pub(crate) enum SpokenExtent {
    /// No spoken or repeated material appeared anywhere in the word.
    Absent,
    /// The word contains spoken or repeated material, between these leaves.
    Present {
        first: usize,
        last: usize,
        /// Whether any of that material is a letter, number or mark.
        characters: SpokenCharacters,
    },
}

/// What the characters of a word's spoken material are, by Unicode general
/// category. E245 flags a word whose spoken material is all
/// [`SpokenCharacters::SymbolsOnly`], such as a lone `-`.
#[derive(Clone, Copy)]
pub(crate) enum SpokenCharacters {
    /// Some character is a Letter (L*), Number (N*) or Mark (M*). Marks
    /// count so that a script with standalone combining characters (Thai
    /// vowel and tone signs) is spoken material too.
    Lexical,
    /// Every character is punctuation, a symbol or another non-lexical
    /// category.
    SymbolsOnly,
}

impl SpokenCharacters {
    /// Classify one pronounced text.
    fn of(text: &str) -> Self {
        if text.chars().any(is_lexical_character) || AdmittedSymbolWord::of(text).is_some() {
            Self::Lexical
        } else {
            Self::SymbolsOnly
        }
    }

    /// The classification of two runs of the same word: lexical if either is.
    const fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Lexical, _) | (_, Self::Lexical) => Self::Lexical,
            (Self::SymbolsOnly, Self::SymbolsOnly) => Self::SymbolsOnly,
        }
    }
}

/// Punctuation that stands as a whole word and is not flagged by E245, a
/// closed set. CLAN CHECK accepts each of these as a word, and they occur in
/// Japanese, Cantonese and Mandarin transcripts; whether they should be words
/// at all is an open question. Deleting a variant reverses the decision for it.
#[derive(Clone, Copy)]
enum AdmittedSymbolWord {
    /// `、` U+3001 IDEOGRAPHIC COMMA.
    IdeographicComma,
    /// `，` U+FF0C FULLWIDTH COMMA.
    FullwidthComma,
    /// `·` U+00B7 MIDDLE DOT.
    MiddleDot,
}

impl AdmittedSymbolWord {
    /// The admitted word this whole text is, if any.
    fn of(text: &str) -> Option<Self> {
        match text {
            "\u{3001}" => Some(Self::IdeographicComma),
            "\u{FF0C}" => Some(Self::FullwidthComma),
            "\u{00B7}" => Some(Self::MiddleDot),
            _ => None,
        }
    }
}

/// Whether a character's Unicode general category is a Letter, Number or Mark.
/// The categories are listed rather than tested by `char::is_alphabetic`,
/// whose Alphabetic property also admits some symbols (circled letters).
fn is_lexical_character(character: char) -> bool {
    use unicode_general_category::GeneralCategory as Category;
    matches!(
        unicode_general_category::get_general_category(character),
        Category::UppercaseLetter
            | Category::LowercaseLetter
            | Category::TitlecaseLetter
            | Category::ModifierLetter
            | Category::OtherLetter
            | Category::DecimalNumber
            | Category::LetterNumber
            | Category::OtherNumber
            | Category::NonspacingMark
            | Category::SpacingMark
            | Category::EnclosingMark
    )
}

impl SpokenExtent {
    const fn precedes(&self, index: usize) -> bool {
        matches!(self, Self::Present { first, .. } if *first < index)
    }

    const fn follows(&self, index: usize) -> bool {
        matches!(self, Self::Present { last, .. } if *last > index)
    }
}

impl<'a> ProsodicWord<'a> {
    /// Measure once; private fields tie every fact to this immutable word.
    /// Each marker can then ask about both neighbors in constant time.
    pub(crate) fn of(word: &'a Word) -> Self {
        let mut spoken = SpokenExtent::Absent;
        let mut primary_stress_count = 0;
        let mut secondary_stress_count = 0;
        for (index, part) in word.lexical_parts().enumerate() {
            if let Some(text) = part.contribution().pronounced_text() {
                let these = SpokenCharacters::of(text);
                match &mut spoken {
                    SpokenExtent::Absent => {
                        spoken = SpokenExtent::Present {
                            first: index,
                            last: index,
                            characters: these,
                        };
                    }
                    SpokenExtent::Present {
                        last, characters, ..
                    } => {
                        *last = index;
                        *characters = characters.and(these);
                    }
                }
            }
            if let WordLeaf::Item(WordContent::StressMarker(marker)) = part.leaf() {
                match marker.marker_type {
                    WordStressMarkerType::Primary => primary_stress_count += 1,
                    WordStressMarkerType::Secondary => secondary_stress_count += 1,
                }
            }
        }
        Self {
            word,
            spoken,
            primary_stress_count,
            secondary_stress_count,
        }
    }

    /// Consume measured evidence and emit the existing prosodic diagnostics.
    /// The spoken extent already says whether the word is pronounced at all,
    /// so it is returned as the word-level evidence instead of measured again.
    pub(crate) fn check(self, errors: &impl ErrorSink) -> SpokenExtent {
        let Self {
            word,
            spoken,
            primary_stress_count,
            secondary_stress_count,
        } = self;
        let content = word.content();

        // E247: Only one primary stress per word
        if primary_stress_count > 1 {
            errors.report(
                ParseError::at_location(
                    ErrorCode::MultiplePrimaryStress,
                    word.location,
                    format!(
                        "Word has {primary_stress_count} primary stress markers, but only one is allowed"
                    ),
                )
                .with_suggestion("A word can have at most one primary stress (ˈ)"),
            );
        }

        // E250: Secondary stress requires primary stress
        if secondary_stress_count > 0 && primary_stress_count == 0 {
            errors.report(
                ParseError::at_location(
                    ErrorCode::SecondaryStressWithoutPrimary,
                    word.location,
                    "Word has secondary stress (ˌ) but no primary stress (ˈ)",
                )
                .with_suggestion(
                    "Secondary stress only makes sense when there is also a primary stress marker",
                ),
            );
        }

        // E244 carries a word-level span, not a pair-level span. Report once
        // for that immutable word, so longer runs cannot create duplicate fixes.
        if content.windows(2).any(|pair| {
            matches!(
                pair,
                [WordContent::StressMarker(_), WordContent::StressMarker(_)]
            )
        }) {
            errors.report(
                ParseError::at_location(
                    ErrorCode::ConsecutiveStressMarkers,
                    word.location,
                    "Multiple consecutive stress markers",
                )
                .with_suggestion(
                    "A syllable can only have one stress marker (primary ˈ or secondary ˌ)",
                ),
            );
        }

        // E245: spoken material with no letter, number or mark (a lone `-`)
        // is not a word. The walk that measured the extent classified it.
        if let SpokenExtent::Present {
            characters: SpokenCharacters::SymbolsOnly,
            ..
        } = spoken
        {
            errors.report(
                ParseError::at_location(
                    ErrorCode::StressNotBeforeSpokenMaterial,
                    word.location,
                    format!(
                        "Word '{}' contains no spoken material after markers are stripped",
                        word.raw_text()
                    ),
                )
                .with_suggestion(
                    "A word needs a letter, number or mark; transcribe it, or write xxx for an unintelligible word",
                ),
            );
        }

        // Positions are in the lexical walk's leaf order, the order the spoken
        // extent was measured in, so a shortening's body counts in place.
        for (i, part) in word.lexical_parts().enumerate() {
            let WordLeaf::Item(item) = part.leaf() else {
                continue;
            };
            if matches!(item, WordContent::StressMarker(_)) {
                // E245: Stress must be followed by spoken material
                let has_following_text = spoken.follows(i);

                if !has_following_text {
                    errors.report(
                        ParseError::at_location(
                            ErrorCode::StressNotBeforeSpokenMaterial,
                            word.location,
                            "Stress marker not followed by spoken material",
                        )
                        .with_suggestion(
                            "Stress markers (ˈ ˌ) must precede the syllable they mark",
                        ),
                    );
                }
            }

            // E246: Lengthening must be after spoken material
            if let WordContent::Lengthening(_) = item {
                let has_preceding_text = spoken.precedes(i);

                if !has_preceding_text {
                    errors.report(
                    ParseError::at_location(
                        ErrorCode::LengtheningNotAfterSpokenMaterial,
                        word.location,
                        "Lengthening marker (:) not after spoken material",
                    )
                    .with_suggestion(
                        "Lengthening marker (:) must follow the syllable it lengthens (e.g., bana:nas)",
                    ),
                );
                }
            }

            // E252: Syllable pause must be between spoken material
            if let WordContent::SyllablePause(_) = item {
                let has_preceding_text = spoken.precedes(i);
                let has_following_text = spoken.follows(i);

                if !has_preceding_text || !has_following_text {
                    errors.report(
                        ParseError::at_location(
                            ErrorCode::SyllablePauseNotBetweenSpokenMaterial,
                            word.location,
                            "Syllable pause marker (^) must be between spoken material",
                        )
                        .with_suggestion(
                            "Syllable pause (^) must occur between syllables (e.g., rhi^noceros)",
                        ),
                    );
                }
            }
        }
        spoken
    }
}
