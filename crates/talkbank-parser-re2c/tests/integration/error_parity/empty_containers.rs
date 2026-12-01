//! Empty delimiters cannot stand in for the grammar's required contents.

use talkbank_model::{ChatParser, CompletedDiagnostics, ErrorCollector, ParseOutcome};

#[derive(Clone, Copy, Debug)]
enum Api {
    File,
    Utterance,
    Main,
    Dependent,
    Pho,
    Sin,
}

#[derive(Clone, Copy, Debug)]
enum Contents {
    Authored,
    Emptied,
}

impl Contents {
    const fn requires_error(self) -> bool {
        matches!(self, Self::Emptied)
    }
}

/// Only body APIs have a standalone native tier outcome.
#[derive(Clone, Copy)]
enum BodyApi {
    Pho,
    Sin,
}

impl BodyApi {
    const fn public_api(self) -> Api {
        match self {
            Self::Pho => Api::Pho,
            Self::Sin => Api::Sin,
        }
    }

    fn check_native(self, input: &str, expected: Contents) {
        use talkbank_model::{ChatParser, NullErrorSink};
        let parser = talkbank_parser_re2c::Re2cParser;
        let location = match self {
            Self::Pho => parser
                .parse_pho_tier(input, 0, &NullErrorSink)
                .map(|tier| tier.location),
            Self::Sin => parser
                .parse_sin_tier(input, 0, &NullErrorSink)
                .map(|tier| tier.location),
        };
        match location {
            ParseOutcome::Parsed(location) => {
                assert!(
                    !expected.requires_error(),
                    "malformed group became a successful tier"
                );
                assert_eq!(
                    location.span(),
                    Some(talkbank_model::Span::new(0, input.len()))
                );
            }
            ParseOutcome::Rejected => {
                assert!(expected.requires_error(), "authored control rejected");
            }
        }
    }
}

fn observe(
    parser: &impl ChatParser,
    source: &str,
    api: Api,
    origin: usize,
) -> Result<(bool, CompletedDiagnostics), String> {
    let errors = ErrorCollector::new();
    let parsed = match api {
        Api::File => matches!(
            parser.parse_chat_file(source, origin, &errors),
            ParseOutcome::Parsed(_)
        ),
        Api::Utterance => matches!(
            parser.parse_utterance(source, origin, &errors),
            ParseOutcome::Parsed(_)
        ),
        Api::Main => matches!(
            parser.parse_main_tier(source, origin, &errors),
            ParseOutcome::Parsed(_)
        ),
        Api::Dependent => matches!(
            parser.parse_dependent_tier(source, origin, &errors),
            ParseOutcome::Parsed(_)
        ),
        Api::Pho => matches!(
            parser.parse_pho_tier(source, origin, &errors),
            ParseOutcome::Parsed(_)
        ),
        Api::Sin => matches!(
            parser.parse_sin_tier(source, origin, &errors),
            ParseOutcome::Parsed(_)
        ),
    };
    let completed =
        CompletedDiagnostics::admit(errors.into_vec()).map_err(|error| error.to_string())?;
    Ok((parsed, completed))
}

/// Guards: Empty required containers retain native grammar errors
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. Contents and `BodyApi` close the selected grammar and
///   mutation expectation. `CompletedDiagnostics` admits the full native finding batch before policy
///   uses it.  Deleting only the interior of authored regular quotation phonological and sign
///   groups must produce ordinary errors through three public APIs.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn required_container_contents_cannot_disappear_without_error() -> Result<(), String> {
    let primary = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let root = talkbank_parser_tests::repo_paths::workspace_root().join("corpus/reference");
    let mut failures = Vec::new();
    let mut observations = 0;
    for (fixture, written, emptied) in [
        ("annotation/groups-regular.cha", "<what in the world>", "<>"),
        ("content/quotation-groups-smart.cha", "“hello”", "“”"),
        ("annotation/groups-phonological.cha", "‹il y a›", "‹›"),
        ("annotation/groups-sign.cha", "〔bar baz〕", "〔〕"),
    ] {
        let control =
            std::fs::read_to_string(root.join(fixture)).map_err(|error| error.to_string())?;
        assert_eq!(
            control.matches(written).count(),
            1,
            "unique mutation target: {fixture}"
        );
        let invalid = control.replacen(written, emptied, 1);
        for (source, needle, expected) in [
            (&control, written, Contents::Authored),
            (&invalid, emptied, Contents::Emptied),
        ] {
            let main = source
                .lines()
                .find(|line| line.starts_with('*') && line.contains(needle))
                .expect("reference owns the selected main tier");
            for (api, input) in [
                (Api::File, source.as_str()),
                (Api::Utterance, main),
                (Api::Main, main),
            ] {
                for origin in [0, "Préface café\n".len()] {
                    let reports = [
                        observe(&primary, input, api, origin)?,
                        observe(&native, input, api, origin)?,
                    ];
                    observations += 1;
                    for (backend, (parsed, diagnostics)) in
                        ["primary", "native"].into_iter().zip(reports)
                    {
                        let has_error = diagnostics
                            .diagnostics()
                            .iter()
                            .any(|error| error.is_error());
                        if has_error != expected.requires_error()
                            || (!expected.requires_error() && !parsed)
                        {
                            failures.push(format!("{fixture} {api:?} origin={origin} expected={expected:?} {backend}: parsed={parsed}, {diagnostics:?}"));
                        }
                    }
                }
            }
        }
    }
    assert_eq!(observations, 48);
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// Guards: Dependent empty groups cannot silently lose required contents
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. Contents and `BodyApi` close the selected grammar and
///   mutation expectation. `CompletedDiagnostics` admits the full native finding batch before policy
///   uses it.  Authored pho mod and sin group bodies and their empty mutations exercise body
///   dependent utterance and file parsing at original and shifted origins.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn dependent_group_contents_cannot_disappear_without_error() -> Result<(), String> {
    let primary = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let root = talkbank_parser_tests::repo_paths::workspace_root().join("corpus/reference");
    let mut failures = Vec::new();
    let mut observations = 0;
    for (fixture, original_prefix, prefix, written, emptied, body_api) in [
        (
            "tiers/pho-groupings.cha",
            "%pho:",
            "%pho:",
            "‹a b›",
            "‹›",
            BodyApi::Pho,
        ),
        (
            "tiers/pho-groupings.cha",
            "%pho:",
            "%mod:",
            "‹a b›",
            "‹›",
            BodyApi::Pho,
        ),
        (
            "annotation/groups-sign.cha",
            "%sin:",
            "%sin:",
            "〔c d〕",
            "〔〕",
            BodyApi::Sin,
        ),
    ] {
        let reference =
            std::fs::read_to_string(root.join(fixture)).map_err(|error| error.to_string())?;
        assert_eq!(reference.matches(original_prefix).count(), 1);
        // %mod shares the phonology body grammar; retain the authored body while
        // also exercising its separate dependent-tier dispatch branch.
        let control = reference.replacen(original_prefix, prefix, 1);
        assert_eq!(
            control.matches(written).count(),
            1,
            "unique deletion target"
        );
        let invalid = control.replacen(written, emptied, 1);
        for (source, expected) in [
            (&control, Contents::Authored),
            (&invalid, Contents::Emptied),
        ] {
            let main = source
                .lines()
                .find(|line| line.starts_with('*'))
                .expect("reference main tier");
            let dependent = source
                .lines()
                .find(|line| line.starts_with(prefix))
                .expect("reference dependent tier");
            let (_, body) = dependent.split_once('\t').expect("authored separator");
            body_api.check_native(body, expected);
            let utterance = format!("{main}\n{dependent}\n");
            for (api, input) in [
                (Api::File, source.as_str()),
                (Api::Utterance, utterance.as_str()),
                (Api::Dependent, dependent),
                (body_api.public_api(), body),
            ] {
                for origin in [0, "Préface café\n".len()] {
                    let reports = [
                        observe(&primary, input, api, origin)?,
                        observe(&native, input, api, origin)?,
                    ];
                    observations += 1;
                    for (backend, (parsed, diagnostics)) in
                        ["primary", "native"].into_iter().zip(reports)
                    {
                        let has_error = diagnostics
                            .diagnostics()
                            .iter()
                            .any(|error| error.is_error());
                        if has_error != expected.requires_error()
                            || (!expected.requires_error() && !parsed)
                        {
                            failures.push(format!("{prefix} {api:?} origin={origin} expected={expected:?} {backend}: parsed={parsed}, {diagnostics:?}"));
                        }
                    }
                }
            }
        }
    }
    assert_eq!(observations, 48);
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
