// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! `Word::parts()` over what the parser builds: a word split at its compound,
//! linkage and clitic joins, each part spelled by the one owner of lexical
//! contribution. And `Word::joined`, the producer's route to the same shape.

use talkbank_model::ChatParser;
use talkbank_model::{
    Join, LexicalPart, LexicalPartRefusal, PartMaterial, Word, WordComposition, WordPartsRefusal,
};
use talkbank_parser::TreeSitterParser;

// Test concurrency talkbank-parser-tests-word-parts-from-source-isolation: each test owns its
// parser and the words it parses or builds.

// Test state talkbank-parser-tests-word-parts-from-source-state: word spellings are parsed in
// memory with the native grammar. No external state is required.

/// One spelling and the parts its parse must yield. The first part is
/// separate from the joined ones because only the first part has no join
/// before it, so an expectation cannot place a missing join mid-word.
struct ExpectedParts {
    /// The word as written.
    spelling: &'static str,
    /// The first part's material.
    first: PartMaterial<&'static str>,
    /// Each later part, after the join that precedes it, in order.
    joined: &'static [(Join, PartMaterial<&'static str>)],
    /// What the whole word is made of.
    composition: WordComposition,
}

impl ExpectedParts {
    /// A word with no join: one part, spelled `first`.
    const fn simple(spelling: &'static str, first: &'static str) -> Self {
        Self {
            spelling,
            first: PartMaterial::Spoken(first),
            joined: &[],
            composition: WordComposition::Simple,
        }
    }

    /// The parts as `WordParts::iter` reports them: (join before, material).
    fn in_order(&self) -> Vec<(Option<Join>, PartMaterial<&'static str>)> {
        std::iter::once((None, self.first))
            .chain(
                self.joined
                    .iter()
                    .map(|&(join, material)| (Some(join), material)),
            )
            .collect()
    }
}

/// Guards: a word's parts and joins come from the parsed structure, each part spelled by its
///   spoken contributions, so a consumer never scans text for `+`, `_` or `~`; a part holding
///   only CA repetition (`&-↫w-w-w↫`, a valid filler) is a part with no spelling, not an empty
///   one (parts() refused that valid word before); an omitted linkage component retains its
///   own spelling without being counted as pronounced material, and a linkage with every
///   component omitted is refused, so no consumer has to look for a pronounced part.
/// Kind: contract
/// Not a type: the split is typed (Join, PartIndex, nonempty WordParts), but which leaves a
///   parser emits for a spelling, and how lexical contribution spells them (a shortening
///   restored, CA repetition left out), is behaviour of the grammar and the lexical owner
///   together; only parsed spellings show the two agree.
/// State: [talkbank-parser-tests-word-parts-from-source-state]
/// Concurrency: [talkbank-parser-tests-word-parts-from-source-isolation]
#[test]
fn parts_follow_the_parsed_joins() {
    use Join::{Clitic, Compound, Linkage};
    use PartMaterial::{Omitted, Spoken};
    let parser = TreeSitterParser::new().unwrap();
    let cases = [
        ExpectedParts::simple("dog", "dog"),
        ExpectedParts::simple("(be)cause", "because"),
        ExpectedParts {
            spelling: "Santa_Claus",
            first: Spoken("Santa"),
            joined: &[(Linkage, Spoken("Claus"))],
            composition: WordComposition::Linkage,
        },
        ExpectedParts {
            spelling: "how_(about)",
            first: Spoken("how"),
            joined: &[(Linkage, Omitted("about"))],
            composition: WordComposition::Linkage,
        },
        ExpectedParts {
            spelling: "(a_b)c",
            first: Omitted("a"),
            joined: &[(Linkage, Spoken("bc"))],
            composition: WordComposition::Linkage,
        },
        ExpectedParts {
            spelling: "ice+cream",
            first: Spoken("ice"),
            joined: &[(Compound, Spoken("cream"))],
            composition: WordComposition::Compound,
        },
        ExpectedParts {
            spelling: "le~ha",
            first: Spoken("le"),
            joined: &[(Clitic, Spoken("ha"))],
            composition: WordComposition::Cliticized,
        },
        ExpectedParts {
            spelling: "ice+cream_truck",
            first: Spoken("ice"),
            joined: &[(Compound, Spoken("cream")), (Linkage, Spoken("truck"))],
            composition: WordComposition::Mixed,
        },
        ExpectedParts::simple("↫b-b↫boy", "boy"),
        // Only repeated material: a part, not an empty one, with no spelling.
        ExpectedParts {
            spelling: "&-↫w-w-w↫",
            first: PartMaterial::Repeated,
            joined: &[],
            composition: WordComposition::Simple,
        },
    ];
    for case in cases {
        let spelling = case.spelling;
        let word = talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(spelling, 0, errors)
        })
        .unwrap();
        let parts = word.parts().unwrap();
        let actual: Vec<_> = parts
            .iter()
            .map(|(_, join, part)| (join, part.material()))
            .collect();
        assert_eq!(actual, case.in_order(), "{spelling}");
        assert_eq!(parts.composition(), case.composition, "{spelling}");
    }
    // A part with no lexical material is refused, naming it.
    for (spelling, empty) in [("un++do", 1), ("hey+", 1), ("Lady_and_", 2), ("_Tramp", 0)] {
        let word = talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(spelling, 0, errors)
        })
        .expect("the word parses");
        let WordPartsRefusal::EmptyPart(refused) = word.parts().expect_err(spelling) else {
            panic!("{spelling}: the refusal names an empty part");
        };
        assert_eq!(refused.part().get(), empty, "{spelling}");
    }
    // A linkage of omitted components alone says nothing: no part to render.
    for spelling in ["(how)_(about)", "(a)_(b)_(c)"] {
        let word = talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(spelling, 0, errors)
        })
        .expect("the word parses");
        assert_eq!(
            word.parts().expect_err(spelling),
            WordPartsRefusal::NothingPronounced,
            "{spelling}"
        );
    }
}

/// Guards: a producer builds a joined word from admitted parts, which cannot smuggle a join or
///   marker in as text, and the result is the structure the parser reads from its spelling; a
///   linkage's %mor stem is built from those parts
/// Kind: contract
/// Not a type: `LexicalPart` refuses reserved characters by the registry's character class at
///   runtime, and that the built word and the parsed spelling agree is a round trip across the
///   writer and the grammar.
/// State: [talkbank-parser-tests-word-parts-from-source-state]
/// Concurrency: [talkbank-parser-tests-word-parts-from-source-isolation]
#[test]
fn a_joined_word_is_the_word_its_spelling_parses_to() {
    let parser = TreeSitterParser::new().unwrap();
    let part = |text: &str| LexicalPart::new(text).unwrap();
    let built = Word::joined(
        talkbank_model::Location::Unlocated,
        part("Santa"),
        [(Join::Linkage, part("Claus"))],
    );
    assert_eq!(built.to_chat(), "Santa_Claus");
    let parsed = talkbank_parser_tests::test_error::fragment_result(|errors| {
        parser.parse_word(&built.to_chat(), 0, errors)
    })
    .unwrap();
    let built_parts = built.parts().unwrap();
    let parsed_parts = parsed.parts().unwrap();
    assert!(
        built_parts
            .iter()
            .map(|(_, join, part)| (join, part.material()))
            .eq(parsed_parts
                .iter()
                .map(|(_, join, part)| (join, part.material())))
    );
    for (text, refusal) in [
        ("ice+cream", LexicalPartRefusal::Reserved('+')),
        ("how_about", LexicalPartRefusal::Reserved('_')),
        ("le~ha", LexicalPartRefusal::Reserved('~')),
        ("two words", LexicalPartRefusal::Reserved(' ')),
    ] {
        assert_eq!(LexicalPart::new(text), Err(refusal), "{text}");
    }
    assert!(matches!(
        LexicalPart::new(""),
        Err(LexicalPartRefusal::Empty(_))
    ));
    // A linkage's %mor stem is its written parts joined by `_`; a compound
    // is no linkage, so it cannot become a linkage stem.
    let stem = talkbank_model::MorStem::from_linkage(&parsed_parts.as_linkage().unwrap()).unwrap();
    assert_eq!(stem.as_str(), "Santa_Claus");
    let compound = talkbank_parser_tests::test_error::fragment_result(|errors| {
        parser.parse_word("ice+cream", 0, errors)
    })
    .unwrap();
    assert!(compound.parts().unwrap().as_linkage().is_none());
}
