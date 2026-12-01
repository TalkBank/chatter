//! Error Scenario Tests
//!
//! Tests for malformed word input - verifies error handling
//!
//! Native parser controls check error handling is consistent.

use super::*;

// Test concurrency property-tests-modules-error-scenarios-isolation: each control owns independent
// parser state.

// Test state property-tests-modules-error-scenarios-state: each control owns a native parser over
// its declared immutable malformed token. No external resource is used.

/// Verifies empty input is rejected by both parser implementations.
/// Guards: Native word admission rejects zero-length source input.
/// Kind: boundary
/// Not a type: Raw word admission owns native lexical refusal before a model capability exists. An
///   actual empty string must yield refusal through the public standalone-word parser.
/// State: [property-tests-modules-error-scenarios-state]
/// Concurrency: [property-tests-modules-error-scenarios-isolation]
#[test]
fn error_empty_word() -> Result<(), TestError> {
    let [parser] = parser_suite()?;
    let result = parser.parse_word("");
    if result.is_ok() {
        return Err(TestError::Failure(format!(
            "[{}] Empty input should error",
            parser.name()
        )));
    }
    Ok(())
}

/// Verifies unclosed shortening spans are rejected.
/// Guards: Native word admission rejects an unclosed shortening.
/// Kind: boundary
/// Not a type: Raw word admission owns native lexical refusal before a model capability exists. The
///   exact hel-open-parenthesis-lo token must yield refusal through the public word entry point.
/// State: [property-tests-modules-error-scenarios-state]
/// Concurrency: [property-tests-modules-error-scenarios-isolation]
#[test]
fn error_unclosed_shortening() -> Result<(), TestError> {
    let [parser] = parser_suite()?;
    let result = parser.parse_word("hel(lo");
    if result.is_ok() {
        return Err(TestError::Failure(format!(
            "[{}] Unclosed shortening should error",
            parser.name()
        )));
    }
    Ok(())
}

/// Verifies dangling form-type markers are rejected.
/// Guards: Native word admission rejects an empty form-marker suffix.
/// Kind: boundary
/// Not a type: The standalone-word API must refuse the authored E202 fragment
///   through ordinary completion, which neither the whole-file verdict nor the
///   invalid-fragment deck's internal-failure check establishes.
/// State: A local parser and the committed CHAT example embedded in the test binary.
/// Concurrency: [property-tests-modules-error-scenarios-isolation]
#[test]
fn error_missing_form_type() -> Result<(), TestError> {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/rules/E202/a-form-marker-with-no-form.cha"
    ));
    let fragment = source
        .lines()
        .find_map(|line| line.strip_prefix("*CHI:\t"))
        .and_then(|body| body.split_ascii_whitespace().next())
        .ok_or_else(|| TestError::Failure("E202 example has no word fragment".to_owned()))?;
    let [parser] = parser_suite()?;
    let refusal = parser.parse_word(fragment).err().ok_or_else(|| {
        TestError::Failure(format!(
            "[{}] Accepted malformed fragment {fragment:?}",
            parser.name()
        ))
    })?;
    talkbank_model::CompletedDiagnostics::admit(refusal.errors)
        .map_err(|failure| TestError::Failure(failure.to_string()))?;
    Ok(())
}

/// Verifies unknown form-type markers are rejected.
/// Undeclared markers are diagnosed during typed word lowering.
/// Guards: Native word admission rejects an unsupported form suffix.
/// Kind: boundary
/// Not a type: Raw word admission owns native lexical refusal before a model capability exists. The
///   exact hello-at-z token must yield lexical refusal under the selected form vocabulary.
/// State: [property-tests-modules-error-scenarios-state]
/// Concurrency: [property-tests-modules-error-scenarios-isolation]
#[test]
fn error_invalid_form_type() -> Result<(), TestError> {
    let [parser] = parser_suite()?;
    let result = parser.parse_word("hello@z");
    if result.is_ok() {
        return Err(TestError::Failure(format!(
            "[{}] Invalid form type should error",
            parser.name()
        )));
    }
    Ok(())
}
