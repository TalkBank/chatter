//! A model enters comparison only together with its own completed diagnostics.

use talkbank_model::{
    CompletedDiagnostics, ErrorCollector, ParseOutcome, SemanticDiff, SemanticEq,
};

struct CleanModel<T> {
    model: T,
    _warnings: talkbank_model::ParseWarnings,
}

/// Why an observation holds no clean model.
enum Refusal {
    /// The parser reported its own failure: a backend defect on any input.
    Internal(String),
    /// The parser reported a finding about the input, or refused it.
    Diagnosed(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Internal(reason) | Self::Diagnosed(reason) => f.write_str(reason),
        }
    }
}

impl<T> CleanModel<T> {
    fn observe(parse: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>) -> Result<Self, Refusal> {
        let sink = ErrorCollector::new();
        let outcome = parse(&sink);
        let completed = CompletedDiagnostics::admit(sink.into_vec())
            .map_err(|failure| Refusal::Internal(format!("internal parse failure: {failure:?}")))?;
        let warnings = talkbank_model::ParseWarnings::from_completed(completed)
            .map_err(|errors| Refusal::Diagnosed(format!("parse errors: {errors:?}")))?;
        match outcome {
            ParseOutcome::Parsed(model) => Ok(Self {
                model,
                _warnings: warnings,
            }),
            ParseOutcome::Rejected => {
                Err(Refusal::Diagnosed("rejected without a model".to_owned()))
            }
        }
    }
}

/// Policy witnesses may inspect only a model admitted with its own diagnostics.
pub(super) fn check_parse<T>(
    parse: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
    check: impl FnOnce(&T) -> Result<(), String>,
) -> Result<(), String> {
    let CleanModel { model, .. } =
        CleanModel::observe(parse).map_err(|refusal| refusal.to_string())?;
    check(&model)
}

/// What a comparison demands of the two parsers' observations.
#[derive(Clone, Copy, Debug)]
pub(super) enum Demand {
    /// A valid example's fragment: both parsers admit it cleanly, to equal models.
    BothAdmitEqual,
    /// A fragment of an example claimed to carry a diagnostic. Its bytes may
    /// be clean (the finding lies elsewhere in the file, or only validation
    /// raises it) or not. Which parser reports which finding, and the shape
    /// of a model either admits around a finding, are not specified (neither
    /// diagnostic parity nor recovery fidelity is a goal). What is specified:
    /// neither parser fails internally on them.
    NoInternalFailure,
}

pub(super) fn compare_parses<T: SemanticEq + SemanticDiff>(
    primary: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
    native: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
) -> Result<(), String> {
    compare_under(Demand::BothAdmitEqual, primary, native)
}

pub(super) fn compare_under<T: SemanticEq + SemanticDiff>(
    demand: Demand,
    primary: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
    native: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
) -> Result<(), String> {
    let (left, right) = (CleanModel::observe(primary), CleanModel::observe(native));
    match demand {
        Demand::NoInternalFailure => match (left, right) {
            (Err(Refusal::Internal(left)), _) => Err(format!("tree-sitter {left}")),
            (_, Err(Refusal::Internal(right))) => Err(format!("re2c {right}")),
            (Ok(_) | Err(Refusal::Diagnosed(_)), Ok(_) | Err(Refusal::Diagnosed(_))) => Ok(()),
        },
        Demand::BothAdmitEqual => match (left, right) {
            (Ok(CleanModel { model: left, .. }), Ok(CleanModel { model: right, .. }))
                if left.semantic_eq(&right) =>
            {
                Ok(())
            }
            (Ok(CleanModel { model: left, .. }), Ok(CleanModel { model: right, .. })) => Err(
                format!("semantic mismatch: {}", left.semantic_diff(&right).render()),
            ),
            (Err(left), Err(right)) => Err(format!("tree-sitter {left}; re2c {right}")),
            (Err(left), Ok(_)) => Err(format!("tree-sitter {left}")),
            (Ok(_), Err(right)) => Err(format!("re2c {right}")),
        },
    }
}

/// Guards: Semantic comparison accepts only its own completed error-free parser observations;
///   under the error-example demand a finding passes but an internal failure does not
/// Kind: boundary
/// Not a type: CleanModel consumes intrinsic completion and ParseWarnings admission. Typed
///   word values and local callbacks isolate the boundary where raw findings and outcomes
///   determine which backend to report, whether a warning passes, and when semantic comparison runs.
/// State: none
/// Concurrency: none
#[test]
fn comparison_refuses_mismatch_rejection_and_error_bearing_models() -> Result<(), super::Failure> {
    use talkbank_model::{ErrorCode, ErrorSink, Location, ParseError, Word, WordText};

    let first = Word::new(
        Location::Unlocated,
        WordText::from(talkbank_model::word_text!("cat")),
    );
    let second = Word::new(
        Location::Unlocated,
        WordText::from(talkbank_model::word_text!("dog")),
    );
    let parse = |_: &ErrorCollector| ParseOutcome::Parsed(first.clone());
    let different = |_: &ErrorCollector| ParseOutcome::Parsed(second.clone());
    let unavailable = |_: &ErrorCollector| ParseOutcome::Rejected;
    compare_parses(parse, parse)?;
    for mismatch in [
        compare_parses(parse, different),
        compare_parses(different, parse),
    ] {
        let Err(reason) = mismatch else {
            return Err("different words passed comparison".into());
        };
        assert!(reason.starts_with("semantic mismatch: "), "{reason}");
    }
    assert_eq!(
        compare_parses(parse, unavailable)
            .as_ref()
            .map_err(String::as_str),
        Err("re2c rejected without a model")
    );
    assert_eq!(
        compare_parses(unavailable, parse)
            .as_ref()
            .map_err(String::as_str),
        Err("tree-sitter rejected without a model")
    );
    assert_eq!(
        compare_parses::<Word>(unavailable, unavailable)
            .as_ref()
            .map_err(String::as_str),
        Err("tree-sitter rejected without a model; re2c rejected without a model")
    );
    for code in [ErrorCode::UnparsableContent, ErrorCode::InternalError] {
        let diagnosed = |sink: &ErrorCollector| {
            sink.report(ParseError::at_location(
                code,
                Location::Unlocated,
                "planted finding",
            ));
            parse(sink)
        };
        let phase = if code == ErrorCode::InternalError {
            "internal parse failure: "
        } else {
            "parse errors: "
        };
        for (backend, result) in [
            ("re2c", compare_parses(parse, diagnosed)),
            ("tree-sitter", compare_parses(diagnosed, parse)),
        ] {
            let Err(reason) = result else {
                return Err(format!("{backend} accepted {code:?}").into());
            };
            assert!(
                reason.starts_with(&format!("{backend} {phase}")),
                "{reason}"
            );
        }
    }
    let ordinary_warning = |sink: &ErrorCollector| {
        sink.report(ParseError::at_location(
            ErrorCode::MediaFilenameNonCanonicalUnicode,
            Location::Unlocated,
            "planted ordinary warning",
        ));
        parse(sink)
    };
    compare_parses(parse, ordinary_warning)?;
    // A fragment of an example claimed to carry a diagnostic: a finding or
    // a different recovered model passes, an internal failure does not.
    let finding = |sink: &ErrorCollector| {
        sink.report(ParseError::at_location(
            ErrorCode::UnparsableContent,
            Location::Unlocated,
            "planted finding",
        ));
        parse(sink)
    };
    let internal = |sink: &ErrorCollector| {
        sink.report(ParseError::at_location(
            ErrorCode::InternalError,
            Location::Unlocated,
            "planted failure",
        ));
        parse(sink)
    };
    let lenient = Demand::NoInternalFailure;
    compare_under(lenient, parse, parse)?;
    compare_under(lenient, finding, parse)?;
    compare_under(lenient, parse, unavailable)?;
    compare_under(lenient, unavailable, unavailable)?;
    compare_under(lenient, parse, different)?;
    for refused in [
        compare_under(lenient, internal, parse),
        compare_under(lenient, unavailable, internal),
    ] {
        if refused.is_ok() {
            return Err("an error-example comparison passed an internal failure".into());
        }
    }
    Ok(())
}
