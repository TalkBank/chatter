//! Typed shortening structure, not cleaned spelling, owns spoken-content validity.

use talkbank_model::model::{ChatFile, TranscriptName};
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};

#[derive(Clone, Copy)]
enum Control {
    Shortened,
    Bare,
    CaOmission,
}

impl Control {
    /// The control's example, relative to `spec/`.
    fn example(self) -> &'static str {
        match self {
            Self::Shortened => {
                "rules/E209/entirely-shortened-untranscribed-spellings-have-no-spoken-co.cha"
            }
            Self::Bare => {
                "rules/E209/bare-untranscribed-markers-retain-spoken-content-eligibility.cha"
            }
            Self::CaOmission => {
                "rules/E209/ca-normalizes-parenthesized-marker-spellings-as-omissions.cha"
            }
        }
    }
    fn codes(self) -> Vec<ErrorCode> {
        match self {
            Self::Shortened => vec![ErrorCode::EmptySpokenContent; 3],
            Self::Bare | Self::CaOmission => vec![],
        }
    }
}

/// Guards: E209 distinguishes entirely shortened markers bare markers and preserved CA omissions
/// Kind: policy
/// Not a type: Control is closed and owns each authored title and expected diagnostic sequence.
///   Parser-produced and actual JSON-imported models are reviewed independently because source
///   provenance is deliberately absent from the wire. The exact three authored E209 spellings
///   select language policy after parsing. Native and imported models must emit precisely the
///   declared codes through both backends.
/// State: The committed E209 specification is read-only. Real parsers JSON buffers and collectors
///   are owned locally. No mutable external resource is used.
/// Concurrency: Each backend and observation is owned by this invocation. Specification inputs are
///   immutable.
#[test]
fn shortening_only_markers_cannot_bypass_spoken_content_validation() {
    let tree = talkbank_parser::TreeSitterParser::new().expect("parser");
    let native = talkbank_parser_re2c::Re2cParser::new();
    for control in [Control::Shortened, Control::Bare, Control::CaOmission] {
        let source = talkbank_parser_tests::repo_paths::spec_example(control.example());
        fn check(parser: &impl ChatParser, source: &str, control: Control) {
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(source, 0, &errors)
                .into_option()
                .expect("file");
            assert!(errors.is_empty(), "{:?}", errors.into_vec());
            let decoded: ChatFile = talkbank_parser_tests::test_error::json_import(
                &serde_json::to_string(&file).expect("wire"),
            )
            .expect("model");
            for round_trip in
                talkbank_parser_tests::test_error::RoundTripFile::both(&file, Some(&decoded))
            {
                let errors = ErrorCollector::new();
                round_trip.report_copy(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &errors,
                    TranscriptName::Anonymous,
                );
                assert_eq!(
                    errors
                        .into_vec()
                        .iter()
                        .map(|error| error.code)
                        .collect::<Vec<_>>(),
                    control.codes(),
                    "{}: {}",
                    parser.parser_name(),
                    control.example()
                );
            }
        }
        check(&tree, &source, control);
        check(&native, &source, control);
    }
}
