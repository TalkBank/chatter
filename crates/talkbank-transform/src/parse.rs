//! CHAT parsing helpers for transform-oriented callers.
//!
//! These are thin convenience wrappers over `talkbank-parser` that keep
//! common parse-and-validate call patterns available in one place.

use talkbank_model::ErrorFreeChatFile;
use talkbank_model::model::ChatFile;
pub use talkbank_parser::TreeSitterParser;

/// Parse CHAT text, refusing incomplete attempts and error-severity findings.
///
/// A caller of `parse_strict` requires a completed, error-free parse, not
/// merely a recovered model, so it receives the [`ErrorFreeChatFile`] proof
/// that every writer takes. Ordinary warnings are allowed. The check is the
/// model's one admission ([`ErrorFreeChatFile::admit`]): a
/// [`talkbank_parser::ParseProduct::Built`] that carries an error-severity
/// diagnostic is an `Err` here, the same as
/// [`talkbank_parser::ParseProduct::Unbuildable`]; internal failures are
/// refused regardless of severity. Success does not certify model validity
/// or lossless serialization.
pub fn parse_strict(
    parser: &TreeSitterParser,
    chat_text: &str,
) -> Result<ErrorFreeChatFile, talkbank_model::ParseErrors> {
    strict_product(parser.parse_chat_file(chat_text))
}

fn strict_product(
    product: talkbank_parser::ParseProduct,
) -> Result<ErrorFreeChatFile, talkbank_model::ParseErrors> {
    ErrorFreeChatFile::admit(product).map_err(talkbank_model::ParseRefusal::into_parse_errors)
}

/// Check whether a parsed CHAT file has `@Options: dummy`.
///
/// Dummy files are pass-through placeholders that should not be processed by
/// any NLP pipeline.
pub fn is_dummy(chat_file: &ChatFile) -> bool {
    use talkbank_model::model::ChatOptionFlag;

    chat_file
        .option_flags()
        .any(|f| matches!(f, ChatOptionFlag::Unsupported(s) if s.as_str() == "dummy"))
}

/// Check whether a parsed CHAT file has `@Options: NoAlign`.
///
/// Files with `NoAlign` should skip forced alignment and be output unchanged by
/// alignment-oriented commands.
pub fn is_no_align(chat_file: &ChatFile) -> bool {
    chat_file.option_flags().any(|f| f.skips_alignment())
}

/// Check whether a parsed CHAT file carries the `@Options: CA` flag.
///
/// A CONSUMER POLICY, not a format fact: this crate skips morphotagging on such
/// files by default. It asks about the flag's presence, so it does not name a
/// `CaOptionEffect`; the flag says nothing about whether the file uses
/// CA-originated notation.
pub fn is_ca(chat_file: &ChatFile) -> bool {
    chat_file.option_flags().any(|f| {
        matches!(
            f,
            talkbank_model::model::ChatOptionFlag::Known(
                talkbank_model::model::KnownChatOptionFlag::Ca
            )
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
@ID:\teng|test|CHI||female|||Target_Child|||\n*CHI:\thello world .\n@End\n";

    const DUMMY_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Options:\tdummy\n\
@Participants:\tCHI Target_Child\n@ID:\teng|test|CHI||female|||Target_Child|||\n\
*CHI:\thello world .\n@End\n";

    const NOALIGN_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Options:\tNoAlign\n\
@Participants:\tCHI Target_Child\n@ID:\teng|test|CHI||female|||Target_Child|||\n\
*CHI:\thello world .\n@End\n";

    const BULLETS_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Options:\tbullets\n\
@Participants:\tCHI Target_Child\n@ID:\teng|test|CHI||female|||Target_Child|||\n\
*CHI:\thello world .\n@End\n";

    // Test concurrency talkbank-transform-parse-isolation: independent immutable inputs and parser
    // owners permit parallel execution without shared mutable fixtures.

    // Test state talkbank-transform-parse-state: each case owns its native parser and resulting
    // model because these contracts include actual grammar lowering.

    /// Guards: Strict parsing refuses producer faults in built and unbuildable products while
    ///   allowing ordinary warnings.
    /// Kind: boundary
    /// Not a type: Severity is derived from each code, but which findings refuse a built model
    ///   is the admission's policy: an injected E001, an E207 error and a W347 warning plus an
    ///   empty unbuildable product cross the admission boundary.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn strict_product_refuses_internal_failures() {
        use talkbank_model::{ErrorCode, ParseError, Span};
        use talkbank_parser::ParseProduct;

        use talkbank_parser_tests::test_error::ParseProductTestExt;

        let parser = TreeSitterParser::new().expect("parser");
        let file = parser
            .parse_chat_file(include_str!(
                "../../../corpus/reference/core/basic-conversation.cha"
            ))
            .expect_built();
        let fault =
            ParseError::at_span(ErrorCode::InternalError, Span::new(0, 1), "producer fault");
        for product in [
            ParseProduct::Built {
                file: file.clone(),
                diagnostics: vec![fault.clone()],
            },
            ParseProduct::Unbuildable {
                diagnostics: vec![fault],
            },
        ] {
            let errors = strict_product(product)
                .expect_err("internal failure")
                .into_error_vec();
            assert_eq!(errors.len(), 1);
            assert_eq!(errors[0].code, ErrorCode::InternalError);
        }
        let built = |code| {
            strict_product(ParseProduct::Built {
                file: file.clone(),
                diagnostics: vec![ParseError::at_span(code, Span::new(0, 1), "input finding")],
            })
        };
        assert!(built(ErrorCode::UnresolvedOverlapStart).is_ok());
        let errors = built(ErrorCode::UnknownAnnotation)
            .expect_err("input error")
            .into_error_vec();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, ErrorCode::UnknownAnnotation);
        assert!(
            strict_product(ParseProduct::Unbuildable {
                diagnostics: vec![]
            })
            .is_err()
        );
    }

    /// Guards: The minimal complete transcript enters the strict adapter with one speech turn.
    /// Kind: boundary
    /// Not a type: Actual CHAT bytes must produce a usable native model through the public
    ///   strict wrapper.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn test_parse_strict_round_trip_basics() {
        let parser = TreeSitterParser::new().expect("tree-sitter parser");
        let chat_file = parse_strict(&parser, MINIMAL_CHAT).expect("strict parse");
        assert_eq!(chat_file.utterances().count(), 1);
    }

    /// Guards: The dummy option selects placeholder consumer policy.
    /// Kind: boundary
    /// Not a type: The literal dummy header must survive native lowering and select the
    ///   predicate.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn test_is_dummy_with_dummy_option() {
        let parser = TreeSitterParser::new().expect("tree-sitter parser");
        let chat_file = parse_strict(&parser, DUMMY_CHAT).expect("admitted option fixture");
        assert!(is_dummy(&chat_file));
    }

    /// Guards: A transcript without options remains eligible for normal processing.
    /// Kind: boundary
    /// Not a type: Absence in actual parsed header bytes must yield the negative dummy
    ///   verdict.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn test_is_dummy_without_options() {
        let parser = TreeSitterParser::new().expect("tree-sitter parser");
        let chat_file = parse_strict(&parser, MINIMAL_CHAT).expect("admitted option fixture");
        assert!(!is_dummy(&chat_file));
    }

    /// Guards: The bullets option cannot select dummy consumer policy.
    /// Kind: boundary
    /// Not a type: The parsed bullets token must remain distinct from the unsupported dummy
    ///   token.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn test_is_dummy_with_other_options() {
        let parser = TreeSitterParser::new().expect("tree-sitter parser");
        let chat_file = parse_strict(&parser, BULLETS_CHAT).expect("admitted option fixture");
        assert!(!is_dummy(&chat_file));
    }

    /// Guards: NoAlign selects alignment-skipping consumer policy.
    /// Kind: boundary
    /// Not a type: The literal NoAlign header must reach its typed option and select the
    ///   predicate.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn test_is_no_align_with_noalign_option() {
        let parser = TreeSitterParser::new().expect("tree-sitter parser");
        let chat_file = parse_strict(&parser, NOALIGN_CHAT).expect("admitted option fixture");
        assert!(is_no_align(&chat_file));
    }

    /// Guards: Missing options preserve alignment eligibility.
    /// Kind: boundary
    /// Not a type: A parsed transcript with no options must yield the negative alignment-skip
    ///   verdict.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn test_is_no_align_without_options() {
        let parser = TreeSitterParser::new().expect("tree-sitter parser");
        let chat_file = parse_strict(&parser, MINIMAL_CHAT).expect("admitted option fixture");
        assert!(!is_no_align(&chat_file));
    }

    /// Guards: Dummy alone does not assert NoAlign.
    /// Kind: boundary
    /// Not a type: The separately parsed dummy header must not select the alignment flag.
    /// State: [talkbank-transform-parse-state]
    /// Concurrency: [talkbank-transform-parse-isolation]
    #[test]
    fn test_is_no_align_with_dummy_option() {
        let parser = TreeSitterParser::new().expect("tree-sitter parser");
        let chat_file = parse_strict(&parser, DUMMY_CHAT).expect("admitted option fixture");
        assert!(!is_no_align(&chat_file));
    }
}
