//! Core `%mor` lexical/morphological atom types.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Part_of_Speech>

use std::borrow::Cow;
use std::sync::Arc;

use smallvec::SmallVec;

use crate::SpanShift;
use crate::model::SemanticEq;
use crate::model::semantic_diff::{
    SemanticDiff, SemanticDiffContext, SemanticDiffKind, SemanticDiffReport, SemanticPath,
};

/// Part-of-speech category (e.g., `noun` for noun, `verb` for verb, `pron` for pronoun),
/// with any colon-separated subcategories (`n:prop`, `pro:sub`).
///
/// Admitted: ASCII letters and digits in nonempty parts
/// joined by single colons (`noun`, `n:prop`, `L2`, `NOUN`), the symbol
/// registry's positive class (`mor_pos_part_symbols` and
/// `mor_pos_separator_symbols` in `spec/symbols`). Both parsers lex a part
/// of speech by that same class, and every route in (a parser, a producer,
/// JSON, a compile-time literal) meets the one check in [`PosCategory::new`].
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Part_of_Speech>
///
/// ## Memory Optimization
///
/// This type uses `Arc<str>` with interning for memory efficiency:
/// - All categories are interned through a global interner
/// - Common categories (noun, verb, pron, det, etc.) are pre-populated on first use
/// - Cloning is O(1) (atomic reference count increment)
/// - Multiple occurrences of the same category share a single Arc
///
/// This reduces memory usage by 5-30MB for large corpora with extensive %mor tiers.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, ::talkbank_derive::SemanticEq, ::talkbank_derive::SpanShift,
)]
pub struct PosCategory(Arc<str>);

crate::string_newtype_read_impls!(PosCategory);

/// The schema admits exactly what [`PosCategory::new`] admits.
impl schemars::JsonSchema for PosCategory {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PosCategory".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A %mor part of speech: ASCII letters and digits in nonempty parts joined by single colons (noun, n:prop).",
            "pattern": crate::generated::symbol_sets::MOR_POS_PATTERN
        })
    }
}

/// Why text cannot be a `%mor` part of speech.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PosCategoryRefusal {
    /// The text is empty.
    #[error("a %mor part of speech cannot be empty")]
    Empty,
    /// An ASCII character that is not a letter, a digit or the colon
    /// (`n_x`, `n*x`, `no;un`, a space, a control character).
    #[error("a %mor part of speech holds only ASCII letters, digits and colons, not {0:?}")]
    Reserved(char),
    /// A character outside ASCII (`nóun`, an emoji, a no-break space).
    #[error("a %mor part of speech holds only ASCII letters, digits and colons")]
    NonAscii,
    /// A colon with nothing on one side (`n:`, `n::x`, `:n`): a colon
    /// separates two nonempty parts, the head and each subcategory (CLAN
    /// CHECK's errors 65 and 11).
    #[error("a colon in a %mor part of speech separates two nonempty parts")]
    EmptyColonPart,
}

impl sealed::Sealed for PosCategoryRefusal {}

impl LexedMorRefusal for PosCategoryRefusal {
    /// The lexers read a part of speech by the registry's class, as this type
    /// does, so a class refusal is the parser and model disagreeing. The colon
    /// rule is structure no class states, so its refusal is the transcript's.
    fn into_lexed_diagnostic(self, word: crate::Span) -> crate::ParseError {
        let cause = match self {
            Self::Empty | Self::Reserved(_) | Self::NonAscii => LexedCause::ClassDisagreement,
            Self::EmptyColonPart => LexedCause::Structure,
        };
        lexed_diagnostic(cause, "part of speech", &self, word)
    }
}

impl PosCategory {
    /// Admit `text` as a part of speech.
    ///
    /// # Errors
    /// [`PosCategoryRefusal`] when it is empty, holds a character other than
    /// an ASCII letter, digit or colon, or has a colon with nothing on one
    /// side.
    pub fn new(text: impl AsRef<str>) -> Result<Self, PosCategoryRefusal> {
        let text = text.as_ref();
        admit_pos(text)?;
        Ok(Self(crate::model::pos_interner().intern(text)))
    }

    /// The coarse category head: the text before the first `:`.
    ///
    /// CHAT POS tags may carry colon-separated subcategory
    /// refinements (`n:prop`, `det:art`, `pro:poss:det`); the model
    /// stores the full tag as one interned string and consumers
    /// decompose it where the boundary matters (UD UPOS mapping,
    /// the head/subtype split that downstream consumers rely on).
    /// For an unrefined tag (`n`) this returns the whole tag.
    ///
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Part_of_Speech>
    #[must_use]
    pub fn category(&self) -> PosHead<'_> {
        PosHead(match self.0.split_once(MOR_POS_SEPARATOR) {
            Some((head, _refinements)) => head,
            None => &self.0,
        })
    }

    /// The subcategory refinements: each colon-separated segment
    /// after [`Self::category`], in order. Empty for an unrefined
    /// tag (`n`); yields `prop` for `n:prop` and `poss`, `det` for
    /// `pro:poss:det`.
    ///
    /// No segment is ever empty: [`Self::new`] refuses a colon with
    /// nothing on one side (`n:`, `n::x`, `:n`).
    pub fn subcategories(&self) -> impl Iterator<Item = PosSubcategory<'_>> {
        self.0.split(MOR_POS_SEPARATOR).skip(1).map(PosSubcategory)
    }
}

use crate::generated::symbol_sets::MOR_POS_SEPARATOR;

/// The head of a part of speech, before its first colon (`n` of `n:prop`).
/// Nonempty, since only [`PosCategory::category`] makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PosHead<'pos>(&'pos str);

/// One subcategory of a part of speech, between colons (`prop` of
/// `n:prop`). Nonempty, since only [`PosCategory::subcategories`] makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PosSubcategory<'pos>(&'pos str);

/// The text accessors and comparisons both views share.
macro_rules! pos_part_view {
    ($name:ident) => {
        impl<'pos> $name<'pos> {
            /// The part's text.
            #[must_use]
            pub const fn as_str(self) -> &'pos str {
                self.0
            }
        }
        impl PartialEq<&str> for $name<'_> {
            fn eq(&self, other: &&str) -> bool {
                self.0 == *other
            }
        }
        impl std::fmt::Display for $name<'_> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.0)
            }
        }
    };
}
pos_part_view!(PosHead);
pos_part_view!(PosSubcategory);

/// The one admission of a part of speech, shared by [`PosCategory::new`] at
/// run time and [`PosCategoryLiteral::new`] in a constant: nonempty, every
/// byte an ASCII letter or digit (the registry's `is_mor_pos_part_byte`, a
/// generated `const fn`) or the colon, and a colon only between two nonempty
/// parts.
///
/// The class is ASCII, so this is a byte test: a byte outside
/// ASCII is refused before any character would need decoding. One pass
/// checks each byte and walks the colons.
const fn admit_pos(text: &str) -> Result<(), PosCategoryRefusal> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(PosCategoryRefusal::Empty);
    }
    let mut walk = PartWalk::<{ MOR_POS_SEPARATOR }>::START;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if !byte.is_ascii() {
            return Err(PosCategoryRefusal::NonAscii);
        }
        let character = byte as char;
        if !(crate::generated::symbol_sets::is_mor_pos_part_byte(byte)
            || character == MOR_POS_SEPARATOR)
        {
            return Err(PosCategoryRefusal::Reserved(character));
        }
        walk = match walk.step(character) {
            Ok(next) => next,
            Err(EmptyPart) => return Err(PosCategoryRefusal::EmptyColonPart),
        };
        at += 1;
    }
    match walk.finish() {
        Ok(()) => Ok(()),
        Err(EmptyPart) => Err(PosCategoryRefusal::EmptyColonPart),
    }
}

/// A part of speech checked when the program is compiled: the route for a
/// producer that writes a fixed set of tags (`noun`, `cm`, `L2`, `n:let`).
///
/// Build one with [`crate::pos_category!`], which evaluates the check in a
/// `const` item, so a literal the part-of-speech rules refuse is a compile
/// error and the producer has no refusal path at run time. It converts to a
/// [`PosCategory`] infallibly (`PosCategory::from`), interning then as
/// `PosCategory::new` does. The check is [`PosCategory::new`]'s own, not a
/// copy.
///
/// ```
/// use talkbank_model::model::{PosCategory, PosCategoryLiteral};
/// use talkbank_model::pos_category;
///
/// const NOUN: PosCategoryLiteral = pos_category!("noun");
/// assert_eq!(PosCategory::from(NOUN).as_str(), "noun");
/// assert_eq!(PosCategory::from(pos_category!("n:let")).category(), "n");
/// ```
///
/// A refused literal does not compile:
///
/// ```compile_fail
/// const BAD: talkbank_model::model::PosCategoryLiteral = talkbank_model::pos_category!("n:");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PosCategoryLiteral(&'static str);

impl PosCategoryLiteral {
    /// Admit a static text as a part of speech. A `const fn`: in a constant,
    /// through [`crate::pos_category!`], a refusal fails compilation.
    ///
    /// # Errors
    /// [`PosCategoryRefusal`], exactly as [`PosCategory::new`] refuses.
    pub const fn new(text: &'static str) -> Result<Self, PosCategoryRefusal> {
        match admit_pos(text) {
            Ok(()) => Ok(Self(text)),
            Err(refusal) => Err(refusal),
        }
    }

    /// The admitted text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Infallible: the literal was admitted by the same check `new` runs.
impl From<PosCategoryLiteral> for PosCategory {
    fn from(literal: PosCategoryLiteral) -> Self {
        Self(crate::model::pos_interner().intern(literal.0))
    }
}

/// A [`PosCategoryLiteral`] checked at compile time: `pos_category!("noun")`.
///
/// Expands to a `const` item, so the check runs during compilation and a
/// refused literal (`pos_category!("n:")`) is a compile error naming it.
/// There is no run-time path to the refusal.
#[macro_export]
macro_rules! pos_category {
    ($text:literal) => {{
        // The panic is evaluated only while compiling this constant: it is
        // how a refused literal becomes a compile error.
        #[allow(
            clippy::panic,
            reason = "const evaluation: a refused literal fails to compile"
        )]
        const LITERAL: $crate::model::PosCategoryLiteral =
            match $crate::model::PosCategoryLiteral::new($text) {
                Ok(literal) => literal,
                Err(_) => panic!(concat!("not an admissible %mor part of speech: ", $text)),
            };
        LITERAL
    }};
}

/// Written as the bare category, borrowed: no allocation per word.
impl serde::Serialize for PosCategory {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

/// Read through [`PosCategory::new`], the one admission, from a borrowed
/// string where the format can lend one.
impl<'de> serde::Deserialize<'de> for PosCategory {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PosVisitor;
        impl serde::de::Visitor<'_> for PosVisitor {
            type Value = PosCategory;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a %mor part of speech")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<PosCategory, E> {
                PosCategory::new(text).map_err(E::custom)
            }
        }
        deserializer.deserialize_str(PosVisitor)
    }
}

impl std::borrow::Borrow<str> for PosCategory {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// Morphological stem/lemma (e.g., `go`, `run`, `child`).
///
/// Admitted: nonempty, its first character not one the symbol registry
/// reserves for a lemma's start, no later character a `%mor` delimiter,
/// whitespace or a control character (`mor_lemma_forbidden_*` in
/// `spec/symbols`), the same classes both parsers lex a lemma by, and a comma
/// only between two nonempty parts. So a stem cannot carry `|`, `-`, `~`, `+` or a
/// space into a `%mor` item, and every route in (a parser, a producer, JSON)
/// meets the one check in [`MorStem::new`].
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
///
/// ## Memory Optimization
///
/// Stems are interned through a global interner, pre-populated with common
/// stems (the, a, be, have, do, etc.), so cloning is an atomic reference count
/// increment and equal stems share one allocation.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, ::talkbank_derive::SemanticEq, ::talkbank_derive::SpanShift,
)]
pub struct MorStem(Arc<str>);

crate::string_newtype_read_impls!(MorStem);

/// The schema admits exactly what [`MorStem::new`] admits.
impl schemars::JsonSchema for MorStem {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "MorStem".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A %mor stem: no %mor delimiter, whitespace or control character, a first character no CHAT marker, and a comma only between two nonempty parts.",
            "pattern": crate::generated::symbol_sets::MOR_STEM_PATTERN
        })
    }
}

/// Why text cannot be a `%mor` stem.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MorStemRefusal {
    /// The text is empty.
    #[error("a %mor stem cannot be empty")]
    Empty,
    /// The first character is one a stem may hold only later, or never.
    #[error("a %mor stem cannot start with {0:?}")]
    ReservedFirst(char),
    /// A later character is a %mor delimiter or whitespace.
    #[error("a %mor stem cannot contain {0:?}")]
    Reserved(char),
    /// A comma with nothing after it (`a,,b`, `a,`): a comma separates two
    /// nonempty parts. A leading comma is `ReservedFirst`.
    #[error("a comma in a %mor stem separates two nonempty parts")]
    EmptyCommaPart,
}

impl sealed::Sealed for MorStemRefusal {}

impl LexedMorRefusal for MorStemRefusal {
    /// The lexers read a lemma by the registry's lemma classes, as this type
    /// does, so a class refusal is the parser and model disagreeing. The comma
    /// rule is structure no class states, so its refusal is the transcript's.
    fn into_lexed_diagnostic(self, word: crate::Span) -> crate::ParseError {
        let cause = match self {
            Self::Empty | Self::ReservedFirst(_) | Self::Reserved(_) => {
                LexedCause::ClassDisagreement
            }
            Self::EmptyCommaPart => LexedCause::Structure,
        };
        lexed_diagnostic(cause, "lemma", &self, word)
    }
}

/// Keeps [`LexedMorRefusal`] to the refusals this module classifies.
mod sealed {
    /// Implemented only for this module's refusal types.
    pub trait Sealed {}
}

/// A refusal of a `%mor` part a parser has lexed (a part of speech, a lemma
/// or a word's features), turned into the one diagnostic it deserves.
///
/// Every refusal is classified once, here, by its own variant: a refusal of a
/// character class the lexers share with the model means the lexer and the
/// model disagree, a parser fault (E342); a refusal of structure no class
/// states (a colon or comma with an empty side, a keyed feature's shape) is
/// the transcript's, an unreadable item (E702). The refusal is consumed and
/// the E702 is built nowhere else, so a class refusal cannot be reported as
/// the transcript's fault.
pub trait LexedMorRefusal: sealed::Sealed {
    /// The diagnostic for this refusal of a part lexed in the word at `word`.
    fn into_lexed_diagnostic(self, word: crate::Span) -> crate::ParseError;
}

/// Admit a lexed `%mor` part, or report its refusal's one diagnostic: the
/// route both parsers take for a part of speech, a lemma and features.
pub fn admit_lexed<T, R: LexedMorRefusal>(
    admitted: Result<T, R>,
    word: crate::Span,
    errors: &(impl crate::ErrorSink + ?Sized),
) -> crate::ParseOutcome<T> {
    match admitted {
        Ok(part) => crate::ParseOutcome::parsed(part),
        Err(refusal) => {
            errors.report(refusal.into_lexed_diagnostic(word));
            crate::ParseOutcome::rejected()
        }
    }
}

/// Whose fault a lexed part's refusal is: see [`LexedMorRefusal`].
#[derive(Clone, Copy)]
enum LexedCause {
    /// The lexer's class and the model's disagree.
    ClassDisagreement,
    /// The transcript's structure is refused.
    Structure,
}

/// The diagnostic for `refusal` of the lexed `part`, by its `cause`.
fn lexed_diagnostic(
    cause: LexedCause,
    part: &str,
    refusal: &impl std::fmt::Display,
    word: crate::Span,
) -> crate::ParseError {
    match cause {
        LexedCause::Structure => unreadable_mor_item(word, refusal, PART_SHAPE_HELP),
        LexedCause::ClassDisagreement => crate::ParseError::new(
            crate::ErrorCode::MissingRequiredElement,
            crate::DiagnosticLocation::new(word),
            None,
            format!(
                "parser fault: a lexed %mor {part} is not admissible (lexer and model classes disagree): {refusal}"
            ),
        ),
    }
}

/// The help for an item whose parts were lexed but whose structure was
/// refused: what the refused shapes look like when written right.
const PART_SHAPE_HELP: &str = "A keyed feature (Number=Plur) holds only letters after '=', with \
     commas between them (Int,Rel), and comes last in its word; write other features flat \
     (-Plur, -S1); a comma, or a colon in a part of speech, joins two nonempty parts";

/// The help for an item no parser could lex: the shape every item has.
const ITEM_SHAPE_HELP: &str = "A %mor item is a part of speech, a pipe and a lemma (n|dog, \
     pro:sub|I), with optional features (-Plur, -Number=Plur) and clitics joined by '~'; a \
     part of speech is ASCII letters and digits, with single colons between subcategories";

/// The one E702 (an unreadable `%mor` item), so both parser backends share
/// its code and wording. It is reached from exactly two routes: a structure
/// refusal of a part a parser lexed ([`lexed_diagnostic`]) and an item no
/// parser could lex at all ([`unlexed_mor_item`]). `help` is what each route
/// can say about the fix.
fn unreadable_mor_item(
    word: crate::Span,
    refusal: &impl std::fmt::Display,
    help: &'static str,
) -> crate::ParseError {
    crate::ParseError::new(
        crate::ErrorCode::InvalidMorphologyFormat,
        crate::DiagnosticLocation::new(word),
        None,
        format!("Unreadable %mor item: {refusal}"),
    )
    .with_suggestion(help)
}

/// Why an unlexed item is unreadable, as its E702 message says it: the
/// item's text, quoted, and the shape an item has. Both parsers hand over
/// the whole whitespace-delimited item (Tree-sitter widens its recovery
/// stretch to it), so the two quote the same text.
struct UnlexedItem<'source>(&'source str);

impl std::fmt::Display for UnlexedItem<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the text '{}' does not form an item (a part of speech, a pipe and a lemma)",
            self.0
        )
    }
}

/// The diagnostic for a `%mor` item that a parser could not lex as an item
/// at all: its source at `item` does not form a part of speech, a pipe and a
/// lemma (a character outside the part-of-speech class as in `n_x|dog`, no
/// pipe, a second pipe, a comma lemma, a clitic joiner with nothing after it).
///
/// `item` is the whole whitespace-delimited item and `text` its source.
/// Each backend finds such an item its own way, and both name it here, so
/// the code, the wording and the span are one decision: Tree-sitter's CST
/// recovery classifier calls it for the item holding a recovery ERROR inside
/// a `%mor` tier, and re2c for an item of its `%mor` body whose tokens are
/// not an item's (a lexer error token among them). An item that does lex but whose
/// parts the model refuses goes through [`admit_lexed`] instead, which ends in
/// the same E702.
#[must_use]
pub fn unlexed_mor_item(item: crate::Span, text: &str) -> crate::ParseError {
    unreadable_mor_item(item, &UnlexedItem(text), ITEM_SHAPE_HELP)
}

/// The diagnostic for a `%mor` body that ends without its terminator
/// (`%mor:\tpro|I v|want`): E305, the code a main tier without one gets.
///
/// `body` is the body from its first item to its last. Both backends name
/// the fault here: Tree-sitter when its `%mor` contents have no terminator
/// slot, and re2c when its body reader reaches the line's end with every
/// item read and no terminator, so the code, wording and span are one
/// decision. Any other fault of a body's structure (a terminator glued to an
/// item, anything after the terminator) stays the body's E316.
#[must_use]
pub fn unterminated_mor_body(body: crate::Span) -> crate::ParseError {
    crate::ParseError::at_span(
        crate::ErrorCode::MissingTerminator,
        body,
        "%mor tier is missing a terminator",
    )
    .with_suggestion("End the %mor tier with the terminator of its main tier, such as . ? or !")
}

impl MorStem {
    /// Admit `text` as a stem.
    ///
    /// # Errors
    /// [`MorStemRefusal`] when it is empty or holds a reserved character.
    pub fn new(text: impl AsRef<str>) -> Result<Self, MorStemRefusal> {
        let text = text.as_ref();
        let mut characters = text.chars();
        let first = characters.next().ok_or(MorStemRefusal::Empty)?;
        if !crate::generated::symbol_sets::is_mor_lemma_first_char(first) {
            return Err(MorStemRefusal::ReservedFirst(first));
        }
        // The walk starts at its start state and steps over every character,
        // the first included; the first-character class excludes the comma,
        // so a leading comma is `ReservedFirst`, never a walk refusal.
        let mut comma = PartWalk::<','>::START
            .step(first)
            .map_err(|EmptyPart| MorStemRefusal::ReservedFirst(first))?;
        for character in characters {
            if !crate::generated::symbol_sets::is_mor_lemma_rest_char(character) {
                return Err(MorStemRefusal::Reserved(character));
            }
            comma = comma
                .step(character)
                .map_err(|EmptyPart| MorStemRefusal::EmptyCommaPart)?;
        }
        comma
            .finish()
            .map_err(|EmptyPart| MorStemRefusal::EmptyCommaPart)?;
        Ok(Self(crate::model::stem_interner().intern(text)))
    }

    /// A linkage's stem, from the transcript's written parts joined by `_`
    /// (`Santa_Claus`), never from a model's lemma string. Only a word whose
    /// every join is a linkage yields a [`crate::model::Linkage`], so a
    /// compound cannot become `ice_cream`.
    ///
    /// # Errors
    /// [`MorStemRefusal`] when a part holds a character a stem cannot.
    pub fn from_linkage(linkage: &crate::model::Linkage<'_>) -> Result<Self, MorStemRefusal> {
        Self::new(linkage.spelling())
    }
}

/// A stem spelled only from ASCII lowercase letters (the sanitizer's
/// `lemmaa`), with no refusal to handle: every such letter is in both lemma
/// classes, checked below when this crate compiles, and a stem made only of
/// letters holds no comma, so the comma rule cannot refuse it either.
impl From<crate::model::AsciiLowercaseText> for MorStem {
    fn from(text: crate::model::AsciiLowercaseText) -> Self {
        Self(crate::model::stem_interner().intern(text.as_str()))
    }
}

/// The proof behind `From<AsciiLowercaseText> for MorStem`: every ASCII
/// lowercase letter may start and continue a stem under the registry's
/// generated lemma classes. A registry change refusing one fails the build.
const _: () = {
    let letters = crate::model::AsciiLowercase::ALL;
    let mut at = 0;
    while at < letters.len() {
        let letter = letters[at].as_char();
        assert!(
            crate::generated::symbol_sets::is_mor_lemma_first_char(letter)
                && crate::generated::symbol_sets::is_mor_lemma_rest_char(letter),
            "an ASCII lowercase letter must be admissible anywhere in a %mor stem"
        );
        at += 1;
    }
};

/// Written as the bare stem, borrowed: no allocation per stem.
impl serde::Serialize for MorStem {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

/// Read through [`MorStem::new`], the one admission, from a borrowed string
/// where the format can lend one.
impl<'de> serde::Deserialize<'de> for MorStem {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StemVisitor;
        impl serde::de::Visitor<'_> for StemVisitor {
            type Value = MorStem;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a %mor stem")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<MorStem, E> {
                MorStem::new(text).map_err(E::custom)
            }
        }
        deserializer.deserialize_str(StemVisitor)
    }
}

impl std::borrow::Borrow<str> for MorStem {
    fn borrow(&self) -> &str {
        &self.0
    }
}

// =============================================================================
// %mor features: one written feature, and the list a word carries
// =============================================================================
//
// A `%mor` word is `POS|lemma` followed by zero or more `-feature`s. A feature
// is written in one of two shapes:
//
// - flat, a bare value: `Plur`, `S1`, `Int,Rel` (digits and commas allowed);
// - keyed, `key=value`: `Number=Plur`, `PronType=Int,Rel`, where the value is
//   letters and commas only.
//
// CLAN CHECK refuses a keyed value holding anything else (`Person=1`), and
// refuses any feature after a keyed one (`Mood=Ind-Polarity=Pos`,
// `Number=Sing-Plur`), so a word holds at most one keyed feature and it is
// the last. Both facts live in the types below rather than in a validator:
// `FlatFeature` and `KeyedFeature` are the only ways to hold a feature, each
// built by one fallible constructor, and `MorFeatures` keeps the flat ones in
// a list and the keyed one in a single last slot, so a keyed feature in the
// middle cannot be represented at all.

/// Why text cannot be a flat `%mor` feature.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FlatFeatureRefusal {
    /// A feature with no text (`dog--Plur`).
    #[error("a %mor feature cannot be empty")]
    Empty,
    /// A character that delimits `%mor` items or their parts (`. ? | + ~ -`)
    /// or whitespace. The parsers never deliver one; JSON and Rust callers
    /// could, and the written item would then read back differently.
    #[error("a %mor feature cannot contain {0:?}")]
    Reserved(char),
    /// An equals sign in text built as a flat feature, which would read back
    /// as a keyed one. Only [`FlatFeature::new`] can see one:
    /// [`MorFeature::from_written`] reads an equals sign as the key's end.
    #[error("a flat %mor feature cannot contain '=' (at byte {byte_offset})")]
    EqualsInFlat {
        /// The first equals sign's UTF-8 byte offset.
        byte_offset: usize,
    },
    /// A comma with nothing on one side (`Int,,Rel`, `,Int`, `Int,`): a comma
    /// separates two nonempty parts.
    #[error("a comma in a %mor feature separates two nonempty parts")]
    EmptyCommaPart,
}

/// Why a key and value cannot be a keyed `%mor` feature.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum KeyedFeatureRefusal {
    /// `=Plur`: nothing before the equals sign.
    #[error("a keyed %mor feature needs a key before '='")]
    EmptyKey,
    /// A `%mor` delimiter or whitespace in the key.
    #[error("a %mor feature key cannot contain {0:?}")]
    KeyReserved(char),
    /// An equals sign in a key, which would move part of the key into the
    /// value on readback. Only [`KeyedFeature::new`], which takes the key
    /// apart from the value, can see one: [`MorFeature::from_written`] ends
    /// the key at the first equals sign.
    #[error("a %mor feature key cannot contain '=' (at byte {byte_offset})")]
    EqualsInKey {
        /// The first equals sign's UTF-8 byte offset.
        byte_offset: usize,
    },
    /// `Number=`: nothing after the equals sign.
    #[error("a keyed %mor feature needs a value after '='")]
    EmptyValue,
    /// A value character that is neither a letter, nor a combining mark after
    /// a letter, nor a comma (`Person=1`, `Case=Nom=Acc`).
    #[error("a keyed %mor feature value holds only letters and commas, not {0:?}")]
    ValueChar(char),
    /// A value comma with nothing on one side (`Int,,Rel`, `,Int`, `Plur,`,
    /// `Number=,`): a comma separates two nonempty letter runs.
    #[error("a comma in a keyed %mor feature value separates two nonempty parts")]
    EmptyCommaPart,
}

/// Why written text cannot be a `%mor` feature of either shape: the refusal
/// of the shape the text was read as.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MorFeatureRefusal {
    /// The text has no equals sign and is refused as a flat feature.
    #[error(transparent)]
    Flat(#[from] FlatFeatureRefusal),
    /// The text has an equals sign and is refused as a keyed feature.
    #[error(transparent)]
    Keyed(#[from] KeyedFeatureRefusal),
}

/// Whether a feature or key character is admitted: the characters a lemma
/// may hold after its first (the registry's `mor_lemma` rest class), which is
/// everything but the `%mor` delimiters and whitespace, the same set the
/// grammar's `mor_feature_value` pattern excludes. Read from the registry
/// instead of restated here. `=` and `,` are in that class; the scans below
/// give them their structural meaning.
fn is_feature_char(character: char) -> bool {
    crate::generated::symbol_sets::is_mor_lemma_rest_char(character)
}

/// A `SEPARATOR` separates two nonempty parts: one state per position, so a
/// doubled, leading or trailing separator is found in the same pass that
/// checks the characters. The comma's walk is shared by flat features, keyed
/// values and lemmas; the colon's by a part of speech's
/// subcategories.
#[derive(Clone, Copy)]
enum PartWalk<const SEPARATOR: char> {
    /// At the start of the text or just after a separator: a part must follow.
    PartExpected,
    /// Inside a part: a separator or more of the part may follow.
    InPart,
}

/// A separator with nothing on one side: the one way a [`PartWalk`] fails.
/// Each admission names it in its own refusal (`EmptyCommaPart`,
/// `EmptyColonPart`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EmptyPart;

impl<const SEPARATOR: char> PartWalk<SEPARATOR> {
    /// Where every walk starts: a part must come first.
    const START: Self = Self::PartExpected;

    /// Step over one character: [`EmptyPart`] for a separator with no part
    /// before it.
    const fn step(self, character: char) -> Result<Self, EmptyPart> {
        if character != SEPARATOR {
            return Ok(Self::InPart);
        }
        match self {
            Self::PartExpected => Err(EmptyPart),
            Self::InPart => Ok(Self::PartExpected),
        }
    }

    /// The end of the text: [`EmptyPart`] for a trailing separator. An empty
    /// text ends in `PartExpected` too; callers refuse emptiness first.
    const fn finish(self) -> Result<(), EmptyPart> {
        match self {
            Self::InPart => Ok(()),
            Self::PartExpected => Err(EmptyPart),
        }
    }
}

/// What one scan of feature text up to its first equals sign found.
enum HeadScan {
    /// No equals sign: the whole text is a flat feature (or a key with no
    /// equals sign, for [`KeyedFeature::new`]).
    Whole,
    /// An equals sign at this byte offset ends the head.
    Equals(usize),
}

/// The facts one pass over the head (the flat text, or the key) collects,
/// kept until the shape is known so the pass never restarts.
struct Head {
    end: HeadScan,
    /// The first character outside [`is_feature_char`].
    reserved: Option<char>,
    /// Whether the comma rule failed; it matters only for flat text.
    comma_fault: bool,
}

/// Scan `text` up to its first equals sign, once.
fn scan_head(text: &str) -> Head {
    let mut reserved = None;
    let mut comma = Ok(PartWalk::<','>::START);
    for (offset, character) in text.char_indices() {
        if character == '=' {
            return Head {
                end: HeadScan::Equals(offset),
                reserved,
                comma_fault: comma.is_err(),
            };
        }
        if reserved.is_none() && !is_feature_char(character) {
            reserved = Some(character);
        }
        comma = comma.and_then(|position| position.step(character));
    }
    Head {
        end: HeadScan::Whole,
        reserved,
        comma_fault: comma.and_then(PartWalk::finish).is_err(),
    }
}

/// Admit a keyed value in one pass: a nonempty list of nonempty letter runs
/// joined by single commas (`Plur`, `Int,Rel`).
///
/// A letter is `char::is_alphabetic`, Unicode's Alphabetic property, not a
/// registry class: that property is defined by the Unicode database over
/// every script and is not a set this project could enumerate. A combining
/// mark (general category M) is admitted after a letter or another mark, so
/// the decomposed `No\u{301}m` is admitted as its composed `Nóm` is; CLAN
/// CHECK accepts both spellings.
fn admit_value(value: &str) -> Result<(), KeyedFeatureRefusal> {
    if value.is_empty() {
        return Err(KeyedFeatureRefusal::EmptyValue);
    }
    let mut position = PartWalk::<','>::START;
    for character in value.chars() {
        let admitted = match position {
            PartWalk::InPart => {
                character.is_alphabetic()
                    || character == ','
                    || unicode_normalization::char::is_combining_mark(character)
            }
            PartWalk::PartExpected => character.is_alphabetic() || character == ',',
        };
        if !admitted {
            return Err(KeyedFeatureRefusal::ValueChar(character));
        }
        position = position
            .step(character)
            .map_err(|EmptyPart| KeyedFeatureRefusal::EmptyCommaPart)?;
    }
    position
        .finish()
        .map_err(|EmptyPart| KeyedFeatureRefusal::EmptyCommaPart)
}

/// The refusal of a scanned head read as a key, if any.
fn refuse_key(key: &str, head: &Head) -> Result<(), KeyedFeatureRefusal> {
    if key.is_empty() {
        return Err(KeyedFeatureRefusal::EmptyKey);
    }
    match head.reserved {
        Some(character) => Err(KeyedFeatureRefusal::KeyReserved(character)),
        None => Ok(()),
    }
}

/// A flat `%mor` feature: a bare value such as `Plur`, `S1` or `Int,Rel`.
///
/// Nonempty, with no equals sign, no `%mor` delimiter, and commas only
/// between nonempty parts; only [`FlatFeature::new`] and
/// [`MorFeature::from_written`] make one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlatFeature(Arc<str>);

impl FlatFeature {
    /// Admit `text` as a flat feature.
    ///
    /// # Errors
    /// The [`FlatFeatureRefusal`] for an empty text, a reserved character, an
    /// equals sign or a comma without a part on each side.
    pub fn new(text: impl AsRef<str>) -> Result<Self, FlatFeatureRefusal> {
        let text = text.as_ref();
        let head = scan_head(text);
        match head.end {
            HeadScan::Equals(byte_offset) => Err(FlatFeatureRefusal::EqualsInFlat { byte_offset }),
            HeadScan::Whole => Self::from_scanned(text, &head),
        }
    }

    /// The flat feature `text` is, given its one completed scan.
    fn from_scanned(text: &str, head: &Head) -> Result<Self, FlatFeatureRefusal> {
        if text.is_empty() {
            return Err(FlatFeatureRefusal::Empty);
        }
        if let Some(character) = head.reserved {
            return Err(FlatFeatureRefusal::Reserved(character));
        }
        if head.comma_fault {
            return Err(FlatFeatureRefusal::EmptyCommaPart);
        }
        Ok(Self(crate::model::stem_interner().intern(text)))
    }

    /// The feature's text, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A keyed `%mor` feature, `key=value`, such as `Number=Plur`.
///
/// The key is nonempty with no equals sign or `%mor` delimiter; the value is
/// a nonempty list of nonempty letter runs joined by single commas
/// (`Int,Rel`). The value is held as its written text, one interned string;
/// the constructor is the proof of its shape. Only [`KeyedFeature::new`] and
/// [`MorFeature::from_written`] make one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyedFeature {
    key: Arc<str>,
    value: Arc<str>,
}

impl KeyedFeature {
    /// Admit `key` and `value` as a keyed feature, both verbatim: no case or
    /// spelling normalization, and no check against a list of known keys.
    ///
    /// # Errors
    /// The [`KeyedFeatureRefusal`] for the key, then for the value.
    pub fn new(key: impl AsRef<str>, value: impl AsRef<str>) -> Result<Self, KeyedFeatureRefusal> {
        let (key, value) = (key.as_ref(), value.as_ref());
        let head = scan_head(key);
        match head.end {
            HeadScan::Equals(byte_offset) => Err(KeyedFeatureRefusal::EqualsInKey { byte_offset }),
            HeadScan::Whole => Self::from_parts(key, &head, value),
        }
    }

    /// The keyed feature of a scanned key and its value.
    fn from_parts(key: &str, head: &Head, value: &str) -> Result<Self, KeyedFeatureRefusal> {
        refuse_key(key, head)?;
        admit_value(value)?;
        let interner = crate::model::stem_interner();
        Ok(Self {
            key: interner.intern(key),
            value: interner.intern(value),
        })
    }

    /// The key, before the equals sign (`Number` in `Number=Plur`).
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The value, after the equals sign (`Plur` in `Number=Plur`).
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// One written `%mor` feature, in either shape.
///
/// [`MorFeature::from_written`] reads one from its text (the part between two
/// `-`s); a written equals sign is what makes a feature keyed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MorFeature {
    /// A bare value: `Plur`.
    Flat(FlatFeature),
    /// `key=value`: `Number=Plur`.
    Keyed(KeyedFeature),
}

impl MorFeature {
    /// Read one feature from its written text in one pass: keyed when it
    /// holds an equals sign (the first one ends the key), flat otherwise.
    ///
    /// # Errors
    /// The [`MorFeatureRefusal`] of the shape the text reads as; a second
    /// equals sign is a value character.
    pub fn from_written(text: &str) -> Result<Self, MorFeatureRefusal> {
        let head = scan_head(text);
        match head.end {
            HeadScan::Whole => Ok(Self::Flat(FlatFeature::from_scanned(text, &head)?)),
            HeadScan::Equals(offset) => Ok(Self::Keyed(KeyedFeature::from_parts(
                &text[..offset],
                &head,
                &text[offset + '='.len_utf8()..],
            )?)),
        }
    }

    /// Borrow this feature as the view [`MorFeatures::iter`] yields.
    #[must_use]
    pub const fn as_feature_ref(&self) -> MorFeatureRef<'_> {
        match self {
            Self::Flat(flat) => MorFeatureRef::Flat(flat),
            Self::Keyed(keyed) => MorFeatureRef::Keyed(keyed),
        }
    }
}

/// One feature of a word, borrowed in written order from its
/// [`MorFeatures`]: the two shapes, as references.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MorFeatureRef<'a> {
    /// A bare value: `Plur`.
    Flat(&'a FlatFeature),
    /// `key=value`: `Number=Plur`.
    Keyed(&'a KeyedFeature),
}

/// Why a written sequence of features cannot be a word's feature list.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MorFeaturesRefusal {
    /// One feature cannot be read.
    #[error("%mor feature {} cannot be read: {refusal}", .index + 1)]
    Feature {
        /// The refused feature's zero-based position in the word.
        index: usize,
        /// Why.
        refusal: MorFeatureRefusal,
    },
    /// A keyed feature is followed by another feature
    /// (`Mood=Ind-Polarity=Pos`, `Number=Sing-Plur`): a keyed feature is last.
    #[error("%mor feature {} is keyed, so nothing may follow it", .keyed_index + 1)]
    KeyedNotLast {
        /// The keyed feature's zero-based position in the word.
        keyed_index: usize,
    },
}

impl sealed::Sealed for MorFeaturesRefusal {}

impl LexedMorRefusal for MorFeaturesRefusal {
    /// The lexers read every feature text by the lemma's rest class, nonempty,
    /// as the feature types admit a character, so an empty feature, a reserved
    /// character and a reserved key character are the lexer and model
    /// disagreeing. Everything else is structure no class states (a key's
    /// shape, a keyed value of letters, a comma's sides, a keyed feature
    /// last), so its refusal is the transcript's.
    fn into_lexed_diagnostic(self, word: crate::Span) -> crate::ParseError {
        let cause = match &self {
            Self::Feature {
                refusal:
                    MorFeatureRefusal::Flat(FlatFeatureRefusal::Empty | FlatFeatureRefusal::Reserved(_))
                    | MorFeatureRefusal::Keyed(KeyedFeatureRefusal::KeyReserved(_)),
                ..
            } => LexedCause::ClassDisagreement,
            Self::Feature {
                refusal:
                    MorFeatureRefusal::Flat(
                        FlatFeatureRefusal::EqualsInFlat { .. }
                        | FlatFeatureRefusal::EmptyCommaPart,
                    )
                    | MorFeatureRefusal::Keyed(
                        KeyedFeatureRefusal::EmptyKey
                        | KeyedFeatureRefusal::EqualsInKey { .. }
                        | KeyedFeatureRefusal::EmptyValue
                        | KeyedFeatureRefusal::ValueChar(_)
                        | KeyedFeatureRefusal::EmptyCommaPart,
                    ),
                ..
            }
            | Self::KeyedNotLast { .. } => LexedCause::Structure,
        };
        lexed_diagnostic(cause, "feature", &self, word)
    }
}

/// A `%mor` word's features, in written order: any number of flat features,
/// then at most one keyed feature (`-Fin-Ind-Pres-S3`, `-Plur-Number=Sing`).
///
/// The keyed feature has its own slot after the flat ones, so a keyed
/// feature anywhere but last has no representation. Built from parts by
/// [`MorFeatures::new`], which cannot fail, or from written text by
/// [`MorFeatures::from_written`], the one admission the parsers and JSON
/// share.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MorFeatures {
    /// The flat features, in order. Most words carry at most four features,
    /// so they sit inline.
    flat: SmallVec<[FlatFeature; 4]>,
    /// The keyed feature, which is written after every flat one.
    keyed: Option<KeyedFeature>,
}

/// The order check, one feature at a time: what [`MorFeatures::from_written`]
/// and JSON import both feed. Private, so the order is checked in one place.
struct FeatureAdmission {
    flat: SmallVec<[FlatFeature; 4]>,
    /// The keyed feature seen so far, with its position, for the refusal of a
    /// feature after it.
    keyed: Option<(usize, KeyedFeature)>,
    next_index: usize,
}

impl FeatureAdmission {
    fn start() -> Self {
        Self {
            flat: SmallVec::new(),
            keyed: None,
            next_index: 0,
        }
    }

    /// Admit the next feature, or refuse it for following a keyed one.
    fn push(&mut self, feature: MorFeature) -> Result<(), MorFeaturesRefusal> {
        let index = self.next_index;
        self.next_index += 1;
        if let Some((keyed_index, _)) = &self.keyed {
            return Err(MorFeaturesRefusal::KeyedNotLast {
                keyed_index: *keyed_index,
            });
        }
        match feature {
            MorFeature::Flat(flat) => self.flat.push(flat),
            MorFeature::Keyed(keyed) => self.keyed = Some((index, keyed)),
        }
        Ok(())
    }

    /// Read the next written feature and admit it.
    fn push_written(&mut self, text: &str) -> Result<(), MorFeaturesRefusal> {
        let feature =
            MorFeature::from_written(text).map_err(|refusal| MorFeaturesRefusal::Feature {
                index: self.next_index,
                refusal,
            })?;
        self.push(feature)
    }

    fn finish(self) -> MorFeatures {
        MorFeatures {
            flat: self.flat,
            keyed: self.keyed.map(|(_, keyed)| keyed),
        }
    }
}

impl MorFeatures {
    /// No features: a word written `POS|lemma`.
    #[must_use]
    pub fn none() -> Self {
        Self {
            flat: SmallVec::new(),
            keyed: None,
        }
    }

    /// Flat features in order, then an optional keyed one. Cannot fail: the
    /// order is the parameters'.
    #[must_use]
    pub fn new(flat: impl IntoIterator<Item = FlatFeature>, keyed: Option<KeyedFeature>) -> Self {
        Self {
            flat: flat.into_iter().collect(),
            keyed,
        }
    }

    /// Read a word's features from their written texts, each without its
    /// leading `-` (`["Fin", "Ind", "Pres"]`).
    ///
    /// # Errors
    /// [`MorFeaturesRefusal::Feature`] for the first unreadable feature, or
    /// [`MorFeaturesRefusal::KeyedNotLast`] for a feature after a keyed one.
    pub fn from_written<'text>(
        texts: impl IntoIterator<Item = &'text str>,
    ) -> Result<Self, MorFeaturesRefusal> {
        let mut admission = FeatureAdmission::start();
        for text in texts {
            admission.push_written(text)?;
        }
        Ok(admission.finish())
    }

    /// The flat features, in written order.
    #[must_use]
    pub fn flat(&self) -> &[FlatFeature] {
        &self.flat
    }

    /// The keyed feature, written last, if there is one.
    #[must_use]
    pub const fn keyed(&self) -> Option<&KeyedFeature> {
        self.keyed.as_ref()
    }

    /// Every feature in written order: the flat ones, then the keyed one.
    pub fn iter(&self) -> impl Iterator<Item = MorFeatureRef<'_>> {
        self.flat
            .iter()
            .map(MorFeatureRef::Flat)
            .chain(self.keyed.iter().map(MorFeatureRef::Keyed))
    }

    /// `true` for a word with no features.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.flat.is_empty() && self.keyed.is_none()
    }

    /// How many features the word carries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.flat.len() + usize::from(self.keyed.is_some())
    }
}

/// Shown as the written-order list of features, as a word reads.
impl std::fmt::Debug for MorFeatures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

// --- Rendering: `-feature` per feature, keyed last ---

impl crate::model::WriteChat for FlatFeature {
    /// Writes the value.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(&self.0)
    }
}

impl crate::model::WriteChat for KeyedFeature {
    /// Writes `key=value`.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(&self.key)?;
        w.write_char('=')?;
        w.write_str(&self.value)
    }
}

impl crate::model::WriteChat for MorFeatureRef<'_> {
    /// Writes the feature as written, without its leading `-`.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Flat(flat) => flat.write_chat(w),
            Self::Keyed(keyed) => keyed.write_chat(w),
        }
    }
}

impl crate::model::WriteChat for MorFeature {
    /// Writes the feature as written, without its leading `-`.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.as_feature_ref().write_chat(w)
    }
}

impl crate::model::WriteChat for MorFeatures {
    /// Writes each feature after a `-`, flat ones first and the keyed one
    /// last (`-Plur-Number=Sing`); nothing for a word with no features.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        for feature in self.iter() {
            w.write_char('-')?;
            feature.write_chat(w)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for FlatFeature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::fmt::Display for KeyedFeature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::model::WriteChat::write_chat(self, f)
    }
}

impl std::fmt::Display for MorFeature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::model::WriteChat::write_chat(self, f)
    }
}

impl std::fmt::Display for MorFeatureRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::model::WriteChat::write_chat(self, f)
    }
}

// --- Wire: a list of feature strings, read through the same admission ---

impl serde::Serialize for MorFeatureRef<'_> {
    /// The written text: `Plur` or `Number=Plur`.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Flat(flat) => serializer.serialize_str(flat.as_str()),
            Self::Keyed(keyed) => serializer.collect_str(keyed),
        }
    }
}

impl serde::Serialize for MorFeature {
    /// The written text: `Plur` or `Number=Plur`.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_feature_ref().serialize(serializer)
    }
}

/// Read through [`MorFeature::from_written`], from a borrowed string where
/// the format can lend one.
impl<'de> serde::Deserialize<'de> for MorFeature {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FeatureVisitor;
        impl serde::de::Visitor<'_> for FeatureVisitor {
            type Value = MorFeature;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a %mor feature")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<MorFeature, E> {
                MorFeature::from_written(text).map_err(E::custom)
            }
        }
        deserializer.deserialize_str(FeatureVisitor)
    }
}

impl schemars::JsonSchema for MorFeature {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("MorFeature")
    }

    /// A JSON string, the written feature.
    fn json_schema(_gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string" })
    }
}

impl serde::Serialize for MorFeatures {
    /// A list of written features, flat ones first and the keyed one last.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.len()))?;
        for feature in self.iter() {
            seq.serialize_element(&feature)?;
        }
        seq.end()
    }
}

/// Read a list of written features through the same order check as
/// [`MorFeatures::from_written`], so JSON cannot build a feature list the
/// parsers refuse.
impl<'de> serde::Deserialize<'de> for MorFeatures {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FeaturesVisitor;
        impl<'de> serde::de::Visitor<'de> for FeaturesVisitor {
            type Value = MorFeatures;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a list of %mor features")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<MorFeatures, A::Error> {
                let mut admission = FeatureAdmission::start();
                while let Some(feature) = seq.next_element::<MorFeature>()? {
                    admission
                        .push(feature)
                        .map_err(<A::Error as serde::de::Error>::custom)?;
                }
                Ok(admission.finish())
            }
        }
        deserializer.deserialize_seq(FeaturesVisitor)
    }
}

// --- SemanticEq / SpanShift / SemanticDiff: lexical, with no spans ---

impl SemanticEq for MorFeatures {
    /// Equal when the written features are.
    fn semantic_eq(&self, other: &Self) -> bool {
        self == other
    }
}

impl SpanShift for MorFeatures {
    fn try_map_spans<E>(
        self,
        _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(self)
    }
}

impl SemanticDiff for MorFeatures {
    /// Emits a value mismatch when the written features differ.
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut SemanticPath,
        report: &mut SemanticDiffReport,
        ctx: &mut SemanticDiffContext,
    ) {
        if self != other {
            use crate::model::WriteChat;
            report.push_with_context(
                path,
                SemanticDiffKind::ValueMismatch,
                self.to_chat_string(),
                other.to_chat_string(),
                ctx,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test concurrency analysis-newtypes-isolation: interners synchronize access. Tests neither
    // reset them nor assert global sizes or insertion order.

    // Test state analysis-newtypes-state: process-wide synchronized POS and stem interners supply
    // the actual allocation-sharing observation. All features and JSON values are local.

    /// Guards: a %mor stem is admitted only by the registry's lemma classes, from every route in
    ///   (a constructor and JSON), so no producer can put a `%mor` delimiter or whitespace into an
    ///   item, nor a comma first (`punct|,`, CHECK error 65: CHAT writes `cm|cm`), and a
    ///   comma only between two nonempty parts (`a,,b`, CHECK's 80 and 140; `a,`)
    /// Kind: boundary
    /// Not a type: `MorStem` is the type; which characters it refuses is the registry's runtime
    ///   character class, and the JSON route is serde's `try_from`, both only shown by raw inputs.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn mor_stem_admits_only_the_lemma_classes() -> Result<(), Box<dyn std::error::Error>> {
        for legal in ["dog", "Santa_Claus", "perro=dog", "a#b", "ɪ↔ɛ", "a,b"] {
            assert_eq!(
                MorStem::new(legal).map(|stem| stem.to_string()),
                Ok(legal.to_owned())
            );
        }
        for (text, refusal) in [
            ("", MorStemRefusal::Empty),
            ("=dog", MorStemRefusal::ReservedFirst('=')),
            ("(dog", MorStemRefusal::ReservedFirst('(')),
            ("ice+cream", MorStemRefusal::Reserved('+')),
            ("dog|n", MorStemRefusal::Reserved('|')),
            ("dog-PL", MorStemRefusal::Reserved('-')),
            ("le~ha", MorStemRefusal::Reserved('~')),
            ("two words", MorStemRefusal::Reserved(' ')),
            ("no\u{a0}break", MorStemRefusal::Reserved('\u{a0}')),
            (",", MorStemRefusal::ReservedFirst(',')),
            (",a", MorStemRefusal::ReservedFirst(',')),
            ("a,,b", MorStemRefusal::EmptyCommaPart),
            ("a,", MorStemRefusal::EmptyCommaPart),
        ] {
            assert_eq!(MorStem::new(text), Err(refusal), "{text:?}");
        }
        assert_eq!(serde_json::from_str::<MorStem>("\"dog\"")?.as_str(), "dog");
        assert!(serde_json::from_str::<MorStem>("\"ice+cream\"").is_err());
        assert_eq!(serde_json::to_string(&MorStem::new("dog")?)?, "\"dog\"");
        Ok(())
    }

    /// Guards: a %mor part of speech is admitted only by the registry's part-of-speech class, from
    ///   every route in (a constructor and JSON): no `%mor` delimiter, no `,` or `;` (CHECK's 140
    ///   and 80) and no whitespace of any kind, U+00A0 and U+FEFF included, a colon only between two nonempty parts (`n:`, `n::x`, `:n`; CHECK's 65 and 11),
    ///   while CHAT's and UD's tags with subcategories (`pro:sub`, `NOUN`) are admitted
    /// Kind: boundary
    /// Not a type: `PosCategory` is the type; which characters it refuses is the registry's runtime
    ///   character class, and the JSON route is serde's visitor, both only shown by raw inputs.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn pos_category_admits_only_the_pos_class() -> Result<(), Box<dyn std::error::Error>> {
        for legal in [
            "noun",
            "verb",
            "pro:sub",
            "n:prop",
            "pro:poss:det",
            "NOUN",
            "L2",
            "n:let",
        ] {
            assert_eq!(
                PosCategory::new(legal).map(|pos| pos.to_string()),
                Ok(legal.to_owned())
            );
        }
        for (text, refusal) in [
            ("", PosCategoryRefusal::Empty),
            ("no;un", PosCategoryRefusal::Reserved(';')),
            ("noun;", PosCategoryRefusal::Reserved(';')),
            ("no,un", PosCategoryRefusal::Reserved(',')),
            ("n|dog", PosCategoryRefusal::Reserved('|')),
            ("n-x", PosCategoryRefusal::Reserved('-')),
            ("n~x", PosCategoryRefusal::Reserved('~')),
            ("n+x", PosCategoryRefusal::Reserved('+')),
            ("n=x", PosCategoryRefusal::Reserved('=')),
            ("two words", PosCategoryRefusal::Reserved(' ')),
            ("n_x", PosCategoryRefusal::Reserved('_')),
            ("n*x", PosCategoryRefusal::Reserved('*')),
            ("n'x", PosCategoryRefusal::Reserved('\'')),
            ("n\u{7}x", PosCategoryRefusal::Reserved('\u{7}')),
            ("no\u{a0}un", PosCategoryRefusal::NonAscii),
            ("no\u{feff}un", PosCategoryRefusal::NonAscii),
            ("nóun", PosCategoryRefusal::NonAscii),
            ("ɪ", PosCategoryRefusal::NonAscii),
            ("n\u{1F415}x", PosCategoryRefusal::NonAscii),
            ("n:", PosCategoryRefusal::EmptyColonPart),
            ("n::x", PosCategoryRefusal::EmptyColonPart),
            (":n", PosCategoryRefusal::EmptyColonPart),
            (":", PosCategoryRefusal::EmptyColonPart),
        ] {
            assert_eq!(PosCategory::new(text), Err(refusal), "{text:?}");
        }
        assert_eq!(
            serde_json::from_str::<PosCategory>("\"n:prop\"")?.as_str(),
            "n:prop"
        );
        assert!(serde_json::from_str::<PosCategory>("\"\"").is_err());
        assert!(serde_json::from_str::<PosCategory>("\"no;un\"").is_err());
        assert_eq!(
            serde_json::to_string(&PosCategory::new("noun")?)?,
            "\"noun\""
        );
        Ok(())
    }

    /// Guards: the part-of-speech admission admits exactly the registry's positive class
    ///   : every one of the 128 ASCII characters, between two letters, is admitted if and only
    ///   if it is an ASCII letter, an ASCII digit or the colon; `PosCategoryLiteral::new`, the
    ///   compile-time route, agrees with `PosCategory::new` on each
    /// Kind: boundary
    /// Not a type: the class is registry data compiled into a generated predicate; that the
    ///   generated table holds exactly the ASCII alphanumerics, and that the two constructors
    ///   share it, are facts about generated bytes only an exhaustive input sweep shows. Non-ASCII
    ///   text is refused before any byte is classified, so the rows above cover it.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn pos_category_class_is_exactly_ascii_alphanumerics_and_the_colon() {
        for byte in 0u8..0x80 {
            let character = char::from(byte);
            let text: &'static str = Box::leak(format!("a{character}b").into_boxed_str());
            let expected = character.is_ascii_alphanumeric() || character == ':';
            assert_eq!(PosCategory::new(text).is_ok(), expected, "{character:?}");
            assert_eq!(
                PosCategoryLiteral::new(text).is_ok(),
                expected,
                "{character:?}"
            );
        }
    }

    /// Guards: the JSON Schema patterns the generator emits for a part of speech and a stem admit
    ///   exactly what `PosCategory::new` and `MorStem::new` admit, over every ASCII character in
    ///   each position and the authored refusal shapes, so a schema-valid document never fails
    ///   to deserialize for these fields
    /// Kind: wire
    /// Not a type: the patterns are generated text for an external validator; only matching them
    ///   against the constructors on raw inputs shows that the two formulations agree.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn schema_patterns_agree_with_the_constructors() -> Result<(), Box<dyn std::error::Error>> {
        use crate::generated::symbol_sets::{MOR_POS_PATTERN, MOR_STEM_PATTERN};
        let pos = regex::Regex::new(MOR_POS_PATTERN)?;
        let stem = regex::Regex::new(MOR_STEM_PATTERN)?;
        let mut texts: Vec<String> = [
            "",
            "noun",
            "n:prop",
            "n:",
            ":n",
            "n::x",
            "no\u{a0}un",
            "nóun",
            "a,b",
            "a,,b",
            "a,",
            ",a",
            "=dog",
            "dog",
            "perro=dog",
            "\u{0}",
            "a\u{1}b",
            "two words",
        ]
        .iter()
        .map(|text| (*text).to_owned())
        .collect();
        for byte in 0u8..0x80 {
            let character = char::from(byte);
            texts.extend([
                format!("{character}"),
                format!("a{character}"),
                format!("a{character}b"),
            ]);
        }
        for text in &texts {
            assert_eq!(
                pos.is_match(text),
                PosCategory::new(text).is_ok(),
                "pos {text:?}"
            );
            assert_eq!(
                stem.is_match(text),
                MorStem::new(text).is_ok(),
                "stem {text:?}"
            );
        }
        Ok(())
    }

    /// Repeated POS labels reuse the same interned backing storage.
    ///
    /// Pointer equality here protects the memory-sharing contract of `PosCategory`.
    /// Guards: Repeated verb labels share their POS backing allocation.
    /// Kind: measurement
    /// Not a type: Interned `PosCategory` and `MorStem` preserve distinct token identities and private
    ///   shared storage. An Arc type does not establish that independent constructor calls reuse
    ///   the same allocation.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn test_pos_category_interning() -> Result<(), Box<dyn std::error::Error>> {
        let verb1 = PosCategory::new("verb")?;
        let verb2 = PosCategory::new("verb")?;

        // Same Arc (pointer equality) - strings should be interned
        assert!(Arc::ptr_eq(&verb1.0, &verb2.0));
        assert_eq!(verb1.as_str(), "verb");
        assert_eq!(verb2.as_str(), "verb");
        Ok(())
    }

    /// Repeated stems reuse the same interned backing storage.
    ///
    /// This confirms the stem interner behaves consistently for high-frequency lemmas.
    /// Guards: Repeated the stems share their interned allocation.
    /// Kind: measurement
    /// Not a type: Interned `PosCategory` and `MorStem` preserve distinct token identities and private
    ///   shared storage. Reference counting does not establish deduplication across separate
    ///   observations.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn test_mor_stem_interning() -> Result<(), Box<dyn std::error::Error>> {
        let the1 = MorStem::new("the")?;
        let the2 = MorStem::new("the")?;

        // "the" is pre-populated in stem interner - should use same Arc
        assert!(Arc::ptr_eq(&the1.0, &the2.0));
        assert_eq!(the1.as_str(), "the");
        Ok(())
    }

    /// Guards: a tag splits at its colons into the head and its ordered subcategories: `n` is its
    ///   own head with none, `n:let` is `n` and `let`, `pro:poss:det` (CHILDES English MOR) keeps
    ///   `poss` before `det`
    /// Kind: boundary
    /// Not a type: `PosCategory` stores the whole tag as one interned string; the split is a
    ///   computation over its bytes, whose order and completeness only inputs show.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn pos_category_splits_head_and_subcategories() -> Result<(), Box<dyn std::error::Error>> {
        for (tag, head, subcategories) in [
            ("n", "n", &[][..]),
            ("n:let", "n", &["let"][..]),
            ("pro:poss:det", "pro", &["poss", "det"][..]),
        ] {
            let pos = PosCategory::new(tag)?;
            assert_eq!(pos.category(), head, "{tag}");
            assert!(
                pos.subcategories().eq(subcategories.iter().copied()),
                "{tag}"
            );
        }
        Ok(())
    }

    // =========================================================================
    // %mor feature tests
    // =========================================================================

    /// Guards: one written feature is admitted as CLAN CHECK draws the line (its
    ///   error 65): digits are legal in a flat feature (`S1`), a keyed value is letters (`Person=1`
    ///   refused), with a combining mark admitted after a letter (CHECK accepts the decomposed
    ///   `No\u{301}m` as it does `Nóm`); a comma separates two nonempty parts in either shape
    ///   (CHECK's 80 and 140 on `Int,,Rel`); and no route builds an empty feature, key
    ///   or value, or one holding a `%mor` delimiter.
    /// Kind: boundary
    /// Not a type: `FlatFeature` and `KeyedFeature` are the types; which characters and comma
    ///   placements they refuse is a scan over arbitrary text, shown only by raw inputs.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn a_feature_is_admitted_by_its_written_shape() -> Result<(), Box<dyn std::error::Error>> {
        for flat in ["Plur", "PL", "S1", "Int,Rel", "Zzz", "é"] {
            assert_eq!(
                MorFeature::from_written(flat),
                Ok(MorFeature::Flat(FlatFeature::new(flat)?)),
                "{flat:?}"
            );
            assert_eq!(MorFeature::from_written(flat)?.to_string(), flat);
        }
        for (key, value) in [
            ("Case", "Nom"),
            ("Number", "Plur"),
            ("PronType", "Int,Rel"),
            ("Foo", "Bar"),
            ("Case", "Nóm"),
            ("Case", "No\u{301}m"),
        ] {
            let written = format!("{key}={value}");
            let MorFeature::Keyed(keyed) = MorFeature::from_written(&written)? else {
                return Err(format!("{written:?} did not read as keyed").into());
            };
            assert_eq!((keyed.key(), keyed.value()), (key, value));
            assert_eq!(keyed.to_string(), written);
            assert_eq!(KeyedFeature::new(key, value)?, keyed);
        }
        let flat = MorFeatureRefusal::Flat;
        let keyed = MorFeatureRefusal::Keyed;
        for (text, refusal) in [
            ("", flat(FlatFeatureRefusal::Empty)),
            ("Pl ur", flat(FlatFeatureRefusal::Reserved(' '))),
            ("Plur.", flat(FlatFeatureRefusal::Reserved('.'))),
            ("Int,,Rel", flat(FlatFeatureRefusal::EmptyCommaPart)),
            (",Int", flat(FlatFeatureRefusal::EmptyCommaPart)),
            ("Int,", flat(FlatFeatureRefusal::EmptyCommaPart)),
            ("=Plur", keyed(KeyedFeatureRefusal::EmptyKey)),
            ("Ca~se=Nom", keyed(KeyedFeatureRefusal::KeyReserved('~'))),
            ("Number=", keyed(KeyedFeatureRefusal::EmptyValue)),
            ("Person=1", keyed(KeyedFeatureRefusal::ValueChar('1'))),
            ("X=a1", keyed(KeyedFeatureRefusal::ValueChar('1'))),
            ("Case=Nom=Acc", keyed(KeyedFeatureRefusal::ValueChar('='))),
            (
                "Case=\u{301}Nom",
                keyed(KeyedFeatureRefusal::ValueChar('\u{301}')),
            ),
            ("Number=,", keyed(KeyedFeatureRefusal::EmptyCommaPart)),
            ("X=,,", keyed(KeyedFeatureRefusal::EmptyCommaPart)),
            ("X=Int,,Rel", keyed(KeyedFeatureRefusal::EmptyCommaPart)),
            ("X=,Int", keyed(KeyedFeatureRefusal::EmptyCommaPart)),
            ("Number=Plur,", keyed(KeyedFeatureRefusal::EmptyCommaPart)),
        ] {
            assert_eq!(MorFeature::from_written(text), Err(refusal), "{text:?}");
        }
        assert_eq!(
            FlatFeature::new("é=x"),
            Err(FlatFeatureRefusal::EqualsInFlat { byte_offset: 2 })
        );
        assert_eq!(
            KeyedFeature::new("Number=Gender", "Plur"),
            Err(KeyedFeatureRefusal::EqualsInKey { byte_offset: 6 })
        );
        Ok(())
    }

    /// Guards: a keyed feature is admitted only last in a word (CHECK error 65 on
    ///   `-Mood=Ind-Polarity=Pos` and `-Number=Sing-Plur`), while flat features then one keyed
    ///   one (`-Plur-Number=Sing`) stay legal, and the refusal names the feature it is about.
    /// Kind: boundary
    /// Not a type: `MorFeatures` is the type that cannot hold the bad order; this shows its one
    ///   admission from a written sequence refuses rather than reorders or drops.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn a_keyed_feature_is_admitted_only_last() -> Result<(), Box<dyn std::error::Error>> {
        use crate::model::WriteChat;
        for legal in [
            vec![],
            vec!["Nom", "Plur"],
            vec!["Case=Nom"],
            vec!["Plur", "Number=Sing"],
        ] {
            let features = MorFeatures::from_written(legal.iter().copied())?;
            let written: String = legal.iter().flat_map(|text| ["-", text]).collect();
            assert_eq!(features.to_chat_string(), written);
            assert_eq!(features.len(), legal.len());
        }
        for (written, refusal) in [
            (
                vec!["Mood=Ind", "Polarity=Pos"],
                MorFeaturesRefusal::KeyedNotLast { keyed_index: 0 },
            ),
            (
                vec!["Fin", "Number=Sing", "Plur"],
                MorFeaturesRefusal::KeyedNotLast { keyed_index: 1 },
            ),
            (
                vec!["Fin", "", "Ind"],
                MorFeaturesRefusal::Feature {
                    index: 1,
                    refusal: MorFeatureRefusal::Flat(FlatFeatureRefusal::Empty),
                },
            ),
        ] {
            assert_eq!(
                MorFeatures::from_written(written.iter().copied()),
                Err(refusal),
                "{written:?}"
            );
        }
        Ok(())
    }

    /// Guards: a word's features travel as a JSON list of written feature strings, and JSON
    ///   import goes through the same admission as the parsers, so it cannot build a keyed
    ///   feature before another or a keyed value with a digit.
    /// Kind: wire
    /// Not a type: the JSON representation is outside bytes; the closed types cannot state the
    ///   serializer's exact output or that the hand-written deserializer refuses.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn features_travel_as_a_list_of_written_features() -> Result<(), Box<dyn std::error::Error>> {
        let features = MorFeatures::from_written(["Plur", "Number=Sing"])?;
        let wire = serde_json::to_value(&features)?;
        assert_eq!(wire, serde_json::json!(["Plur", "Number=Sing"]));
        assert_eq!(serde_json::from_value::<MorFeatures>(wire)?, features);
        for refused in [
            serde_json::json!(["Mood=Ind", "Polarity=Pos"]),
            serde_json::json!(["Person=1"]),
            serde_json::json!([""]),
        ] {
            assert!(
                serde_json::from_value::<MorFeatures>(refused.clone()).is_err(),
                "{refused}"
            );
        }
        Ok(())
    }

    /// Equal feature values reuse interned value storage.
    ///
    /// Interning is important for memory usage in large `%mor` corpora.
    /// Guards: Repeated Plur feature values reuse backing storage.
    /// Kind: measurement
    /// Not a type: Private storage cannot guarantee cross-call interner allocation reuse.
    /// State: [analysis-newtypes-state]
    /// Concurrency: [analysis-newtypes-isolation]
    #[test]
    fn test_interning() -> Result<(), Box<dyn std::error::Error>> {
        let f1 = FlatFeature::new("Plur")?;
        let f2 = FlatFeature::new("Plur")?;
        // Values should be interned (same Arc)
        assert!(std::ptr::eq(f1.as_str(), f2.as_str()));
        Ok(())
    }

    proptest::proptest! {
        /// Guards: any text a feature admits survives JSON and rendering unchanged, so admission
        ///   never yields a feature that reads back as a different one.
        /// Kind: wire
        /// Not a type: arbitrary Unicode decoding and first-equals classification are dynamic;
        ///   only outside text shows that admission and rendering agree.
        /// State: [analysis-newtypes-state]
        /// Concurrency: [analysis-newtypes-isolation]
        #[test]
        fn feature_wire_preserves_the_exact_structure(text in proptest::prelude::any::<String>()) {
            if let Ok(feature) = MorFeature::from_written(&text) {
                let restored: MorFeature = serde_json::from_value(serde_json::to_value(&feature)?)?;
                proptest::prop_assert_eq!(&feature, &restored);
                proptest::prop_assert_eq!(feature.to_string(), text);
            }
        }
    }
}
