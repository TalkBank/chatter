//! Curated CLAN CHECK error-number <-> chatter `ErrorCode` mapping, and the
//! canonical 1-161 CHECK message table.
//!
//! RECOVERED 2026-06-22 from the dormant `talkbank-clan` crate
//! (`src/commands/check/error_map.rs`), where it had been stranded by the
//! 2026-06-15 folder-move extraction. It is kept CHECK-*validity* data: the
//! single source of truth that maps chatter validation codes to the CLAN CHECK
//! numbers (1-161) defined in `check.cpp`. It REPLACES the parity audit's
//! former message-keyword heuristic, which guessed mappings by shared words and
//! so manufactured false "complete" verdicts (CHECK 126/127 were certified done
//! with no implementation).
//!
//! Direct links use the compiled Chatter code enum and const-admitted CHECK
//! numbers. The report groups the authored links once before joining them to
//! the external reference.
//!
//! # Divergences
//!
//! Not all CHECK errors have direct equivalents: some are obsolete (e.g. error
//! 96 "Word color is now illegal"), some are subsumed by chatter's parser-level
//! structural validation, and some conditions chatter handles differently.

use std::num::NonZeroU16;
use talkbank_model::errors::ErrorCode;

/// An admitted CHECK number and its statically checked canonical definition.
/// The pointer-sized handle retains its message without a second table lookup.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckErrorNumber(&'static CheckDefinition);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CheckDefinition {
    number: NonZeroU16,
    message: &'static str,
}

impl CheckDefinition {
    #[expect(
        clippy::panic,
        reason = "Only called by the const definition table, where an invalid literal must fail compilation"
    )]
    const fn literal(number: u16, message: &'static str) -> Self {
        let Some(number) = NonZeroU16::new(number) else {
            panic!("CHECK definitions start at one");
        };
        assert!(!message.is_empty(), "CHECK definitions require a message");
        Self { number, message }
    }
}

impl CheckErrorNumber {
    /// Admit an external number only when its canonical definition exists.
    pub const fn new(number: u16) -> Option<Self> {
        let Some(index) = number.checked_sub(1) else {
            return None;
        };
        let index = index as usize;
        if index < CHECK_DEFINITIONS.len() {
            Some(Self(&CHECK_DEFINITIONS[index]))
        } else {
            None
        }
    }

    /// The external CHECK integer carried by this admitted definition.
    pub const fn get(self) -> u16 {
        self.0.number.get()
    }

    /// Used only by the constant curated mapping below.
    #[expect(
        clippy::panic,
        reason = "Every call is in the constant table admitting curated CHECK numbers"
    )]
    const fn literal(number: u16) -> Self {
        match Self::new(number) {
            Some(number) => number,
            None => panic!("a curated mapping requires a declared CHECK definition"),
        }
    }
}

const fn checked_definitions(definitions: [CheckDefinition; 161]) -> [CheckDefinition; 161] {
    let mut index = 0;
    while index < definitions.len() {
        assert!(
            definitions[index].number.get() as usize == index + 1,
            "CHECK definitions must be complete and ordered"
        );
        index += 1;
    }
    definitions
}

macro_rules! check_definitions {
    ($($number:literal => $message:literal),+ $(,)?) => {
        static CHECK_DEFINITIONS: [CheckDefinition; 161] = checked_definitions([
            $(CheckDefinition::literal($number, $message)),+
        ]);
    };
}

/// Each curated direct link carries an admitted CHECK definition.
pub(crate) const DIRECT_MAPPINGS: &[(ErrorCode, CheckErrorNumber)] = &[
    // -- Structure errors --
    (ErrorCode::InvalidLineFormat, CheckErrorNumber::literal(1)), // Expected @, %, or *
    (
        ErrorCode::MissingColonAfterSpeaker,
        CheckErrorNumber::literal(2),
    ), // Missing ':' and argument
    (ErrorCode::SyntaxError, CheckErrorNumber::literal(8)),       // Expected @, %, *, TAB
    (ErrorCode::MissingSpeaker, CheckErrorNumber::literal(12)),   // Missing speaker name/role
    (ErrorCode::MissingTerminator, CheckErrorNumber::literal(21)), // Utterance delimiter expected
    // -- Header errors --
    (
        ErrorCode::MissingRequiredHeader,
        CheckErrorNumber::literal(6),
    ), // @Begin missing (approximate)
    (ErrorCode::MissingEndHeader, CheckErrorNumber::literal(7)), // @End missing
    (ErrorCode::MissingUTF8Header, CheckErrorNumber::literal(69)), // UTF8 header missing
    (ErrorCode::DuplicateHeader, CheckErrorNumber::literal(44)), // Content after @End / file must end with @End
    (ErrorCode::InvalidIDFormat, CheckErrorNumber::literal(143)), // @ID needs 10 fields
    (
        ErrorCode::EmptyParticipantsHeader,
        CheckErrorNumber::literal(12),
    ), // Missing speaker name
    (
        ErrorCode::InvalidParticipantRole,
        CheckErrorNumber::literal(15),
    ), // Illegal role
    (ErrorCode::InvalidDateFormat, CheckErrorNumber::literal(34)), // Illegal date
    (ErrorCode::InvalidAgeFormat, CheckErrorNumber::literal(153)), // Age format
    (
        ErrorCode::InvalidLanguageCode,
        CheckErrorNumber::literal(121),
    ), // Language code not found
    (ErrorCode::OrphanIDHeader, CheckErrorNumber::literal(60)),  // @ID missing
    (ErrorCode::UnmatchedBeginGem, CheckErrorNumber::literal(45)), // More @Bg than @Eg
    (ErrorCode::UnmatchedEndGem, CheckErrorNumber::literal(46)), // @Eg without @Bg
    (
        ErrorCode::MediaFilenameMismatch,
        CheckErrorNumber::literal(157),
    ), // Media name mismatch
    (ErrorCode::UnsupportedSex, CheckErrorNumber::literal(64)),  // Wrong gender
    (
        ErrorCode::UnsupportedSesValue,
        CheckErrorNumber::literal(144),
    ), // Illegal SES
    (
        ErrorCode::UnsupportedMediaType,
        CheckErrorNumber::literal(113),
    ), // Illegal media keyword
    // -- Header ordering (added since extraction; CLAN CHECK 125/126/127) --
    (ErrorCode::HeaderOutOfOrder, CheckErrorNumber::literal(125)), // @Options must follow @Participants
    (
        ErrorCode::IdHeaderOutOfOrder,
        CheckErrorNumber::literal(126),
    ), // @ID must immediately follow @Participants/@Options
    (
        ErrorCode::ConstantHeaderOutOfOrder,
        CheckErrorNumber::literal(127),
    ), // @Birth of/@Birthplace of/@L1 of must follow @ID
    // -- Bracket/delimiter matching --
    (ErrorCode::UnbalancedOverlap, CheckErrorNumber::literal(24)), // Unmatched <
    (ErrorCode::StrayOverlapEnd, CheckErrorNumber::literal(25)),   // Unmatched >
    (
        ErrorCode::UnmatchedContentAnnotationEnd,
        CheckErrorNumber::literal(23),
    ),
    (
        ErrorCode::UnmatchedUnderlineBegin,
        CheckErrorNumber::literal(22),
    ),
    (
        ErrorCode::UnmatchedUnderlineEnd,
        CheckErrorNumber::literal(23),
    ),
    (
        ErrorCode::UnmatchedLongFeatureBegin,
        CheckErrorNumber::literal(22),
    ),
    (
        ErrorCode::UnmatchedLongFeatureEnd,
        CheckErrorNumber::literal(23),
    ),
    (
        ErrorCode::UnmatchedNonvocalBegin,
        CheckErrorNumber::literal(22),
    ),
    (
        ErrorCode::UnmatchedNonvocalEnd,
        CheckErrorNumber::literal(23),
    ),
    // -- Word errors --
    (ErrorCode::IllegalDigits, CheckErrorNumber::literal(47)), // Numbers inside words
    // Primary correspondence is CLAN 48 (illegal characters). This code
    // ALSO surfaces CLAN 86's private-use / non-standard-Unicode word
    // condition (`is_nonstandard_unicode_word_char` in word/structure.rs,
    // grounded in the check_parity manifest as 86 -> E243); a generic
    // chatter code can cover several CLAN numbers, and the behavioral
    // manifest, not this name-level map, is authoritative on what fires.
    (
        ErrorCode::IllegalCharactersInWord,
        CheckErrorNumber::literal(48),
    ), // Illegal characters
    (
        ErrorCode::SemicolonOnMainTier,
        CheckErrorNumber::literal(48),
    ), // Modern CHAT forbids main-tier semicolons
    (ErrorCode::InvalidWordFormat, CheckErrorNumber::literal(48)), // Illegal word format
    (
        ErrorCode::MalformedWordContent,
        CheckErrorNumber::literal(48),
    ), // Malformed word
    (ErrorCode::MissingFormType, CheckErrorNumber::literal(48)),   // Missing special form marker
    (ErrorCode::InvalidFormType, CheckErrorNumber::literal(147)), // Undeclared form marker in depfile
    (
        ErrorCode::EmptySpokenContent,
        CheckErrorNumber::literal(155),
    ), // "(word)" -> use "0word"
    (
        ErrorCode::IllegalUntranscribed,
        CheckErrorNumber::literal(135),
    ), // Illegal use of xxx/yyy/www
    (ErrorCode::IllegalCurlyQuote, CheckErrorNumber::literal(138)), // Curly single quote -> ASCII apostrophe
    (ErrorCode::ConsecutiveCommas, CheckErrorNumber::literal(107)), // Only single commas allowed
    // -- Tier errors --
    (
        ErrorCode::DuplicateDependentTier,
        CheckErrorNumber::literal(40),
    ), // Duplicate code tiers
    (
        ErrorCode::OrphanedDependentTier,
        CheckErrorNumber::literal(39),
    ), // Code tier after header
    (ErrorCode::UnknownHeader, CheckErrorNumber::literal(17)), // Tier not declared in depfile
    (
        ErrorCode::UnsupportedDependentTier,
        CheckErrorNumber::literal(17),
    ), // Unknown dependent tier
    (ErrorCode::UnsupportedOption, CheckErrorNumber::literal(11)), // Symbol not in depfile
    // -- Temporal errors --
    (ErrorCode::InvalidMediaBullet, CheckErrorNumber::literal(89)), // Wrong chars in bullet
    (ErrorCode::InvalidTimestamp, CheckErrorNumber::literal(90)),   // Illegal time in bullet
    (ErrorCode::TimestampBackwards, CheckErrorNumber::literal(82)), // BEG > END
    (
        ErrorCode::TierBeginTimeNotMonotonic,
        CheckErrorNumber::literal(83),
    ), // BEG < prev BEG
    (
        ErrorCode::SpeakerSelfOverlap,
        CheckErrorNumber::literal(133),
    ), // Speaker self-overlap
    (ErrorCode::BulletOverlap, CheckErrorNumber::literal(84)),      // Cross-speaker bullet overlap
    (
        ErrorCode::SpeakerBulletSelfOverlap,
        CheckErrorNumber::literal(133),
    ), // Same-speaker bullet timing overlap
    (ErrorCode::BulletGap, CheckErrorNumber::literal(85)),          // Gap between tiers
    (ErrorCode::MissingBullet, CheckErrorNumber::literal(110)),     // Missing bullet (+c mode)
    // -- Tier alignment --
    (
        ErrorCode::MorCountMismatchTooFew,
        CheckErrorNumber::literal(140),
    ),
    (
        ErrorCode::MorCountMismatchTooMany,
        CheckErrorNumber::literal(140),
    ),
    (
        ErrorCode::MorTerminatorPresenceMismatch,
        CheckErrorNumber::literal(94),
    ),
    (
        ErrorCode::MorTerminatorValueMismatch,
        CheckErrorNumber::literal(94),
    ),
    // -- Mor/Gra structural --
    (ErrorCode::MorParseError, CheckErrorNumber::literal(134)), // Illegal, run "mor"
    (
        ErrorCode::InvalidMorphologyFormat,
        CheckErrorNumber::literal(134),
    ),
    // -- Retrace --
    (
        ErrorCode::StructuralOrderError,
        CheckErrorNumber::literal(119),
    ), // Retrace marker must be followed by material
    // -- Annotation errors --
    (ErrorCode::UnknownAnnotation, CheckErrorNumber::literal(48)), // Illegal character/unknown annotation
    (
        ErrorCode::SyllablePauseNotBetweenSpokenMaterial,
        CheckErrorNumber::literal(48),
    ), // Syllable pause misplacement
    (
        ErrorCode::TierValidationError,
        CheckErrorNumber::literal(87),
    ), // Malformed structure (generic tier error)
    (
        ErrorCode::GraInvalidHeadIndex,
        CheckErrorNumber::literal(87),
    ), // Malformed gra structure
    (ErrorCode::TreeParsingError, CheckErrorNumber::literal(48)), // CST traversal error -> illegal content
    // -- Formatting --
    (
        ErrorCode::UnbalancedQuotation,
        CheckErrorNumber::literal(117),
    ), // Character pairs
    (
        ErrorCode::UnbalancedCADelimiter,
        CheckErrorNumber::literal(117),
    ),
    (ErrorCode::NestedQuotation, CheckErrorNumber::literal(117)), // Quotation pairing issue
    // -- Replacement/annotation errors --
    (
        ErrorCode::ReplacementOnNonword,
        CheckErrorNumber::literal(141),
    ), // [: ...] preceded by only one word
    (
        ErrorCode::ReplacementContainsOmission,
        CheckErrorNumber::literal(158),
    ), // [: ...] has real word, not 0...
    (
        ErrorCode::ReplacementContainsUntranscribed,
        CheckErrorNumber::literal(158),
    ), // [: ...] has real word, not xxx
    (
        ErrorCode::ContentAnnotationParseError,
        CheckErrorNumber::literal(48),
    ), // Scoped annotation parse error
    (
        ErrorCode::EmptyParticipantRole,
        CheckErrorNumber::literal(12),
    ), // Missing speaker name/role
    // -- Misc --
    (ErrorCode::EmptyUtterance, CheckErrorNumber::literal(70)), // Expected text or "0"
    (ErrorCode::EmptyWordContent, CheckErrorNumber::literal(70)), // Word content is empty (subcase of 70)
    // NOTE: CLAN 86's private-use / non-standard-Unicode word condition is
    // surfaced at runtime as E243 IllegalCharactersInWord (see above), not
    // this code; this entry records E315's own name-level correspondence.
    (
        ErrorCode::InvalidControlCharacter,
        CheckErrorNumber::literal(86),
    ), // Re-enter using Unicode
    (ErrorCode::InvalidPostcode, CheckErrorNumber::literal(108)), // Postcodes before bullet
    (ErrorCode::SpeakerNotDefined, CheckErrorNumber::literal(18)), // Speaker not in participants
    (ErrorCode::UndeclaredSpeaker, CheckErrorNumber::literal(18)),
    (
        ErrorCode::DuplicateSpeakerDeclaration,
        CheckErrorNumber::literal(13),
    ), // Speaker declared twice in @Participants
    (
        ErrorCode::TrailingCommaInParticipants,
        CheckErrorNumber::literal(100),
    ), // Trailing comma at end of @Participants
];

/// The canonical CLAN CHECK message for a given error number, taken verbatim
/// from CLAN's `check_mess()` in `check.cpp`.
pub fn check_error_message(number: CheckErrorNumber) -> &'static str {
    number.0.message
}

check_definitions! {
    1 => "Expected characters are: @ or % or *.",
    2 => "Missing ':' character and argument.",
    3 => "Missing either TAB or SPACE character.",
    4 => "Found a space character instead of TAB character after Tier name.",
    5 => "Colon (:) character is illegal.",
    6 => "\"@Begin\" is missing at the beginning of the file.",
    7 => "\"@End\" is missing at the end of the file.",
    8 => "Expected characters are: @ % * TAB.",
    9 => "Tier name is longer than allowed.",
    10 => "Tier text is too long.",
    11 => "Symbol is not declared in the depfile.",
    12 => "Missing speaker name and/or role.",
    13 => "Duplicate speaker declaration.",
    14 => "Spaces before tier code.",
    15 => "Illegal role.",
    16 => "Illegal use of extended characters in speaker names.",
    17 => "Tier is not declared in depfile file.",
    18 => "Speaker is not specified in a participants list.",
    19 => "Illegal use of delimiter in a word.",
    20 => "Undeclared suffix in depfile.",
    21 => "Utterance delimiter expected.",
    22 => "Unmatched [ found on the tier.",
    23 => "Unmatched ] found on the tier.",
    24 => "Unmatched < found on the tier.",
    25 => "Unmatched > found on the tier.",
    26 => "Unmatched { found on the tier.",
    27 => "Unmatched } found on the tier.",
    28 => "Unmatched ( found on the tier.",
    29 => "Unmatched ) found on the tier.",
    30 => "Text is illegal.",
    31 => "Missing text after the colon.",
    32 => "Code is not declared in depfile.",
    33 => "Either illegal date or time or symbol is not declared in depfile.",
    34 => "Illegal date representation.",
    35 => "Illegal time representation.",
    36 => "Utterance delimiter must be at the end of the utterance.",
    37 => "Undeclared prefix.",
    38 => "Numbers should be written out in words.",
    39 => "Code tier must NOT follow header tier.",
    40 => "Duplicate code tiers per one main tier are NOT allowed.",
    41 => "Parentheses around words are illegal.",
    42 => "Use either \"&\" or \"()\", but not both.",
    43 => "The file must start with \"@Begin\" tier.",
    44 => "The file must end with \"@End\" tier.",
    45 => "There were more @Bg than @Eg tiers found.",
    46 => "This @Eg does not have matching @Bg.",
    47 => "Numbers are not allowed inside words.",
    48 => "Illegal character(s) found.",
    49 => "Upper case letters are not allowed inside a word.",
    50 => "Redundant utterance delimiter.",
    51 => "Expected [ ]; < > should be followed by [ ].",
    52 => "This item must be preceded by text.",
    53 => "Only one \"@Begin\" can be in a file.",
    54 => "Only one \"@End\" can be in a file.",
    55 => "Unmatched ( found in the word.",
    56 => "Unmatched ) found in the word.",
    57 => "Please add space between word and pause symbol.",
    58 => "Tier name is longer than 8 characters.",
    59 => "Expected second character of pair.",
    60 => "\"@ID:\" tier is missing in the file.",
    61 => "\"@Participants:\" tier is expected here.",
    62 => "Missing language information.",
    63 => "Missing Corpus name.",
    64 => "Wrong gender information (Choose: female or male).",
    65 => "This item can not be followed by the next symbol.",
    66 => "Illegal character in a word.",
    67 => "This item must be followed by text.",
    68 => "PARTICIPANTS TIER IS MISSING \"CHI Target_Child\".",
    69 => "The UTF8 header is missing.",
    70 => "Expected either text or \"0\" on this tier.",
    71 => "This item must be before pause (#).",
    72 => "This item must precede the utterance delimiter or CA delimiter.",
    73 => "This item must be preceded by text or '0'.",
    74 => "Only one tab after ':' is allowed.",
    75 => "This item must follow after utterance delimiter.",
    76 => "Only one letter is allowed with '@l'.",
    77 => "\"@Languages:\" tier is expected here.",
    78 => "This item must be used at the beginning of tier.",
    79 => "Only one occurrence of | symbol per word is allowed.",
    80 => "There must be at least one occurrence of '|'.",
    81 => "Bullet must follow utterance delimiter or be followed by end-of-line.",
    82 => "BEG mark of bullet must be smaller than END mark.",
    83 => "Current BEG time is smaller than previous tier BEG time.",
    84 => "Current BEG time is smaller than previous tier END time.",
    85 => "Gap found between current BEG time and previous tier END time.",
    86 => "Illegal character. Please re-enter it using Unicode standard.",
    87 => "Malformed structure.",
    88 => "Illegal use of compounds and special form markers.",
    89 => "Missing or extra or wrong characters found in bullet.",
    90 => "Illegal time representation inside a bullet.",
    91 => "Blank lines are not allowed.",
    92 => "This item must be followed by space or end-of-line.",
    93 => "This item must be preceded by SPACE.",
    94 => "Mismatch of speaker and %mor: utterance delimiters.",
    95 => "Illegal use of capitalized words in compounds.",
    96 => "Word color is now illegal.",
    97 => "Illegal character inside parentheses.",
    98 => "Space is not allowed in media file name inside bullets.",
    99 => "Extension is not allowed at the end of media file name.",
    100 => "Commas at the end of PARTICIPANTS tier are not allowed.",
    101 => "This item must be followed or preceded by text.",
    102 => "Italic markers are no longer legal in CHAT.",
    103 => "Illegal use of both CA and IPA on \"@Options:\" tier.",
    104 => "Please select \"CAfont\" or \"Ascender Uni Duo\" font for CA file.",
    105 => "Please select \"Charis SIL\" font for IPA file.",
    106 => "The whole code must be on one line.",
    107 => "Only single commas are allowed in tier.",
    108 => "All postcodes must precede final bullet.",
    109 => "Postcodes are not allowed on dependent tiers.",
    110 => "No bullet found on this tier.",
    111 => "Illegal pause format. Pause has to have '.'.",
    112 => "Missing @Media tier with media file name in headers section.",
    113 => "Illegal keyword, use \"audio\", \"video\" or look in depfile.cut.",
    114 => "Add media type after the media file name on @Media tier.",
    115 => "Old bullets format found. Please run \"fixbullets\".",
    116 => "Specifying Font for individual lines is illegal.",
    117 => "This character must be used in pairs.",
    118 => "Utterance delimiter must precede final bullet.",
    119 => "Missing word after code.",
    120 => "Please use three letter language code.",
    121 => "Language code not found in ISO-639 file.",
    122 => "Language on @ID tier is not defined on \"@Languages:\" header tier.",
    123 => "Illegal character found in tier text.",
    124 => "Please remove \"unlinked\" from @Media header.",
    125 => "\"@Options\" header must immediately follow \"@Participants:\" header.",
    126 => "\"@ID\" header must immediately follow \"@Participants:\" or \"@Options\" header.",
    127 => "Header must follow \"@ID:\" or \"@Birth of\" or \"@Birthplace of\" or \"@L1 of\" header.",
    128 => "Unmatched \u{2039} found on the tier.",
    129 => "Unmatched \u{203A} found on the tier.",
    130 => "Unmatched \u{3014} found on the tier.",
    131 => "Unmatched \u{3015} found on the tier.",
    132 => "Tabs should only be used to mark the beginning of lines.",
    133 => "BEG time is smaller than same speaker's previous END time.",
    134 => "This item is illegal. Please run \"mor\" command on this data.",
    135 => "This item is illegal.",
    136 => "Unmatched \u{201C} found on the tier.",
    137 => "Unmatched \u{201D} found on the tier.",
    138 => "Special quote U2019 must be replaced by single quote (').",
    139 => "Special quote U2018 must be replaced by single quote (').",
    140 => "Tier \"%MOR:\" does not link in size to its speaker tier.",
    141 => "[: ...] has to be preceded by only one word and nothing else.",
    142 => "Speaker's role on @ID tier does not match role on @Participants: tier.",
    143 => "The @ID line needs 10 fields.",
    144 => "Either illegal SES field value or symbol is not declared in depfile.",
    145 => "This intonational marker should be outside paired markers.",
    146 => "The &= symbol must include some code after '=' character.",
    147 => "Undeclared special form marker in depfile.",
    148 => "Space character is not allowed before comma(,) character on \"@Media:\" header.",
    149 => "Illegal character located between a word and [...] code.",
    150 => "Illegal item located between a word and [...] code.",
    151 => "This word has only repetition segments.",
    152 => "Language is not defined on \"@Languages:\" header tier.",
    153 => "Age's month or day are missing initial zero.",
    154 => "Please add \"unlinked\" to @Media header.",
    155 => "Please use \"0word\" instead of \"(word)\".",
    156 => "Please replace ,, with special character.",
    157 => "Media file name has to match datafile name.",
    158 => "[: ...] has to have real word, not 0... or &... or xxx.",
    159 => "Pause markers should appear after retrace markers.",
    160 => "Space character is not allowed after '<' or before '>' character.",
    161 => "Space character is required before '[' code item.",
}
