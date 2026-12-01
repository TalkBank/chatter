//! The syllabification word grammar (Phon rule 1.1) as one source-borrowing
//! lexer.
//!
//! There is one representation of a tokenized word, [`SylWordRef`], and it
//! borrows every phone from the tier's own text. Validation is its only
//! consumer; nothing copies a phone to judge it.

use std::fmt::{self, Write};

use crate::model::{NonEmptyStr, NonEmptyVec};

use super::{ConstituentCode, PhonBareMark, PhonPauseRef, SylWordText};

/// Why a syllabification word is not `phone:CODE` units and bare marks.
///
/// A structurally malformed unit is Phon rule 1.1. An unknown constituent
/// code is not an error here: it is grammatical, and rule 1.2 reports it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum SylWordError {
    /// The word (or a trailing fragment) contains no `:` separator.
    #[error("syllabification unit has no ':' separator: {0:?}")]
    MissingColon(String),
    /// A unit had an empty phone before its `:CODE`.
    #[error("syllabification unit has an empty phone before ':{0}'")]
    EmptyPhone(char),
    /// A unit ended at `:` with no constituent code character.
    #[error("syllabification unit is missing its constituent code after ':'")]
    EmptyCode,
    /// A colon or a Phon token separator (U+0020 or a line break) cannot
    /// occupy the code's lexical character slot.
    #[error("{0:?} is not a grammatical constituent-code character")]
    InvalidCodeCharacter(char),
}

/// Only complete grammar admission constructs this source-borrowing word.
/// Unknown constituent codes remain admitted grammar, not semantic validity.
pub(crate) struct SylWordRef<'a> {
    content: WordContent<'a>,
}

enum WordContent<'a> {
    Pause(PhonPauseRef<'a>),
    /// The `unit+` production: at least one token, by the type.
    Units(NonEmptyVec<TokenRef<'a>>),
}

/// A maximal lexical phone run of a syllabification word: the nonempty text
/// before a unit's `:`, holding no `:` and no bare mark because the lexer
/// ended it at the first of either. Only [`next_token`] makes one, so no
/// second scan re-establishes what the first one found. Its spelling stays
/// source-owned.
#[derive(Clone, Copy)]
struct SylPhoneRef<'a>(NonEmptyStr<'a>);

impl<'a> SylPhoneRef<'a> {
    const fn as_str(self) -> &'a str {
        self.0.as_str()
    }
}

enum TokenRef<'a> {
    Unit {
        phone: SylPhoneRef<'a>,
        code: ConstituentCode,
    },
    Mark(PhonBareMark),
}

impl<'a> SylWordRef<'a> {
    /// Admit one word of a syllabification tier. The word is one nonempty
    /// token by its type, and the lexer takes that proof, so it never meets
    /// an empty input and always returns at least one token.
    pub(crate) fn new(word: &'a SylWordText) -> Result<Self, SylWordError> {
        let content = match PhonPauseRef::new(word.as_str()) {
            Some(pause) => WordContent::Pause(pause),
            None => WordContent::Units(tokenize(word.as_non_empty())?),
        };
        Ok(Self { content })
    }

    /// Judge one word against the same grammar as [`Self::new`], keeping
    /// nothing: no token is stored, so nothing is allocated. For a reader
    /// that needs the verdict of rule 1.1 and not the word's units.
    pub(crate) fn check(word: &SylWordText) -> Result<(), SylWordError> {
        if PhonPauseRef::new(word.as_str()).is_some() {
            return Ok(());
        }
        let (_, mut rest) = next_token(word.as_non_empty())?;
        while let Ok(remaining) = NonEmptyStr::new(rest) {
            let (_, after) = next_token(remaining)?;
            rest = after;
        }
        Ok(())
    }

    fn tokens(&self) -> &[TokenRef<'a>] {
        match &self.content {
            WordContent::Pause(_) => &[],
            WordContent::Units(tokens) => tokens,
        }
    }

    pub(crate) fn illegal_codes(&self) -> impl Iterator<Item = char> + '_ {
        self.tokens().iter().filter_map(|token| match token {
            TokenRef::Unit {
                code: code @ ConstituentCode::Unknown(_),
                ..
            } => Some(code.as_char()),
            TokenRef::Unit {
                code: ConstituentCode::Known(_),
                ..
            }
            | TokenRef::Mark(_) => None,
        })
    }

    fn characters(&self) -> impl Iterator<Item = char> + '_ {
        let pause = match self.content {
            WordContent::Pause(pause) => Some(pause.as_str()),
            WordContent::Units(_) => None,
        };
        pause
            .into_iter()
            .flat_map(str::chars)
            .chain(self.tokens().iter().flat_map(|token| {
                let (text, mark) = match token {
                    TokenRef::Unit { phone, .. } => (Some(phone.as_str()), None),
                    TokenRef::Mark(mark) => (None, Some(mark.as_char())),
                };
                text.into_iter().flat_map(str::chars).chain(mark)
            }))
    }

    pub(crate) fn compare_text(&self, expected: &str) -> Result<(), SylMismatch<'_, 'a>> {
        if self.characters().eq(expected.chars()) {
            Ok(())
        } else {
            Err(SylMismatch(self))
        }
    }
}

/// Only a failed comparison grants the spelling needed by a diagnostic.
/// Formatting streams admitted characters into the final diagnostic buffer.
pub(crate) struct SylMismatch<'word, 'source>(&'word SylWordRef<'source>);

impl fmt::Display for SylMismatch<'_, '_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in self.0.characters() {
            formatter.write_char(character)?;
        }
        Ok(())
    }
}

/// Tokenize the `unit+` production of a nonempty word.
///
/// The first token is read from the word's own nonemptiness proof; each
/// later token is read only while text remains. So the result holds at
/// least one token because of how it is built, not because a loop is
/// believed to have run.
fn tokenize(word: NonEmptyStr<'_>) -> Result<NonEmptyVec<TokenRef<'_>>, SylWordError> {
    let (first, mut rest) = next_token(word)?;
    let mut later = Vec::new();
    while let Ok(remaining) = NonEmptyStr::new(rest) {
        let (token, after) = next_token(remaining)?;
        later.push(token);
        rest = after;
    }
    Ok(NonEmptyVec::new(first, later))
}

/// Read one token from the front of nonempty text, returning it and the text
/// after it.
///
/// A phone is the maximal run before the next colon or bare mark; a mark
/// cannot be absorbed into an adjacent phone or receive a constituent code.
/// The text is part of one Phon token, so it holds no space to stop at.
fn next_token(text: NonEmptyStr<'_>) -> Result<(TokenRef<'_>, &str), SylWordError> {
    let text = text.as_str();
    if let Some(mark) = text.chars().next().and_then(PhonBareMark::new) {
        return Ok((TokenRef::Mark(mark), &text[mark.as_char().len_utf8()..]));
    }
    let Some(boundary) = text.find(|c: char| c == ':' || PhonBareMark::new(c).is_some()) else {
        return Err(SylWordError::MissingColon(text.to_string()));
    };
    let phone_str = &text[..boundary];
    let Some(after_colon) = text[boundary..].strip_prefix(':') else {
        return Err(SylWordError::MissingColon(phone_str.to_string()));
    };
    let Some(code_char) = after_colon.chars().next() else {
        return Err(SylWordError::EmptyCode);
    };
    // The run ends at the first colon or mark, so it holds neither; the one
    // thing left to establish is that it is not empty.
    let phone = NonEmptyStr::new(phone_str)
        .map(SylPhoneRef)
        .map_err(|_| SylWordError::EmptyPhone(code_char))?;
    let code =
        ConstituentCode::new(code_char).ok_or(SylWordError::InvalidCodeCharacter(code_char))?;
    Ok((
        TokenRef::Unit { phone, code },
        &after_colon[code_char.len_utf8()..],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Result<SylWordText, Box<dyn std::error::Error>> {
        Ok(SylWordText::new(text).map_err(|error| format!("one token: {error:?}"))?)
    }

    /// The reconstruction of an admitted word: its phones and bare marks in
    /// order, with every `:CODE` removed (what rule 1.3 compares).
    fn reconstruction(text: &str) -> Result<String, Box<dyn std::error::Error>> {
        let word = word(text)?;
        let admitted =
            SylWordRef::new(&word).map_err(|error| format!("grammatical word: {error:?}"))?;
        Ok(admitted
            .compare_text("")
            .err()
            .map_or_else(String::new, |mismatch| mismatch.to_string()))
    }

    /// Guards: Admitted syllable phones borrow their exact source slices and comparisons enforce
    ///   full equality.
    /// Kind: measurement
    /// Not a type: `SylWordRef` privately retains borrowed units and marks, with a mismatch
    ///   capability issued only after a failed comparison. Lifetimes enforce validity of the borrow
    ///   but cannot prove the chosen slice boundaries or comparison semantics.
    /// State: none
    /// Concurrency: none
    #[test]
    fn admitted_words_borrow_each_original_phone() -> Result<(), Box<dyn std::error::Error>> {
        let source = word("a:Na:O")?;
        let admitted = SylWordRef::new(&source)?;
        let [
            TokenRef::Unit { phone: first, .. },
            TokenRef::Unit { phone: second, .. },
        ] = admitted.tokens()
        else {
            return Err("two admitted phones".into());
        };
        assert!(std::ptr::eq(
            first.as_str(),
            &raw const source.as_str()[0..1]
        ));
        assert!(std::ptr::eq(
            second.as_str(),
            &raw const source.as_str()[3..4]
        ));
        assert!(admitted.compare_text("aa").is_ok());
        assert!(admitted.compare_text("a").is_err());
        assert!(admitted.compare_text("aaa").is_err());
        Ok(())
    }

    /// Guards: Grammar preserves unknown codes, bare marks and pauses while refusing malformed
    ///   units.
    /// Kind: boundary
    /// Not a type: `SylWordRef` privately retains borrowed units and marks, with a mismatch
    ///   capability issued only after a failed comparison. Actual Unicode and colon sequences still
    ///   need lexical judgement before private tokens can exist.
    /// State: none
    /// Concurrency: none
    #[test]
    fn borrowed_grammar_retains_marks_unknown_codes_and_pause_spelling()
    -> Result<(), Box<dyn std::error::Error>> {
        for (source, expected, illegal) in [
            ("ˈa:N‖b:?", "ˈa‖b", vec!['?']),
            ("a:\u{00a0}", "a", vec!['\u{00a0}']),
            ("a:N⁶:U‿:U⁀:U", "a⁶‿⁀", vec![]),
            ("^", "^", vec![]),
            ("(1:3.5)", "(1:3.5)", vec![]),
            ("t:Z", "t", vec!['Z']),
        ] {
            let source = word(source)?;
            let admitted = SylWordRef::new(&source)?;
            assert!(admitted.compare_text(expected).is_ok(), "{source}");
            assert_eq!(
                admitted
                    .compare_text("")
                    .err()
                    .ok_or("`err` was None")?
                    .to_string(),
                expected
            );
            assert_eq!(admitted.illegal_codes().collect::<Vec<_>>(), illegal);
        }
        for source in [
            "a",
            ":N",
            "a:",
            "a::",
            "⁶:U‿⁀",
            "aˈb:O",
            "a:N^:U",
            "a:N|:U",
            "a:N+:U",
        ] {
            assert!(SylWordRef::new(&word(source)?).is_err(), "{source:?}");
        }
        Ok(())
    }

    /// Bare marks stand between units and are kept, in place, by the
    /// reconstruction; a mark never takes a constituent code.
    /// Guards: Reconstruction removes constituent codes and retains bare marks in place.
    /// Kind: policy
    /// Not a type: `SylWordRef` privately retains borrowed units and marks, with a mismatch
    ///   capability issued only after a failed comparison. The source-borrowing representation
    ///   cannot decide which specified marks contribute to rule 1.3 comparison.
    /// State: none
    /// Concurrency: none
    #[test]
    fn bare_marks_stay_outside_lexical_phones() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            reconstruction("ˈa:Nˌb:O.c:N^d:O+e:N|f:C‖")?,
            "ˈaˌb.c^d+e|f‖"
        );
        assert_eq!(reconstruction("k:Oæ:Nt:C")?, "kæt");
        // An intra-word pause mid-word and word-final.
        assert_eq!(reconstruction("b:Oʌ:N^b:Oʌ:N")?, "bʌ^bʌ");
        assert_eq!(reconstruction("d:Oo:Nd:Oo:N^")?, "dodo^");
        assert_eq!(reconstruction("u̯:Ne̞:Nə:N^ˈtʰ:C^")?, "u̯e̞ə^ˈtʰ^");
        // A multibyte phone with a combining mark is one phone.
        assert_eq!(reconstruction("ʌ̾:N")?, "ʌ̾");
        Ok(())
    }

    /// Guards: Missing colon, empty phone, empty code and colon-as-code retain distinct refusals.
    /// Kind: boundary
    /// Not a type: `SylWordRef` privately retains borrowed units and marks, with a mismatch
    ///   capability issued only after a failed comparison. Raw malformed units must select the
    ///   appropriate refusal before grammar admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn each_malformed_unit_names_its_reason() -> Result<(), Box<dyn std::error::Error>> {
        for (source, expected) in [
            ("kæt", SylWordError::MissingColon("kæt".into())),
            (":N", SylWordError::EmptyPhone('N')),
            ("a:", SylWordError::EmptyCode),
            ("a::", SylWordError::InvalidCodeCharacter(':')),
        ] {
            assert_eq!(
                SylWordRef::new(&word(source)?).err(),
                Some(expected),
                "{source}"
            );
        }
        Ok(())
    }
}
