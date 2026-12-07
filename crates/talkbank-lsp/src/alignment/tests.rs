//! Regression tests for alignment hover resolution across tier combinations.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::find_alignment_hover_info;
use crate::test_fixtures::{AlignmentReference, anonymous_analysis, quiet_analysis};
use tower_lsp::lsp_types::Position;

/// Guards: Native Phon companion hover follows actual word coordinates and independently bound
///   source tiers across continuations, pauses and genuine refused/source-unavailable inputs.
/// Kind: contract
/// Not a type: SelectedCompanion binds the native cursor to an actual model word before consuming
///   source lookup. Real CHAT bytes still determine token geometry and the model's binding outcome.
///   Dutch second-word controls and pause rows must retain exact model/actual labels under LF CRLF
///   and CR, including continuation indentation and Unicode segment spellings.
/// State: Each source/layout/line-ending variant owns one native analysis reused by all its
///   queries and one associated line index. QuietAnalysis admits clean controls; rejected controls retain their actual findings.
///   No mutable model copy or raw model/tree/text tuple constructs an editor selection.
/// Concurrency: Immutable source analyses and response buffers are local. The actual parser is
///   required for geometry; no filesystem network process or clock participates.
#[test]
fn native_phon_companions_retain_source_geometry_and_binding_outcomes() {
    use crate::alignment::AlignmentHoverInfo;
    use crate::backend::diagnostics::SyntaxAnalysis;
    use crate::backend::utils::LineIndex;

    struct NativeQueries<'syntax, 'source> {
        syntax: &'syntax SyntaxAnalysis<'source>,
        lines: LineIndex<'syntax>,
    }
    impl<'syntax, 'source> NativeQueries<'syntax, 'source> {
        fn new(syntax: &'syntax SyntaxAnalysis<'source>) -> Self {
            Self {
                syntax,
                lines: syntax.line_index(),
            }
        }
        fn hover(&self, token: &str) -> AlignmentHoverInfo {
            let offset = self.syntax.source().find(token).expect("fixture token");
            let position = self.lines.offset_to_position(offset);
            find_alignment_hover_info(self.syntax, position).expect("native companion hover")
        }
    }
    let reference = include_str!("../../../../corpus/reference/tiers/phon-syllabification.cha");
    let pauses = include_str!("../../../../spec/rules/E740/pause-on-both-tiers-control.cha");
    let timed = include_str!("../../../../spec/rules/E740/large-timed-pause-control.cha");
    for (source, expected) in [
        (
            reference,
            vec![
                ("ˈj:Oa:N", Some("ˈja"), None),
                ("ˈj:Oɛ:N", None, Some("ˈjɛ")),
                ("j↔j,a↔ɛ", Some("ˈja"), Some("ˈjɛ")),
            ],
        ),
        (
            pauses,
            vec![
                ("k↔k", Some("kæt"), Some("kæt")),
                ("(.)↔(.)", Some("(.)"), Some("(.)")),
                ("d↔d", Some("dɔg"), Some("dɔg")),
            ],
        ),
        (
            timed,
            vec![
                (
                    "(4294967296.5)↔(4294967296.5)",
                    Some("(4294967296.5)"),
                    Some("(4294967296.5)"),
                ),
                ("k↔k,æ↔æ,t↔t", Some("kæt"), Some("kæt")),
                ("d↔d,ɔ↔ɔ,g↔g", Some("dɔg"), Some("dɔg")),
            ],
        ),
    ] {
        let continued = source
            .replace(" ˈj:Oa:N", " \n\t  ˈj:Oa:N")
            .replace(" ˈj:Oɛ:N", " \n\t  ˈj:Oɛ:N")
            .replace(" j↔j", " \n\t  j↔j")
            .replace(" (.)↔(.)", " \n\t  (.)↔(.)")
            .replace(" d↔d", " \n\t  d↔d");
        for layout in [source, continued.as_str()] {
            for ending in ["\n", "\r\n", "\r"] {
                let source = layout.replace('\n', ending);
                let analysis = quiet_analysis(&source).expect("quiet fixture");
                let syntax = analysis.syntax().expect("native syntax");
                let queries = NativeQueries::new(&syntax);
                for (token, model, actual) in &expected {
                    let info = queries.hover(token);
                    assert_eq!(info.aligned_to_mod.as_deref(), *model, "{token}");
                    assert_eq!(info.aligned_to_pho.as_deref(), *actual, "{token}");
                    if *token == "j↔j,a↔ɛ" {
                        assert_eq!(
                            info.details,
                            vec![
                                ("Segment".into(), "j↔j".into()),
                                ("Segment".into(), "a↔ɛ".into())
                            ]
                        );
                    }
                }
            }
        }
    }
    for (source, token, code, actual) in [
        (
            include_str!("../../../../spec/rules/E736/unknown-code.cha"),
            "k:Oæ:Nt:Z",
            "E736",
            Some("kæt"),
        ),
        (
            include_str!("../../../../spec/rules/E735/unit-with-no-phone.cha"),
            ":Oæ:Nt:C",
            "E735",
            None,
        ),
    ] {
        for ending in ["\n", "\r\n", "\r"] {
            let source = source.replace('\n', ending);
            let analysis = anonymous_analysis(&source);
            assert!(
                analysis
                    .diagnostics()
                    .iter()
                    .any(|finding| finding.protocol().code
                        == Some(tower_lsp::lsp_types::NumberOrString::String(code.into())))
            );
            let syntax = analysis.syntax().expect("native rejected-source syntax");
            let queries = NativeQueries::new(&syntax);
            let info = queries.hover(token);
            assert_eq!(info.element_content, token);
            assert_eq!(info.aligned_to_mod, None);
            assert_eq!(info.aligned_to_pho.as_deref(), actual);
        }
    }
    let missing_model = reference
        .lines()
        .filter(|line| !line.starts_with("%mod:"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    for ending in ["\n", "\r\n", "\r"] {
        let source = missing_model.replace('\n', ending);
        let analysis = anonymous_analysis(&source);
        let syntax = analysis.syntax().expect("native source-unavailable syntax");
        let queries = NativeQueries::new(&syntax);
        for token in ["ˈj:Oa:N", "j↔j,a↔ɛ"] {
            let info = queries.hover(token);
            assert_eq!(info.aligned_to_mod, None);
            assert_eq!(info.aligned_to_pho, None);
        }
        assert_eq!(
            queries.hover("ˈj:Oɛ:N").aligned_to_pho.as_deref(),
            Some("ˈjɛ")
        );
    }
}

/// Guards: Free-text comments and main-tier pauses do not acquire lexical cross-tier hover.
/// Kind: boundary
/// Not a type: Native cursors retain their producing source and CST. Actual comment and pause
///   spellings still select distinct syntax which must withhold lexical relationship output.
/// State: Canonical multi-tier and German pause references share completed quiet analyses.
///   Positions derive from each retained producer's own source and prepared line index.
/// Concurrency: OnceLock admits each immutable native reference once. Requests own their outputs.
#[test]
fn native_nonlexical_positions_withhold_alignment_hover() {
    for (reference, token, word) in [
        (AlignmentReference::Comments, "excited", "Mommy"),
        (AlignmentReference::Pauses, "(.)", "was"),
    ] {
        let analysis = reference.analysis();
        let syntax = analysis.syntax().expect("native syntax");
        let utterance = syntax.file().utterances().next().expect("native utterance");
        let main_span = utterance.main.location.span().expect("native main extent");
        let main_source = &syntax.source()[main_span.to_range()];
        let lexical_offset =
            main_span.start() + main_source.find(word).expect("positive lexical control");
        let lexical = find_alignment_hover_info(
            &syntax,
            syntax.line_index().offset_to_position(lexical_offset),
        )
        .expect("the same source supports lexical alignment");
        assert!(lexical.aligned_to_mor.is_some(), "{word}");
        let offset = syntax.source().find(token).expect("canonical token");
        let position = syntax.line_index().offset_to_position(offset);
        assert!(
            find_alignment_hover_info(&syntax, position).is_none(),
            "{token}"
        );
    }
}

/// Guards: Main and MOR hover after a clitic retain the later word's actual GRA relation.
/// Kind: contract
/// Not a type: Native source ownership and domain links carry actual membership. The parsed
///   cookie after a clitic must display ROOT, and the same source with GRA lines removed must
///   retain local hover with explicit absent GRA information.
/// State: Shared clitic admission supplies the reference. Its separately authored GRA-absent
///   source owns an independent quiet analysis. Every cursor uses its producing syntax owner.
/// Concurrency: OnceLock shares the immutable clitic reference. Edited-source admission and output buffers are local.
#[test]
fn main_and_mor_hover_after_clitics_use_chunk_alignment() -> Result<(), String> {
    let analysis = AlignmentReference::Clitics.analysis();
    let source = analysis.source();
    let syntax = analysis.syntax().ok_or("native syntax")?;
    let local_source = source
        .lines()
        .filter(|line| !line.starts_with("%gra:"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let local_analysis = quiet_analysis(&local_source)?;
    let local_syntax = local_analysis.syntax().ok_or("native syntax")?;
    for (prefix, token) in [
        ("*CHI:\tit's", "cookie"),
        ("%mor:\tpron|it~", "noun|cookie"),
    ] {
        let (line, text) = source
            .lines()
            .enumerate()
            .find(|(_, text)| text.starts_with(prefix))
            .ok_or("fixture tier")?;
        let offset = text.find(token).ok_or("fixture token")?;
        let position = Position::new(
            line as u32,
            text[..offset].encode_utf16().count() as u32 + 1,
        );
        let info = find_alignment_hover_info(&syntax, position).ok_or("hover")?;
        assert_eq!(
            info.aligned_to_gra.as_deref(),
            Some("ROOT → ROOT (root of sentence)")
        );
        let local =
            find_alignment_hover_info(&local_syntax, position).ok_or("local hover without GRA")?;
        assert!(local.aligned_to_gra.is_none());
    }
    Ok(())
}

/// Guards: GRA hover names the paired source, keeps authored head references, and retains local text for an extra row.
/// Kind: contract
/// Not a type: The native pairing binds rows to actual chunks, but the authored clitic and
///   out-of-order inputs decide their displayed lemmas. Hover also has to write the unresolved
///   head and unpaired relation as numeric references, with no invented main-tier link.
/// State: Each committed CHAT example supplies one native syntax and alignment analysis.
/// Concurrency: The analysis and displayed hover details are local to the query.
#[test]
fn grammar_hover_uses_computed_sources_and_authored_heads() {
    struct HoverCase {
        relation: &'static str,
        word: &'static str,
        head: &'static str,
        dependents: Option<&'static str>,
        main: Option<&'static str>,
    }

    for (source, cases) in [
        (
            include_str!("../../../../corpus/reference/tiers/gra-clitic-heads.cha"),
            &[
                HoverCase {
                    relation: "2|0|ROOT",
                    word: "will",
                    head: "ROOT",
                    dependents: Some("she (NSUBJ), sing (XCOMP), word 4 (PUNCT)"),
                    main: Some("she'll"),
                },
                HoverCase {
                    relation: "2|3|AUX",
                    word: "have",
                    head: "be",
                    dependents: None,
                    main: Some("we've"),
                },
            ][..],
        ),
        (
            include_str!("../../../../spec/rules/E721/indices-out-of-order.cha"),
            &[HoverCase {
                relation: "3|0|ROOT",
                word: "want",
                head: "ROOT",
                dependents: None,
                main: Some("want"),
            }][..],
        ),
        (
            include_str!("../../../../spec/rules/E713/head-index-past-end.cha"),
            &[HoverCase {
                relation: "3|9|PUNCT",
                word: "word 3",
                head: "word 9",
                dependents: None,
                main: None,
            }][..],
        ),
        (
            include_str!("../../../../spec/rules/E720/clitic-relation-extra.cha"),
            &[HoverCase {
                relation: "5|8|DEP",
                word: "word 5",
                head: "word 8",
                dependents: None,
                main: None,
            }][..],
        ),
    ] {
        let analysis = anonymous_analysis(source);
        let syntax = analysis.syntax().expect("native syntax");
        let lines = syntax.line_index();
        for case in cases {
            let offset = source.find(case.relation).expect("authored relation");
            let info = find_alignment_hover_info(&syntax, lines.offset_to_position(offset))
                .expect("GRA hover");
            let detail = |label| {
                info.details
                    .iter()
                    .find(|(key, _)| key == label)
                    .map(|(_, value)| value.as_str())
            };
            assert_eq!(info.element_content, case.relation);
            assert_eq!(detail("Word"), Some(case.word), "{}", case.relation);
            assert_eq!(detail("Head"), Some(case.head), "{}", case.relation);
            assert_eq!(detail("Dependents"), case.dependents, "{}", case.relation);
            assert_eq!(
                info.aligned_to_main.as_deref(),
                case.main,
                "{}",
                case.relation
            );
        }
    }
}
