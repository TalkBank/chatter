//! Isolated native API boundaries, measured independently of whole-file recovery.
//! The paired carriers derive from authored error specs. No document scaffolding
//! is injected into a fragment and no unrelated fault supplies its rejection.

use super::model::{
    BackendReport, CaseReport, Detection, ExampleOrdinal, ParsingFindings, SpecLabel,
    ValidationFindings,
};
use crate::fixture_utils::LineEnding;
use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};

#[derive(Clone, Copy, Debug)]
enum Route {
    File,
    Header,
    Main,
    Utterance,
    Word,
    MorTier,
    MorWord,
    GraTier,
    GraRelation,
    PhoTier,
    PhoWord,
    Sin,
    Com,
    Act,
    Wor,
    Dependent,
}

fn parse(
    parser: &impl ChatParser,
    route: Route,
    input: &str,
    offset: usize,
    sink: &ErrorCollector,
) -> bool {
    match route {
        Route::File => matches!(
            parser.parse_chat_file(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Header => matches!(
            parser.parse_header(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Main => matches!(
            parser.parse_main_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Utterance => matches!(
            parser.parse_utterance(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Word => matches!(
            parser.parse_word(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::MorTier => matches!(
            parser.parse_mor_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::MorWord => matches!(
            parser.parse_mor_word(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::GraTier => matches!(
            parser.parse_gra_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::GraRelation => matches!(
            parser.parse_gra_relation(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::PhoTier => matches!(
            parser.parse_pho_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::PhoWord => matches!(
            parser.parse_pho_word(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Sin => matches!(
            parser.parse_sin_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Com => matches!(
            parser.parse_com_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Act => matches!(
            parser.parse_act_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Wor => matches!(
            parser.parse_wor_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
        Route::Dependent => matches!(
            parser.parse_dependent_tier(input, offset, sink),
            ParseOutcome::Parsed(_)
        ),
    }
}

/// Guards: File, tier and relation APIs detect a missing MOR terminator separator, a
///   dangling GRA separator, and a continuation before the first GRA relation. GRA still
///   admits a continuation between relations and a line ending after a standalone relation.
/// Kind: contract
/// Not a type: Native combinators admit separators in their owning syntactic position. Actual
///   transport bytes must select those positions and yield input-error findings at the caller
///   boundary when an isolated edit breaks the grammar.
/// State: Compiled reference bytes and owned single-edit mutations. Both native parsers and
///   diagnostic collectors run in memory.
/// Concurrency: Parsers, derived input and findings belong to this invocation.
#[test]
fn morphosyntax_separators_preserve_file_and_fragment_detection() -> Result<(), String> {
    let reference = include_str!("../../../../../corpus/reference/tiers/mor-gra.cha");
    let (mor_line, mor) = tier_body(reference, "%mor:\t")?;
    let (gra_line, gra) = tier_body(reference, "%gra:\t")?;
    let stem = mor
        .strip_suffix(" .")
        .ok_or("expected a spaced MOR terminator")?;
    let glued_mor = format!("{stem}.");
    let trailing_gra = format!("{gra} ");
    let (first_relation, remaining_relations) = gra
        .split_once(' ')
        .ok_or("expected at least two reference GRA relations")?;
    let continued_gra = format!("{first_relation}\n\t{remaining_relations}");
    let leading_continuation_gra = format!("\n\t{gra}");
    let leading_continuation_relation = format!("\n\t{first_relation}");
    let ended_relation = format!(" {first_relation}\n");
    let bad_mor_file = reference.replacen(mor_line, &format!("%mor:\t{glued_mor}\n"), 1);
    let bad_gra_file = reference.replacen(gra_line, &format!("%gra:\t{trailing_gra}\n"), 1);
    let continued_gra_file = reference.replacen(gra_line, &format!("%gra:\t{continued_gra}\n"), 1);
    let leading_continuation_file =
        reference.replacen(gra_line, &format!("%gra:\t{leading_continuation_gra}\n"), 1);
    let tree = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let controls = [
        (Route::File, reference),
        (Route::MorTier, mor),
        (Route::GraTier, gra),
        (Route::File, &continued_gra_file),
        (Route::GraTier, &continued_gra),
        (Route::GraRelation, &ended_relation),
    ];
    let faults = [
        (Route::File, bad_mor_file.as_str()),
        (Route::File, bad_gra_file.as_str()),
        (Route::MorTier, glued_mor.as_str()),
        (Route::GraTier, trailing_gra.as_str()),
        (Route::File, &leading_continuation_file),
        (Route::GraTier, &leading_continuation_gra),
        (Route::GraRelation, &leading_continuation_relation),
    ];
    let mut failures = Vec::new();
    for ending in LineEnding::ALL {
        for offset in [0, "préface\n".len()] {
            for (route, control) in controls {
                let input = ending.apply(control);
                let tree_sink = ErrorCollector::new();
                let re2c_sink = ErrorCollector::new();
                let tree_ok = parse(&tree, route, &input, offset, &tree_sink);
                let re2c_ok = parse(&re2c, route, &input, offset, &re2c_sink);
                if !tree_ok || !re2c_ok || !tree_sink.is_empty() || !re2c_sink.is_empty() {
                    failures.push(format!("{route:?} {ending:?} @{offset}: control rejected"));
                }
            }
            for (index, (route, fault)) in faults.iter().enumerate() {
                let input = ending.apply(fault);
                let tree_sink = ErrorCollector::new();
                let re2c_sink = ErrorCollector::new();
                parse(&tree, *route, &input, offset, &tree_sink);
                parse(&re2c, *route, &input, offset, &re2c_sink);
                let case = CaseReport {
                    label: SpecLabel::new(
                        "mor-gra separators",
                        ExampleOrdinal::from_zero_based(index),
                    ),
                    tree_sitter: observe(tree_sink),
                    re2c: observe(re2c_sink),
                };
                if !matches!(case.detection(), Detection::BothRejected) {
                    failures.push(format!("{route:?} {ending:?} @{offset}: {}", case.detail()));
                }
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

fn tier_body<'a>(source: &'a str, prefix: &str) -> Result<(&'a str, &'a str), String> {
    source
        .split_inclusive('\n')
        .find_map(|line| {
            line.strip_prefix(prefix)
                .and_then(|body| body.strip_suffix('\n'))
                .map(|body| (line, body))
        })
        .ok_or_else(|| format!("reference is missing {prefix:?}"))
}

fn observe(sink: ErrorCollector) -> BackendReport {
    BackendReport::new(
        ParsingFindings::from_sink(sink),
        ValidationFindings::from_sink(ErrorCollector::new()),
    )
}

/// Each mutation has an independently admitted, error-free control. This deck
/// measures parsing only, not contextual validation or all supported APIs.
/// Guards: Each one-edit fault at a supported fragment boundary draws an error from both
///   parsers while its clean control stays clean, including the required whitespace after a
///   participant, @Languages or @Media comma, a linker and a language precode, between %wor
///   items, %pho groups and %sin groups, and before a postcode that follows a terminator; and
///   no tab inside an @Options list. Padding (inside a group or bracket, before a comma) is
///   extra whitespace and legal (ruling of 2026-11-18), witnessed by the reference corpus.
/// Kind: contract
/// Not a type: Route closes the API choice and `CaseReport` keeps each parser's findings apart;
///   whether a parser's grammar actually refuses particular edited bytes at a caller offset is
///   behavior observable only by parsing them.
/// State: Literal control and fault strings parsed by two in-memory native parsers into their
///   own collectors; nothing on disk is touched.
/// Concurrency: Each parser, input and collector is local to this invocation.
#[test]
fn isolated_faults_require_errors_at_supported_fragment_boundaries() -> Result<(), String> {
    let ts = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    // Controls shared by several faults below.
    const WOR_CONTROL: &str = "hello \u{15}100_300\u{15} world \u{15}300_600\u{15} .";
    const MEDIA_CONTROL: &str = "@Media:\tsample, audio, unlinked\n";
    const PHO_CONTROL: &str = "‹a b› c ‹d e› f";
    const SIN_CONTROL: &str = "g:toy:dpoint b 〔c d〕 e";
    let pairs = [
        (
            Route::Header,
            "E316",
            "@Languages:\teng, spa\n",
            "@Languages:\teng,, spa\n",
        ),
        (
            Route::Header,
            "W109_recovery",
            "@Media:\tSchlüssel, audio, unlinked\n",
            "@Media:\tSchlüssel,, audio, unlinked\n",
        ),
        (Route::Header, "E530", "@G:\tscene\n", "@G:\t\n"),
        (
            Route::Main,
            "E207",
            "*CHI:\thello &-uh world .\n",
            "*CHI:\thello & world .\n",
        ),
        (
            Route::Main,
            "E375",
            "*CHI:\they [/] hey .\n",
            "*CHI:\they[/] hey .\n",
        ),
        (
            Route::Main,
            "E375",
            "*CHI:\tdog [/] (.) dog .\n",
            "*CHI:\tdog (.) [/] dog .\n",
        ),
        (
            Route::Utterance,
            "E207",
            "*CHI:\thello &-uh world .\n",
            "*CHI:\thello & world .\n",
        ),
        (Route::Word, "E202_missing_form_type", "hello@f", "hello@"),
        (Route::Word, "E203", "word@z:grm", "word@z"),
        (Route::Word, "E203", "hello@f", "hello@f@s:eng"),
        (Route::Word, "E207", "&-uh", "&"),
        (Route::MorTier, "E305_mor_terminator", "n|dog .", "n|dog"),
        (Route::MorWord, "E702_empty_pos", "n|dog", "|dog"),
        (
            Route::GraTier,
            "E316_dependent_composition",
            "1|0|ROOT",
            "1|0|ROOT \u{15}",
        ),
        (Route::GraRelation, "E709", "1|0|ROOT", "1|0|ROOT 2|1|OBJ"),
        (Route::PhoTier, "E316", "kːæt", "k:æt"),
        (Route::PhoWord, "E316", "kːæt", "k:æt"),
        (
            Route::Sin,
            "E316_dependent_composition",
            "g:point",
            "g:point \u{15}",
        ),
        (
            Route::Com,
            "E316_inline_picture",
            "picture \u{15}%pic:\"image.jpg\"\u{15}",
            "picture \u{15}%pic:\"\"\u{15}",
        ),
        (
            Route::Act,
            "E330_dependent_composition",
            "timing \u{15}1_2\u{15}",
            "timing \u{15}",
        ),
        (
            Route::Act,
            "E360",
            "timing \u{15}0_1\u{15}",
            "timing \u{15}18446744073709551616_1\u{15}",
        ),
        (
            Route::Com,
            "E360",
            "timing \u{15}0_1\u{15}",
            "timing \u{15}0_18446744073709551616\u{15}",
        ),
        (Route::Wor, "E207", "hello &-uh .", "hello & ."),
        (
            Route::Dependent,
            "E330_dependent_composition",
            "%com:\thello\n",
            "%com:\thello \u{15}\n",
        ),
        // Required whitespace, found by the 2026-11-17 one-edit sweep of the
        // reference corpus: re2c accepted each glued form silently.
        (
            Route::Header,
            "CHECK_092_participants_comma",
            "@Participants:\tCHI Child, MOT Mother\n",
            "@Participants:\tCHI Child,MOT Mother\n",
        ),
        (
            Route::Header,
            "CHECK_132_options_tab",
            "@Options:\tCA\n",
            "@Options:\t\tCA\n",
        ),
        (
            Route::Main,
            "E766_linker_separator",
            "*CHI:\t+\" please give me .\n",
            "*CHI:\t+\"please give me .\n",
        ),
        (
            Route::Main,
            "E316_precode_separator",
            "*CHI:\t[- zho] bamboo .\n",
            "*CHI:\t[- zho]bamboo .\n",
        ),
        (
            Route::Main,
            "CHECK_161_postcode_separator",
            "*CHI:\thello . [+ bch]\n",
            "*CHI:\thello .[+ bch]\n",
        ),
        (
            Route::Header,
            "stricter_media_comma_space",
            MEDIA_CONTROL,
            "@Media:\tsample,audio, unlinked\n",
        ),
        (
            Route::Header,
            "E316_languages_comma_space",
            "@Languages:\teng, spa\n",
            "@Languages:\teng,spa\n",
        ),
        (
            Route::Wor,
            "stricter_wor_word_bullet",
            WOR_CONTROL,
            "hello\u{15}100_300\u{15} world \u{15}300_600\u{15} .",
        ),
        (
            Route::Wor,
            "E316_wor_bullet_word",
            WOR_CONTROL,
            "hello \u{15}100_300\u{15}world \u{15}300_600\u{15} .",
        ),
        (
            Route::PhoTier,
            "E316_pho_group_separator",
            PHO_CONTROL,
            "‹a b›c ‹d e› f",
        ),
        (
            Route::Sin,
            "E316_sin_group_separator",
            SIN_CONTROL,
            "g:toy:dpoint b〔c d〕 e",
        ),
        (
            Route::Wor,
            "E316_wor_terminator",
            WOR_CONTROL,
            "hello \u{15}100_300\u{15} world \u{15}300_600\u{15}.",
        ),
    ];
    let mut failures = Vec::new();
    let mut required = 0;
    let mut not_required = 0;
    for offset in [0, "@Comment:\tPréface café\n".len()] {
        for (index, (route, spec, control, mutation)) in pairs.iter().enumerate() {
            let ts_control = ErrorCollector::new();
            let re_control = ErrorCollector::new();
            let ts_ok = parse(&ts, *route, control, offset, &ts_control);
            let re_ok = parse(&re2c, *route, control, offset, &re_control);
            let ts_control = observe(ts_control);
            let re_control = observe(re_control);
            if !ts_ok
                || !re_ok
                || ts_control.diagnostics().next().is_some()
                || re_control.diagnostics().next().is_some()
            {
                failures.push(format!("{spec} {route:?} control at {offset}: parsed TS={ts_ok} re2c={re_ok}; TS {ts_control}; re2c {re_control}"));
            }
            let ts_sink = ErrorCollector::new();
            let re_sink = ErrorCollector::new();
            parse(&ts, *route, mutation, offset, &ts_sink);
            parse(&re2c, *route, mutation, offset, &re_sink);
            let case = CaseReport {
                label: SpecLabel::new(
                    "fragment-control-deck",
                    ExampleOrdinal::from_zero_based(index),
                ),
                tree_sitter: observe(ts_sink),
                re2c: observe(re_sink),
            };
            match case.detection() {
                Detection::BothRejected => required += 1,
                // File and fragment APIs need not emit the same diagnostics.
                Detection::BothAccepted => not_required += 1,
                Detection::Disagreement { .. } | Detection::ToolFailure { .. } => {
                    failures.push(format!("{spec} {route:?}: {} at {offset}", case.detail()));
                }
            }
            for error in case.re2c.diagnostics().filter(|error| error.is_error()) {
                let span = error.location.span().expect("located diagnostic");
                if (span.start()) < offset || (span.end()) > offset + mutation.len() {
                    failures.push(format!("{spec} {route:?}: error outside original caller bytes at {offset}: {span:?}"));
                }
            }
        }
    }
    if failures.is_empty() {
        println!(
            "ok {required} isolated fragment error detections; {not_required} without a tree-sitter parse-error obligation; {} independently admitted controls",
            pairs.len() * 2
        );
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
