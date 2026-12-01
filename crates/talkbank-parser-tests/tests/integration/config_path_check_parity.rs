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

//! Pins the five checks that `ChatFile::validate_with_config` was missing
//! relative to `ChatFile::validate` until they were unified into one shared
//! check sequence (`run_validation_checks`): E544, E552, E752, E755, and the
//! `check_cross_header_consistency` family (E519/E532 in their cross-header
//! role).
//!
//! Before that unification, `talkbank-transform`'s worker only reached
//! `validate_with_config` when `--strict-linkers` was passed, so the gap was
//! invisible in ordinary use. `validate_with_config` (via
//! `validate_with_alignment_and_config`) is now the ALWAYS-taken path for
//! every `chatter validate` run (suppression joins the rule set upstream of
//! validation), so if any of these five silently stopped firing under that
//! path, nothing else would catch it: the model-level corpus tests only
//! exercise `validate_with_alignment`, never the config path.
//!
//! `E544`/`E552`/`E752`/`E755` reuse the specification's own example files
//! (real spec-authored CHAT, preferred over hand-written), named by path.
//! `check_cross_header_consistency`'s two rules
//! (CHECK 122: `@ID` language not in `@Languages`; CHECK 142: `@ID` role
//! disagrees with `@Participants`) have no existing fixture anywhere in the
//! corpus (grep confirms no spec references either CHECK number), so those
//! two get minimal hand-written fixtures, isolated so each triggers through
//! ONLY the cross-header call site and not any other E519/E532 call site
//! (both codes have other, unrelated origins elsewhere in the validator).

use std::path::Path;
use talkbank_model::ChatParser;
use talkbank_model::model::FileStem;
use talkbank_model::model::TranscriptName;

use talkbank_model::{ErrorCode, ErrorCollector, ParseOutcome, RuleSelection};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

/// Parse `content` and run `ChatFile::validate_with_config` (the path that
/// was missing these checks), returning every parse + validation code
/// produced. `rules` is a plain default `RuleSelection::new()` in every
/// caller below: the point is that the CONFIG-PATH FUNCTION ITSELF must
/// still run the full check sequence, independent of what the config
/// actually overrides.
fn codes_through_config_path(
    content: &str,
    name: TranscriptName<'_>,
) -> Result<Vec<String>, TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let parse_errors = ErrorCollector::new();
    let parse_result = ChatParser::parse_chat_file(&parser, content, 0, &parse_errors);
    let mut codes: Vec<String> = parse_errors
        .to_vec()
        .iter()
        .map(|e| e.code.to_string())
        .collect();

    let ParseOutcome::Parsed(mut chat_file) = parse_result else {
        return Err(TestError::Failure(format!(
            "fixture did not parse; codes so far: {codes:?}"
        )));
    };

    let validation_errors = ErrorCollector::new();
    chat_file.report(
        talkbank_model::validation::ReportCoverage::new(
            RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &validation_errors,
        name,
    );
    codes.extend(
        validation_errors
            .to_vec()
            .iter()
            .map(|e| e.code.to_string()),
    );
    Ok(codes)
}

/// Assert that `code` fires through the config path on the example file
/// `example`, named relative to `spec/` (`rules/E544/audio-without-timing.cha`).
///
/// The code is passed as an [`ErrorCode`], never as a string beside a fixture
/// name, so the expected code is stated once and checked by the compiler.
fn assert_fixture_code_fires_through_config_path(
    code: ErrorCode,
    example: &str,
) -> Result<(), TestError> {
    let path = talkbank_parser_tests::repo_paths::spec_path(example);
    let content = std::fs::read_to_string(&path)
        .map_err(|err| TestError::Failure(format!("failed to read {}: {err}", path.display())))?;
    let stem = Path::new(
        path.file_name()
            .ok_or_else(|| TestError::Failure(format!("{example}: no file name")))?,
    )
    .with_extension("");
    let codes = codes_through_config_path(&content, TranscriptName::for_path(&stem))?;
    assert!(
        codes.iter().any(|c| c == code.as_str()),
        "{example}: expected {} through validate_with_config, got {codes:?}",
        code.as_str()
    );
    Ok(())
}

// Test concurrency talkbank-parser-tests-config-path-check-parity-isolation: local
// parsers/models/collectors and read-only canonical files.

// Test state talkbank-parser-tests-config-path-check-parity-state: canonical spec files are
// immutable read inputs; cross-header rows are in-memory source text.

/// Guards: config path retains E544 from its canonical spec
/// Kind: boundary
/// Not a type: The ErrorCode argument states the expected code once, checked by the compiler;
///   typed RuleSelection chooses the shared validation path. Actual source must
///   still reach media linkage checks.
/// State: [talkbank-parser-tests-config-path-check-parity-state]
/// Concurrency: [talkbank-parser-tests-config-path-check-parity-isolation]
#[test]
fn e544_media_linkage_without_timing_fires_through_config_path() -> Result<(), TestError> {
    assert_fixture_code_fires_through_config_path(
        ErrorCode::MediaLinkageWithoutTiming,
        "rules/E544/audio-without-timing.cha",
    )
}

/// Guards: config path retains E552 from its canonical spec
/// Kind: boundary
/// Not a type: The ErrorCode argument states the expected code once, checked by the compiler;
///   typed RuleSelection chooses the shared validation path. Actual timing source
///   must still reach unlinked-media checks.
/// State: [talkbank-parser-tests-config-path-check-parity-state]
/// Concurrency: [talkbank-parser-tests-config-path-check-parity-isolation]
#[test]
fn e552_media_unlinked_with_timing_fires_through_config_path() -> Result<(), TestError> {
    assert_fixture_code_fires_through_config_path(
        ErrorCode::MediaUnlinkedWithTiming,
        "rules/E552/bullet-on-main-tier.cha",
    )
}

/// Guards: config path retains E752 from its canonical spec
/// Kind: boundary
/// Not a type: The ErrorCode argument states the expected code once, checked by the compiler;
///   typed RuleSelection chooses the shared validation path. Actual timing
///   without a media declaration must still be judged.
/// State: [talkbank-parser-tests-config-path-check-parity-state]
/// Concurrency: [talkbank-parser-tests-config-path-check-parity-isolation]
#[test]
fn e752_timing_without_media_fires_through_config_path() -> Result<(), TestError> {
    assert_fixture_code_fires_through_config_path(
        ErrorCode::TimingWithoutMedia,
        "rules/E752/bullet-without-media.cha",
    )
}

/// Guards: config path retains E755 from its canonical spec
/// Kind: boundary
/// Not a type: The ErrorCode argument states the expected code once, checked by the compiler;
///   typed RuleSelection chooses the shared validation path. Actual scoped
///   language source must still reach declaration membership policy.
/// State: [talkbank-parser-tests-config-path-check-parity-state]
/// Concurrency: [talkbank-parser-tests-config-path-check-parity-isolation]
#[test]
fn e755_undeclared_utterance_language_fires_through_config_path() -> Result<(), TestError> {
    assert_fixture_code_fires_through_config_path(
        ErrorCode::UndeclaredUtteranceLanguage,
        "rules/E755/undeclared-precode.cha",
    )
}

/// CHECK 122: `@ID`'s language field names a real ISO 639-3 code (`fra`,
/// French) that is simply absent from `@Languages` (which declares only
/// `eng`). A REAL (registry-valid) code is deliberately used so this fires
/// ONLY `check_cross_header_consistency`'s membership check, not the
/// unrelated ISO-registry-lookup E519 call site in
/// `model/header/codes/language.rs` (which fires on codes that are not
/// valid ISO 639-3 at all, e.g. `spec/rules/E519/unknown-code-in-languages.cha`).
/// Guards: real ISO language absent from Languages produces E519
/// Kind: boundary
/// Not a type: The ErrorCode argument states the expected code once, checked by the compiler;
///   typed RuleSelection chooses the shared validation path. Individually valid
///   header values can disagree across their declarations.
/// State: [talkbank-parser-tests-config-path-check-parity-state]
/// Concurrency: [talkbank-parser-tests-config-path-check-parity-isolation]
#[test]
fn cross_header_id_language_not_in_languages_fires_through_config_path() -> Result<(), TestError> {
    let content = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\tfra|corpus|CHI|||||Target_Child|||
*CHI:\tbonjour .
@End
";
    let codes = codes_through_config_path(
        content,
        TranscriptName::Named(FileStem::from_stem("cross_header_language").expect("a stem")),
    )?;
    assert!(
        codes.iter().any(|c| c == "E519"),
        "expected E519 (CHECK 122, @ID language not in @Languages) through \
         validate_with_config, got {codes:?}"
    );
    Ok(())
}

/// CHECK 142: `@ID`'s role field (`Mother`) disagrees with the role
/// `@Participants` declared for the same speaker code (`Target_Child`).
/// Both role values are individually valid `ParticipantRole` variants (the
/// committed `E532_Invalid_participant_role.cha` fixture exercises the OTHER
/// E532 call site, an actually-invalid role string), so this fixture
/// isolates the cross-header mismatch specifically.
/// Guards: individually valid ID and participant roles disagree as E532
/// Kind: boundary
/// Not a type: The ErrorCode argument states the expected code once, checked by the compiler;
///   typed RuleSelection chooses the shared validation path. Cross-header
///   relationship policy remains after each field is admitted.
/// State: [talkbank-parser-tests-config-path-check-parity-state]
/// Concurrency: [talkbank-parser-tests-config-path-check-parity-isolation]
#[test]
fn cross_header_id_role_disagrees_with_participants_fires_through_config_path()
-> Result<(), TestError> {
    let content = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, MOT Mother
@ID:\teng|corpus|CHI|||||Mother|||
@ID:\teng|corpus|MOT|||||Mother|||
*CHI:\thello .
*MOT:\thi .
@End
";
    let codes = codes_through_config_path(
        content,
        TranscriptName::Named(FileStem::from_stem("cross_header_role").expect("a stem")),
    )?;
    assert!(
        codes.iter().any(|c| c == "E532"),
        "expected E532 (CHECK 142, @ID role disagrees with @Participants) through \
         validate_with_config, got {codes:?}"
    );
    Ok(())
}
