//! Optional public-trait controls require diagnostic-free admission before
//! inspecting a returned model. Recovery is a different outcome.

use talkbank_model::{ErrorCollector, ParseError, ParseOutcome};

/// A model paired with an observed empty diagnostic batch.
/// Only this consuming admission can construct the clean test state.
struct CleanParse<T>(T);

#[derive(Debug, thiserror::Error)]
enum UncleanParse {
    #[error("parse emitted diagnostics: {0:?}")]
    Diagnostics(Vec<ParseError>),
    #[error("parse rejected the input without diagnostics")]
    Rejected,
}

impl<T> CleanParse<T> {
    fn run(parse: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>) -> Result<Self, UncleanParse> {
        let errors = ErrorCollector::new();
        let result = parse(&errors);
        let diagnostics = errors.into_vec();
        if !diagnostics.is_empty() {
            return Err(UncleanParse::Diagnostics(diagnostics));
        }
        match result {
            ParseOutcome::Parsed(model) => Ok(Self(model)),
            ParseOutcome::Rejected => Err(UncleanParse::Rejected),
        }
    }

    fn into_model(self) -> T {
        self.0
    }
}

/// Guards: Public MOR parsing admits three authored items without diagnostics.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The pro/I, v/want and n/cookie-PL body must cross this trait entry point
///   with cardinality three.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_mor_tier() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result =
        CleanParse::run(|errors| p.parse_mor_tier("pro|I v|want n|cookie-PL .\n", 0, errors))
            .expect("diagnostic-free trait parse");
    let tier = result.into_model();
    assert_eq!(tier.items().len(), 3);
}

/// Guards: Public GRA parsing admits all three authored relations.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The SUBJ/ROOT/OBJ triples require diagnostic-free trait routing and retained
///   cardinality.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_gra_tier() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result =
        CleanParse::run(|errors| p.parse_gra_tier("1|2|SUBJ 2|0|ROOT 3|2|OBJ\n", 0, errors))
            .expect("diagnostic-free trait parse");
    let tier = result.into_model();
    assert_eq!(tier.relations().len(), 3);
}

/// Guards: Public ID parsing retains CHI from a complete header line.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The eng/corpus/CHI identity spelling must cross the header-aware trait
///   wrapper.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_id_header() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| {
        p.parse_id_header(
            "@ID:\teng|corpus|CHI|3;00.|female|typical||Child|||\n",
            0,
            errors,
        )
    })
    .expect("diagnostic-free trait parse");
    let id = result.into_model();
    assert_eq!(id.speaker.as_written(), "CHI");
}

/// Guards: Public MOR word parsing retains its analysis and refuses a trailing newline.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The original lexical features and explicit newline mutation independently
///   constrain both backends' single-word boundary.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_mor_word() {
    use talkbank_model::errors::ErrorCollector;
    use talkbank_model::{ChatParser, SemanticEq};
    let p = talkbank_parser_re2c::Re2cParser::new();
    let errors = ErrorCollector::new();
    // A word body is contiguous; a newline is a tier boundary, not part of it.
    let input = "verb|want-Fin-Ind-Pres";
    let result = p.parse_mor_word(input, 0, &errors);
    let word = result.into_option().expect("MOR word admission");
    assert_eq!(word.pos.as_str(), "verb");
    assert_eq!(word.lemma.as_str(), "want");
    assert!(errors.into_vec().is_empty());
    let canonical = talkbank_parser::TreeSitterParser::new().unwrap();
    let canonical_errors = ErrorCollector::new();
    let canonical_word = canonical
        .parse_mor_word(input, 0, &canonical_errors)
        .into_option()
        .unwrap();
    assert!(canonical_errors.into_vec().is_empty());
    assert!(word.semantic_eq(&canonical_word));
    {
        let input = format!("{input}\n");
        let native_errors = ErrorCollector::new();
        let canonical_errors = ErrorCollector::new();
        p.parse_mor_word(&input, 0, &native_errors);
        canonical.parse_mor_word(&input, 0, &canonical_errors);
        assert!(native_errors.into_vec().iter().any(ParseError::is_error));
        assert!(canonical_errors.into_vec().iter().any(ParseError::is_error));
    }
}

/// Guards: Public single-relation parsing retains numeric references.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The 1/2/SUBJ input independently specifies index one and head two.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_gra_relation() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| p.parse_gra_relation("1|2|SUBJ\n", 0, errors))
        .expect("diagnostic-free trait parse");
    let rel = result.into_model();
    assert_eq!(rel.index().get(), 1);
    assert_eq!(rel.head().as_raw(), 2);
}

/// Guards: Public main-tier parsing retains the speaker.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The hello/world source must cross the public trait wrapper and preserve CHI.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_main_tier() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| p.parse_main_tier("*CHI:\thello world .\n", 0, errors))
        .expect("diagnostic-free trait parse");
    let mt = result.into_model();
    assert_eq!(mt.speaker.to_string(), "CHI");
}

/// Guards: Public single-word parsing retains the exact original spelling.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The hello bytes must emerge as the same lexical word after diagnostic-free
///   admission.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_word() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let word = CleanParse::run(|errors| p.parse_word("hello", 0, errors))
        .expect("diagnostic-free trait parse")
        .into_model();
    assert_eq!(word.raw_text(), "hello");
}

/// Guards: Public single-word parsing retains the complete compound spelling.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The ice+cream bytes independently specify the exact source-rich word
///   payload.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_word_compound() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| p.parse_word("ice+cream", 0, errors))
        .expect("diagnostic-free trait parse");
    let word = result.into_model();
    assert_eq!(word.raw_text(), "ice+cream");
}

/// Guards: Public text-tier parsing retains content beside a timing bullet.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The hello/100_200/world source must admit nonempty segments through the
///   action-tier trait wrapper.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_text_tier_with_bullet() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| {
        p.parse_act_tier("hello \u{0015}100_200\u{0015} world\n", 0, errors)
    })
    .expect("diagnostic-free trait parse");
    let tier = result.into_model();
    assert!(!tier.content.segments.is_empty());
}

/// Guards: Every text-tier wrapper retains its exact label and complete body.
/// Kind: contract
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. Nine public methods must render their own
///   act/cod/com/exp/add/gpx/int/spa/sit labels with the independently specified body.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_all_text_tiers() {
    use talkbank_model::{ChatParser, WriteChat};
    let p = talkbank_parser_re2c::Re2cParser::new();
    let input = "some text content\n";
    let tier = CleanParse::run(|errors| p.parse_act_tier(input, 0, errors))
        .expect("diagnostic-free act tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%act:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_cod_tier(input, 0, errors))
        .expect("diagnostic-free cod tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%cod:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_com_tier(input, 0, errors))
        .expect("diagnostic-free com tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%com:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_exp_tier(input, 0, errors))
        .expect("diagnostic-free exp tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%exp:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_add_tier(input, 0, errors))
        .expect("diagnostic-free add tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%add:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_gpx_tier(input, 0, errors))
        .expect("diagnostic-free gpx tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%gpx:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_int_tier(input, 0, errors))
        .expect("diagnostic-free int tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%int:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_spa_tier(input, 0, errors))
        .expect("diagnostic-free spa tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%spa:\tsome text content");
    let tier = CleanParse::run(|errors| p.parse_sit_tier(input, 0, errors))
        .expect("diagnostic-free sit tier")
        .into_model();
    assert_eq!(tier.to_chat_string(), "%sit:\tsome text content");
}

/// Guards: Public phonology parsing retains two IPA words.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The two written IPA forms must survive PHO trait admission as two items.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_pho_tier() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| p.parse_pho_tier("hɛloʊ wɝld\n", 0, errors))
        .expect("diagnostic-free trait parse");
    let tier = result.into_model();
    assert_eq!(tier.items.len(), 2);
}

/// Guards: Public phonology-word parsing admits its original IPA spelling.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The hɛloʊ source must cross the single-word PHO boundary without
///   diagnostics.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_pho_word() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let _result = CleanParse::run(|errors| p.parse_pho_word("hɛloʊ\n", 0, errors))
        .expect("diagnostic-free trait parse");
}

/// Guards: Public file parsing retains the reference transcript lines.
/// Kind: transcript
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The compiled basic-conversation source exercises the complete file entry
///   point with a nonempty result.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_chat_file() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let input = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
    let result = CleanParse::run(|errors| p.parse_chat_file(input, 0, errors))
        .expect("diagnostic-free trait parse");
    let file = result.into_model();
    assert!(!file.lines().is_empty());
}

/// Guards: A returned recovered file is refused by clean fixture admission.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The authored undeclared-speaker example must emit error-severity E522 and
///   preserve diagnostic refusal rather than an internal fault.
/// State: none, the compiled authored E522 fixture and local parser observations.
/// Concurrency: none
#[test]
fn recovered_file_cannot_enter_clean_admission() {
    use talkbank_model::{ChatParser, ErrorCode};
    let source = include_str!("../../../../spec/rules/E522/participant-without-id.cha");
    let parser = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| {
        let recovered = parser.parse_chat_file(source, 0, errors);
        assert!(
            recovered.is_parsed(),
            "exercise recovery, not model refusal"
        );
        recovered
    });
    let UncleanParse::Diagnostics(diagnostics) = result.err().expect("recovery is not clean")
    else {
        panic!("the recovered model must be refused for its diagnostics");
    };
    assert!(
        diagnostics
            .iter()
            .any(|error| error.code == ErrorCode::SpeakerNotDefined)
    );
    assert!(
        diagnostics
            .iter()
            .all(|error| error.code != ErrorCode::InternalError)
    );
}

/// Guards: Public header parsing admits comment text.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The @Comment tab some-text source must cross the generic header wrapper
///   without diagnostics.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_header() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let _result = CleanParse::run(|errors| p.parse_header("@Comment:\tsome text\n", 0, errors))
        .expect("diagnostic-free trait parse");
}

/// Guards: Public utterance parsing retains its main and dependent tiers.
/// Kind: boundary
/// Not a type: CleanParse consumes the complete ParseOutcome and diagnostics before exposing a
///   model. Its admission prevents recovered or diagnostic-bearing parses from reaching positive
///   model inspection. The CHI hello main line and n/hello MOR line independently specify speaker
///   and a retained dependency.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn trait_parse_utterance() {
    use talkbank_model::ChatParser;
    let p = talkbank_parser_re2c::Re2cParser::new();
    let result = CleanParse::run(|errors| {
        p.parse_utterance("*CHI:\thello .\n%mor:\tn|hello .\n", 0, errors)
    })
    .expect("diagnostic-free trait parse");
    let utt = result.into_model();
    assert_eq!(utt.main.speaker.to_string(), "CHI");
    assert!(!utt.dependent_tiers.is_empty());
}
