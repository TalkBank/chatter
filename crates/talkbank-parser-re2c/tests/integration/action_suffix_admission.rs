//! Actions cannot silently consume suffixes that require lexical word content.

use crate::fixture_utils::{CompletedNative, NativeSource};
use talkbank_model::ChatParser;

/// Guards: Action suffix faults retain errors through all native routes
/// Kind: contract
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Seven authored action-suffix cases still require actual grammar detection
///   through file main and utterance APIs at both caller origins. A fixed two-by-three array
///   retains the complete observation shape.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn action_suffixes_require_a_word_body_through_public_file_and_tier_routes() {
    /// Whether the example is legal input or rejected input.
    #[derive(Clone, Copy, PartialEq)]
    enum Input {
        Legal,
        Rejected,
    }
    let examples = [
        (
            include_str!("../../../../spec/rules/E342/standalone-action-with-explanation.cha"),
            "standalone-action-with-explanation.cha",
            Input::Legal,
        ),
        (
            include_str!("../../../../spec/rules/E342/omitted-word-with-form-suffix.cha"),
            "omitted-word-with-form-suffix.cha",
            Input::Legal,
        ),
        (
            include_str!("../../../../spec/rules/E342/omitted-word-with-language-suffix.cha"),
            "omitted-word-with-language-suffix.cha",
            Input::Legal,
        ),
        (
            include_str!("../../../../spec/rules/E342/omitted-word-with-pos-suffix.cha"),
            "omitted-word-with-pos-suffix.cha",
            Input::Legal,
        ),
        (
            include_str!("../../../../spec/rules/E342/form-suffix-without-a-word-body.cha"),
            "form-suffix-without-a-word-body.cha",
            Input::Rejected,
        ),
        (
            include_str!("../../../../spec/rules/E342/language-suffix-without-a-word-body.cha"),
            "language-suffix-without-a-word-body.cha",
            Input::Rejected,
        ),
        (
            include_str!("../../../../spec/rules/E342/pos-suffix-without-a-word-body.cha"),
            "pos-suffix-without-a-word-body.cha",
            Input::Rejected,
        ),
    ];
    let native = talkbank_parser_re2c::Re2cParser::new();
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let mut failures = Vec::new();
    for (source, label, input) in examples {
        let main = source.lines().find(|line| line.starts_with('*')).unwrap();
        // Rejected input, whether E342 itself or the code that now reports it.
        let invalid = input == Input::Rejected;
        for (name, observations) in [
            ("native", observe(&native, source, main)),
            ("tree", observe(&tree, source, main)),
        ] {
            for (route, observed) in observations.into_iter().flatten() {
                let origin = observed.source().whole_span().start();
                let parsed = observed.outcome().is_parsed();
                let errors = observed.findings();
                if (!invalid && !parsed) || errors.iter().any(|error| error.is_error()) != invalid {
                    failures.push(format!(
                        "{name} {route:?} example {label} origin {origin}: {errors:?}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[derive(Clone, Copy, Debug)]
enum Route {
    File,
    MainTier,
    Utterance,
}

fn observe<'source>(
    parser: &impl ChatParser,
    source: &'source str,
    main: &'source str,
) -> [[(Route, CompletedNative<'source, ()>); 3]; 2] {
    [0, 200].map(|origin| {
        [Route::File, Route::MainTier, Route::Utterance].map(|route| {
            let input = match route {
                Route::File => source,
                Route::MainTier | Route::Utterance => main,
            };
            let source = NativeSource::new(input, origin).unwrap();
            let observed = match route {
                Route::File => source
                    .file(parser)
                    .map(|observation| observation.discard_model()),
                Route::MainTier => source
                    .main(parser)
                    .map(|observation| observation.discard_model()),
                Route::Utterance => source
                    .utterance(parser)
                    .map(|observation| observation.discard_model()),
            }
            .expect("completed native action observation");
            (route, observed)
        })
    })
}
