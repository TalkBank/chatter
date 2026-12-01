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

//! Single-input equivalence probes: one hand-picked construct each, checked
//! for `semantic_eq` between the tree-sitter parser and the re2c oracle.
//!
//! These are the NARROW companions to the corpus-driven checks in
//! `equivalence_tests.rs`, which iterate fixture sets and the reference corpus.
//! When a divergence appears there, it names a file; here it names a construct.
//!
//! Corpus-wide equivalence is deliberately NOT here. It belongs to
//! `equivalence_tests.rs`, which walks every
//! reference file and isolate failures per file; a copy here would re-walk the
//! same tree with coarser reporting and, when the corpus is absent, pass while
//! testing nothing.

use talkbank_model::ChatParser;
use talkbank_model::SemanticEq;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::FragmentResults;

fn ts() -> TreeSitterParser {
    TreeSitterParser::new().expect("grammar loads")
}

// Test state re2c-model-study-input: native parsers run in memory on literal source bytes; two
// spec-driven tests also read one committed E208 or E316 fixture, read-only, to keep their
// reviewed claim bytes.

// Test concurrency re2c-model-study-isolation: each test owns its parsers, collectors and
// models; checkout inputs are read-only, and no test changes the environment (one locates the
// checkout through talkbank_repo::root, which reads CHATTER_REPO_ROOT or the current directory).

/// Reference replacements retain word structure and full-file source coordinates.
/// Guards: Reference replacements retain lexical structure and exact source spans.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The rocking+horse a+er b children replacements must slice their authored
///   full-file bytes.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn reference_replacement_words_are_structural_and_source_bound() {
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome, UtteranceContent, WriteChat};
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/reference/annotation/errors-and-replacements.cha"
    ));
    let errors = ErrorCollector::new();
    let parser = talkbank_parser_re2c::Re2cParser::new();
    let ParseOutcome::Parsed(file) = parser.parse_chat_file(source, 0, &errors) else {
        panic!("reference file rejected");
    };
    assert!(errors.is_empty(), "{:?}", errors.to_vec());
    let mut words = Vec::new();
    for utterance in file.utterances() {
        for item in &utterance.main.content.content {
            if let UtteranceContent::ReplacedWord(replaced) = item {
                for word in &replaced.replacement.words {
                    let spelling = word.to_chat_string();
                    assert_eq!(
                        source.get(word.location.span().expect("located").to_range()),
                        Some(spelling.as_str())
                    );
                    words.push(spelling);
                }
            }
        }
    }
    assert_eq!(words, ["rocking+horse", "a+er", "b", "children"]);
}

// ═══════════════════════════════════════════════════════════════
// Word equivalence tests (not ignored; these run in CI)
// ═══════════════════════════════════════════════════════════════

/// Guards: Simple word conversion agrees across backends and retains source placement.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The hello byte string must produce equal semantics and the complete zero-origin
///   source span.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_equivalence_simple() {
    let ts_word = ts().word_result("hello").unwrap();
    let re2c_word = re2c_word("hello");
    assert_eq!(
        re2c_word.location,
        talkbank_model::Location::Located(talkbank_model::Span::new(0, "hello".len()))
    );
    assert!(
        ts_word.semantic_eq(&re2c_word),
        "simple word mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_word).unwrap(),
        serde_json::to_string(&re2c_word).unwrap(),
    );
}

/// Guards: Compound word conversion agrees across independent backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The ice+cream plus marker must retain equal shared-model structure.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_equivalence_compound() {
    let ts_word = ts().word_result("ice+cream").unwrap();
    let re2c_word = re2c_word("ice+cream");
    assert!(
        ts_word.semantic_eq(&re2c_word),
        "compound word mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_word).unwrap(),
        serde_json::to_string(&re2c_word).unwrap(),
    );
}

/// Guards: Long colon runs preserve counts through both parser backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. Counts 1 2 255 256 257 and 1024 exercise native scanning width and exact CHAT
///   serialization.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_equivalence_lengthening() {
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};
    let tree_sitter = ts();
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    // The grammar permits any nonempty colon run. Check the old u8 boundary,
    // and require source preservation as well as agreement: both backends
    // previously narrowed the count, so agreement alone could hide data loss.
    for count in [1, 2, 255, 256, 257, 1024] {
        let input = format!("no{}", ":".repeat(count));
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(re2c_word) = re2c.parse_word(&input, 0, &errors) else {
            panic!("re2c rejected a lengthening run of {count}");
        };
        let ts_word = talkbank_parser_tests::test_error::fragment_result(|errors| {
            tree_sitter.parse_word(&input, 0, errors)
        })
        .unwrap();
        assert_eq!(re2c_word.to_chat(), input, "re2c lost lengthening");
        assert_eq!(ts_word.to_chat(), input, "tree-sitter lost lengthening");
        assert!(ts_word.semantic_eq(&re2c_word), "count={count}");
    }
}

/// Guards: Lengthening JSON refuses zero and preserves admitted default and long counts.
/// Kind: wire
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. Raw zero absent and 256 count objects exercise serde admission and colon output.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn lengthening_json_requires_a_nonzero_count() {
    use talkbank_model::{WordLengthening, WriteChat};
    assert!(serde_json::from_str::<WordLengthening>(r#"{"count":0}"#).is_err());
    let default: WordLengthening = serde_json::from_str("{}").unwrap();
    assert_eq!(
        default,
        WordLengthening::new(talkbank_model::Location::Unlocated)
    );
    assert_eq!(default.to_chat_string(), ":");
    let long: WordLengthening = serde_json::from_str(r#"{"count":256}"#).unwrap();
    assert_eq!(long.to_chat_string(), ":".repeat(256));
    assert_eq!(serde_json::to_value(long).unwrap()["count"], 256);
}

/// Guards: Form-marked words preserve equal semantics across parser backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The mama@f suffix bytes exercise actual native form-marker extraction.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_equivalence_form_marker() {
    let ts_word = ts().word_result("mama@f").unwrap();
    let re2c_word = re2c_word("mama@f");
    assert!(
        ts_word.semantic_eq(&re2c_word),
        "form marker mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_word).unwrap(),
        serde_json::to_string(&re2c_word).unwrap(),
    );
}

/// Guards: Parenthesized shortening preserves equal semantics across parser backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The be-cause shortening bytes determine the selected shared-model components.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_equivalence_shortening() {
    let ts_word = ts().word_result("(be)cause").unwrap();
    let re2c_word = re2c_word("(be)cause");
    assert!(
        ts_word.semantic_eq(&re2c_word),
        "shortening mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_word).unwrap(),
        serde_json::to_string(&re2c_word).unwrap(),
    );
}

/// Guards: Filler-prefixed words preserve equal semantics across parser backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The &-um bytes exercise native prefix classification.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_equivalence_filler() {
    let ts_word = ts().word_result("&-um").unwrap();
    let re2c_word = re2c_word("&-um");
    assert!(
        ts_word.semantic_eq(&re2c_word),
        "filler mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_word).unwrap(),
        serde_json::to_string(&re2c_word).unwrap(),
    );
}

/// Guards: Explicit language suffixes preserve equal semantics across parser backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The hao3@s:zho bytes exercise scoped language admission.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_equivalence_lang_suffix() {
    let ts_word = ts().word_result("hao3@s:zho").unwrap();
    let re2c_word = re2c_word("hao3@s:zho");
    assert!(
        ts_word.semantic_eq(&re2c_word),
        "lang suffix mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_word).unwrap(),
        serde_json::to_string(&re2c_word).unwrap(),
    );
}

// ═══════════════════════════════════════════════════════════════
// Main tier structure verification
// ═══════════════════════════════════════════════════════════════

/// Guards: Complete main-tier conversion preserves basic two-word semantics.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The hello world line exercises independent grammar and converter composition.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn main_tier_equivalence_simple() {
    let input = "*CHI:\thello world .\n";
    let ts_mt = ts().main_tier_result(input).unwrap();
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let re2c_mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    assert!(
        ts_mt.semantic_eq(&re2c_mt),
        "simple main tier mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_mt).unwrap(),
        serde_json::to_string(&re2c_mt).unwrap(),
    );
}

/// Guards: Complete main-tier conversion agrees for retraced content.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The repeated the retrace bytes must produce equal shared-model ordering.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn main_tier_equivalence_retrace() {
    let input = "*CHI:\tthe the [/] dog .\n";
    let ts_mt = ts().main_tier_result(input).unwrap();
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let re2c_mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    assert!(
        ts_mt.semantic_eq(&re2c_mt),
        "retrace main tier mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_mt).unwrap(),
        serde_json::to_string(&re2c_mt).unwrap(),
    );
}

/// Guards: Complete main-tier conversion agrees for an embedded compound.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The I want ice+cream line exercises compound placement within main-tier
///   conversion.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn main_tier_equivalence_compound() {
    let input = "*CHI:\tI want ice+cream .\n";
    let ts_mt = ts().main_tier_result(input).unwrap();
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let re2c_mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    assert!(
        ts_mt.semantic_eq(&re2c_mt),
        "compound main tier mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_mt).unwrap(),
        serde_json::to_string(&re2c_mt).unwrap(),
    );
}

/// Guards: Complete main-tier conversion agrees for an event item.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The &=laughs main-tier source must preserve equal event semantics.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn main_tier_equivalence_event() {
    let input = "*CHI:\t&=laughs .\n";
    let ts_mt = ts().main_tier_result(input).unwrap();
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let re2c_mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    assert!(
        ts_mt.semantic_eq(&re2c_mt),
        "event main tier mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_mt).unwrap(),
        serde_json::to_string(&re2c_mt).unwrap(),
    );
}

/// Guards: Complete main-tier conversion agrees for an embedded short pause.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The I pause want cookies sequence must preserve pause placement.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn main_tier_equivalence_pause() {
    let input = "*CHI:\tI (.) want cookies .\n";
    let ts_mt = ts().main_tier_result(input).unwrap();
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let re2c_mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    assert!(
        ts_mt.semantic_eq(&re2c_mt),
        "pause main tier mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_mt).unwrap(),
        serde_json::to_string(&re2c_mt).unwrap(),
    );
}

/// Guards: Complete main-tier conversion agrees for trailing-off termination.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The I was going to the +... bytes must retain the correct terminator variant.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn main_tier_equivalence_trailing_off() {
    let input = "*CHI:\tI was going to the +...\n";
    let ts_mt = ts().main_tier_result(input).unwrap();
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let re2c_mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    assert!(
        ts_mt.semantic_eq(&re2c_mt),
        "trailing off mismatch:\n  ts:   {}\n  re2c: {}",
        serde_json::to_string(&ts_mt).unwrap(),
        serde_json::to_string(&re2c_mt).unwrap(),
    );
}

/// Guards: MOR fragment conversion agrees across native parser backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The pro I verb want noun cookie plural bytes exercise actual grammar-model
///   agreement.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn mor_tier_equivalence() {
    let input = "pro|I v|want n|cookie-PL .\n";
    let errors = talkbank_model::errors::ErrorCollector::new();
    let ts_result = ts().parse_mor_tier(input, 0, &errors);
    let re2c_tier = talkbank_parser_re2c::Re2cParser
        .parse_mor_tier(input, 0, &talkbank_model::NullErrorSink)
        .into_option()
        .expect("native MOR tier parses directly to shared model");
    if let talkbank_model::ParseOutcome::Parsed(ts_tier) = ts_result {
        assert!(
            ts_tier.semantic_eq(&re2c_tier),
            "mor tier mismatch:\n  ts:   {}\n  re2c: {}",
            serde_json::to_string(&ts_tier).unwrap(),
            serde_json::to_string(&re2c_tier).unwrap(),
        );
    } else {
        panic!("ts rejected mor tier");
    }
}

/// Guards: GRA fragment conversion agrees across native parser backends.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The SUBJ ROOT OBJ relation triples exercise native dependency parsing.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn gra_tier_equivalence() {
    let input = "1|2|SUBJ 2|0|ROOT 3|2|OBJ\n";
    let errors = talkbank_model::errors::ErrorCollector::new();
    let ts_result = ts().parse_gra_tier(input, 0, &errors);
    let re2c_tier = talkbank_parser_re2c::Re2cParser
        .parse_gra_tier(input, 0, &errors)
        .into_option()
        .expect("a well formed GRA body parses");
    if let talkbank_model::ParseOutcome::Parsed(ts_tier) = ts_result {
        assert!(
            ts_tier.semantic_eq(&re2c_tier),
            "gra tier mismatch:\n  ts:   {}\n  re2c: {}",
            serde_json::to_string(&ts_tier).unwrap(),
            serde_json::to_string(&re2c_tier).unwrap(),
        );
    } else {
        panic!("ts rejected gra tier");
    }
}

// ═══════════════════════════════════════════════════════════════
// Full file equivalence
/// Parse a word using our re2c parser and convert to model Word.
fn re2c_word(input: &str) -> talkbank_model::model::Word {
    talkbank_parser_re2c::Re2cParser
        .word_result(input)
        .expect("re2c word fragment")
}

/// Both backends place every main-tier item at the same source span.
///
/// Pins the half of the picture that is correct, so the comparison below has a
/// fixed reference. Written while establishing why `E258` (consecutive commas)
/// is silent under re2c: that rule's comma lookup then FILTERED OUT
/// `Span::DUMMY`, so a dummy span switches the check off with no diagnostic.
/// Before the fix, re2c reported `Span::DUMMY` for all four items on this
/// input, through the whole-file path as well as the fragment API, so every
/// span-keyed rule was unreachable under `--parser=re2c`.
///
/// Words were fixed in the same arc: `WordWithAnnotations::raw_text` IS the
/// word's slice of the source, so `span_of` places it directly.
/// Guards: Both backends place all words and comma separators in the original file.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The hello double-comma world bytes must produce four located items with
///   identical geometry.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn whole_file_spans_are_reported() {
    let src = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
        @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello ,, world .\n@End\n";
    let ts_errors = talkbank_model::errors::ErrorCollector::new();
    use talkbank_model::ChatParser as _;
    let ts_file = ts().parse_chat_file_streaming(src, &ts_errors);
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let re_errors = talkbank_model::errors::ErrorCollector::new();
    let re_out = re2c.parse_chat_file(src, 0, &re_errors);

    let talkbank_model::ParseOutcome::Parsed(re2c_file) = re_out else {
        panic!("re2c must parse this input");
    };

    let item_spans = |f: &talkbank_model::ReadOnlyChatFile| -> Vec<talkbank_model::Location> {
        f.utterances()
            .flat_map(|u| u.main.content.content.iter())
            .filter_map(|item| {
                if let talkbank_model::model::UtteranceContent::Separator(sep) = item {
                    Some(sep.location())
                } else if let talkbank_model::model::UtteranceContent::Word(w) = item {
                    Some(w.location)
                } else {
                    None
                }
            })
            .collect()
    };
    let ts_spans = item_spans(&ts_file);
    assert_eq!(
        ts_spans.len(),
        4,
        "two words and two commas, got {ts_spans:?}"
    );
    assert!(
        ts_spans
            .iter()
            .all(|s| matches!(s, talkbank_model::Location::Located(_))),
        "tree-sitter must place every item, got {ts_spans:?}"
    );
    assert_eq!(
        item_spans(&re2c_file),
        ts_spans,
        "both backends must place every main-tier item identically"
    );
}

/// A word with internal structure must be placed too, not just a plain one,
/// and placed where tree-sitter places it. `whole_file_spans_are_reported`
/// cannot see this: every word in its input is a plain token.
/// Guards: Both backends place shortening words across multiple lexical tokens.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The fixed the he(l)lo world source replaces the ambient probe override and must
///   retain identical word geometry.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn multi_token_words_are_placed_too() {
    let input = "*CHI:\tthe he(l)lo world .\n";
    let ts_mt = ts().main_tier_result(input).unwrap();
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let re2c_mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    let spans = |mt: &talkbank_model::model::MainTier| -> Vec<talkbank_model::Location> {
        mt.content
            .content
            .iter()
            .filter_map(|i| {
                let talkbank_model::model::UtteranceContent::Word(w) = i else {
                    return None;
                };
                Some(w.location)
            })
            .collect()
    };
    assert_eq!(
        spans(&re2c_mt),
        spans(&ts_mt),
        "multi-token word spans differ"
    );
}

/// No diagnostic is reported TWICE by the re2c backend.
///
/// # A separate native-quality question
///
/// The same-verdict error comparison retains complete findings but does not require
/// diagnostic count identity. This native regression separately forbids a
/// redundant diagnostic from two producers for the same fault.
///
/// # Why that mattered
///
/// `parser/file.rs` carries hand-written token scans that MIRROR model rules,
/// each justified by a comment saying the model rule "cannot fire on this
/// parser's output because its X carry dummy spans". When the 2026-08-27 span
/// work made words and separators carry real spans, three of those model rules
/// became reachable and their mirrors were not removed, so re2c reported
/// E749, E764 and E765 twice each. Measured, not supposed.
///
/// A mirror is therefore only correct while its model rule is genuinely
/// unreachable, and this test is what notices when that stops being true.
/// Guards: Parse and model validation report each single-fault diagnostic once.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. Six malformed adjacency byte strings must reach a model and reveal duplicate
///   reporting across native and model producers.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn re2c_reports_no_diagnostic_twice() {
    use std::collections::BTreeMap;
    use talkbank_model::ChatParser as _;

    // One utterance per rule that has, or had, a mirror in `parser/file.rs`.
    let cases = [
        ("comma glued to next word", "hey ,you ."),
        ("prefixed form glued to preceding word", "dog&-um ."),
        ("separator glued to following content", "dog :and ."),
        ("pause glued to word", "hello(.) world ."),
        ("code glued to following content", "hello [/]x ."),
        ("consecutive commas", "hello ,, world ."),
    ];

    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let mut offenders = Vec::new();
    for (label, utterance) in cases {
        let src = format!(
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
             @ID:\teng|corpus|CHI|3;00.||||Child|||\n*CHI:\t{utterance}\n@End\n"
        );
        // PARSE AND VALIDATE, which is the boundary `chatter validate` uses.
        // Parsing alone does not run the model rules, and the whole point here
        // is that a parser mirror and a model rule can BOTH fire; a test below
        // that boundary sees one of the two and passes.
        let errors = talkbank_model::errors::ErrorCollector::new();
        let talkbank_model::ParseOutcome::Parsed(mut file) = re2c.parse_chat_file(&src, 0, &errors)
        else {
            panic!(
                "{label}: model admission is required before checking parse plus validation findings"
            );
        };
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            talkbank_model::model::TranscriptName::Anonymous,
        );
        let mut counts: BTreeMap<talkbank_model::ErrorCode, usize> = BTreeMap::new();
        for e in errors.into_vec() {
            *counts.entry(e.code).or_insert(0) += 1;
        }
        for (code, n) in counts {
            if n > 1 {
                offenders.push(format!(
                    "{label} ({utterance:?}): {code:?} reported {n} times"
                ));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "re2c reported these diagnostics more than once:\n  {}",
        offenders.join("\n  ")
    );
}

/// Word-body markers are placed at their own bytes: the lengthening run and
/// the compound marker inside `ba::ll+y` carry the spans of `::` and `+`.
/// Guards: Lengthening and compound markers retain their own source lexemes.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The `ba::ll+y` bytes must give the two-colon span and one-plus span independently
///   of the whole word.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn word_body_markers_are_placed_at_their_lexemes() {
    let input = "*CHI:\tba::ll+y .\n";
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let mt = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());
    let word = mt
        .content
        .content
        .iter()
        .find_map(|item| {
            let talkbank_model::model::UtteranceContent::Word(w) = item else {
                return None;
            };
            Some(w)
        })
        .expect("one word");
    let colons = input.find("::").unwrap();
    let plus = input.find('+').unwrap();
    let mut seen_lengthening = false;
    let mut seen_compound = false;
    for content in word.content() {
        if let talkbank_model::model::WordContent::Lengthening(run) = content {
            assert_eq!(run.count.get(), 2);
            assert_eq!(
                run.location,
                talkbank_model::Location::Located(talkbank_model::Span::new(colons, colons + 2))
            );
            seen_lengthening = true;
        } else if let talkbank_model::model::WordContent::CompoundMarker(marker) = content {
            assert_eq!(
                marker.location,
                talkbank_model::Location::Located(talkbank_model::Span::new(plus, plus + 1))
            );
            seen_compound = true;
        }
    }
    assert!(seen_lengthening && seen_compound, "{:?}", word.content());
}

/// Marker-only authored examples reject at the lexical word boundary.
/// Guards: Marker-only source is rejected at both word and main-tier admission.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. Four authored E316 marker-only specimens must fail the raw grammar boundary.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn marker_only_specs_cannot_construct_lexical_words() {
    for name in [
        "clitic-marker-without-lexical-material.cha",
        "fragment-prefix-and-clitic-marker-without-lexical-material.cha",
        "pitch-marker-without-lexical-material.cha",
        "ca-delimiters-and-pitch-markers-without-lexical-material.cha",
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E316/{name}"));
        let main = source.lines().find(|line| line.starts_with('*')).unwrap();
        assert!(
            talkbank_parser_re2c::Re2cParser
                .main_tier_result(main)
                .is_err(),
            "marker-only main tier admitted: {main}"
        );
        let body = main.split_once('\t').unwrap().1.strip_suffix(" .").unwrap();
        assert!(
            talkbank_parser_re2c::Re2cParser.word_result(body).is_err(),
            "marker-only word admitted: {body}"
        );
    }
}
