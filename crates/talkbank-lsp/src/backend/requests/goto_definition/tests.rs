//! Native relationship presentation contracts share their completed source analysis.

use super::*;
use crate::alignment::find_alignment_hover_info;
use crate::backend::features::document_highlights;
use crate::backend::utils;
use crate::test_fixtures::{QuietAnalysis, anonymous_analysis};

const PREFIX: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n";

#[derive(Clone, Copy)]
enum Tier {
    Mor,
    Pho,
    Mod,
    Sin,
    Gra(&'static str),
}

enum MainSelection {
    Lexical,
    ExcludedGroup,
}

#[derive(Clone, Copy)]
struct SourceToken {
    prefix: &'static str,
    text: &'static str,
}

impl SourceToken {
    fn word(text: &'static str) -> Self {
        Self { prefix: "", text }
    }
    fn after(prefix: &'static str, text: &'static str) -> Self {
        Self { prefix, text }
    }
    fn position(self, source: &str) -> Position {
        let selector = format!("{}{}", self.prefix, self.text);
        let start = source.find(&selector).expect("authored fixture selector") + self.prefix.len();
        let offset = start
            + self
                .text
                .chars()
                .next()
                .expect("nonempty fixture token")
                .len_utf8();
        utils::LineIndex::new(source).offset_to_position(offset)
    }
}

struct Row {
    main: SourceToken,
    target: SourceToken,
    tier: Tier,
    main_click: MainSelection,
}

impl Row {
    fn lexical(main: &'static str, target: &'static str, tier: Tier) -> Self {
        Self::selected(
            SourceToken::word(main),
            SourceToken::word(target),
            tier,
            MainSelection::Lexical,
        )
    }
    fn selected(
        main: SourceToken,
        target: SourceToken,
        tier: Tier,
        main_click: MainSelection,
    ) -> Self {
        Self {
            main,
            target,
            tier,
            main_click,
        }
    }
}

fn source_text(source: &str, range: Range) -> &str {
    &source[utils::position_to_offset(source, range.start)
        ..utils::position_to_offset(source, range.end)]
}

/// Guards: Native domain positions survive groups, pauses, correction targets and clitics across
///   hover, highlights and navigation, including exact source coordinate projection.
/// Kind: contract
/// Not a type: Canonical borrowed positions carry domain identity and membership; selected items
///   consume into located links. The compiler cannot settle which actual CHAT bytes each backend
///   selects. The authored rows must produce the listed main spelling, matching main/target
///   highlight ranges and MOR/GRA destination, including CR LF CRLF and non-ASCII sign delimiters.
/// State: One completed native source/model/CST analysis per source and line ending supplies every
///   feature assertion for that fixture. QuietAnalysis admits its actual diagnostics once.
///   URI text is an identifier and performs no filesystem access.
/// Concurrency: All immutable analyses and output buffers are local. No process network clock or
///   ambient editor session participates; session freshness retains its separate native contracts.
#[test]
fn canonical_relationships_retain_payloads_and_selected_geometry() {
    let fixtures = [
        (
            format!(
                "{PREFIX}*CHI:\t<more cookie> [= food] .\n%mor:\tqn|more n|cookie .\n%gra:\t1|2|DET 2|0|ROOT 3|2|PUNCT\n@End\n"
            ),
            vec![
                Row::lexical("more", "qn|more", Tier::Mor),
                Row::lexical("cookie", "n|cookie", Tier::Mor),
                Row::lexical("cookie", "2|0|ROOT", Tier::Gra("ROOT")),
            ],
        ),
        (
            format!(
                "{PREFIX}*CHI:\tcat (.) dog .\n%mor:\tn|cat n|dog .\n%pho:\tkæt (.) dɔɡ\n%mod:\tkæt (.) dɔɡ\n@End\n"
            ),
            vec![
                Row::lexical("dog", "n|dog", Tier::Mor),
                Row::lexical("dog", "dɔɡ", Tier::Pho),
                Row::selected(
                    SourceToken::word("dog"),
                    SourceToken::after("%mod:\tkæt (.) ", "dɔɡ"),
                    Tier::Mod,
                    MainSelection::Lexical,
                ),
            ],
        ),
        (
            format!(
                "{PREFIX}*CHI:\tit's cookies .\n%mor:\tpron|it~aux|be n|cookie .\n%gra:\t1|2|NSUBJ 2|0|ROOT 3|2|OBJ 4|2|PUNCT\n@End\n"
            ),
            vec![
                Row::lexical("it's", "pron|it~aux|be", Tier::Mor),
                Row::lexical("it's", "2|0|ROOT", Tier::Gra("NSUBJ")),
            ],
        ),
        (
            format!(
                "{PREFIX}*CHI:\tchild [: younger child] speaking .\n%mor:\tadj|young n|child part|speak .\n@End\n"
            ),
            vec![
                Row::lexical("younger", "adj|young", Tier::Mor),
                Row::selected(
                    SourceToken::after("[: younger ", "child"),
                    SourceToken::word("n|child"),
                    Tier::Mor,
                    MainSelection::Lexical,
                ),
                Row::lexical("speaking", "part|speak", Tier::Mor),
            ],
        ),
        (
            include_str!("../../../../../../corpus/reference/annotation/groups-phonological.cha")
                .to_owned(),
            vec![
                Row::selected(
                    SourceToken::word("‹A›"),
                    SourceToken::after("%pho:\t", "a"),
                    Tier::Pho,
                    MainSelection::ExcludedGroup,
                ),
                Row::selected(
                    SourceToken::after("‹A› ", "B"),
                    SourceToken::after("%pho:\ta ", "b"),
                    Tier::Pho,
                    MainSelection::Lexical,
                ),
            ],
        ),
        (
            include_str!("../../../../../../corpus/reference/annotation/groups-sign.cha")
                .to_owned(),
            vec![
                Row::selected(
                    SourceToken::word("foo"),
                    SourceToken::after("%sin:\tg:toy:dpoint ", "b"),
                    Tier::Sin,
                    MainSelection::Lexical,
                ),
                Row::selected(
                    SourceToken::word("〔bar baz〕"),
                    SourceToken::after("%sin:\tg:toy:dpoint b 〔c d〕 ", "e"),
                    Tier::Sin,
                    MainSelection::ExcludedGroup,
                ),
            ],
        ),
    ];
    let uri = Url::parse("untitled:relationships").expect("URI");
    for (source, rows) in fixtures {
        for ending in ["\n", "\r\n", "\r"] {
            let source = source.replace('\n', ending);
            let analysis = QuietAnalysis::admit(anonymous_analysis(&source))
                .unwrap_or_else(|refused| panic!("fixture findings {:?}", refused.diagnostics()));
            let syntax = analysis.syntax().expect("native syntax");
            for row in &rows {
                let target_position = row.target.position(&source);
                let target_token = row.target.text;
                let info =
                    find_alignment_hover_info(&syntax, target_position).expect("dependent hover");
                assert_eq!(
                    info.aligned_to_main.as_deref(),
                    Some(row.main.text),
                    "{} -> {}",
                    row.target.text,
                    row.main.text
                );
                if matches!(row.tier, Tier::Gra(_)) && row.main.text == "it's" {
                    let mor = info.aligned_to_mor.as_deref().expect("clitic morphology");
                    assert!(mor.contains("pron") && mor.contains("Post-clitic"), "{mor}");
                    assert!(!mor.contains("cookie"), "{mor}");
                }
                let highlights =
                    document_highlights(&syntax, target_position).expect("dependent highlights");
                let main_range = highlights
                    .iter()
                    .find(|highlight| highlight.kind == Some(DocumentHighlightKind::TEXT))
                    .expect("source highlight")
                    .range;
                let selected_source = source_text(&source, main_range);
                assert_eq!(selected_source, row.main.text, "{}", row.target.text);
                let dependent_kind = if matches!(row.tier, Tier::Gra(_)) {
                    DocumentHighlightKind::WRITE
                } else {
                    DocumentHighlightKind::READ
                };
                let dependent = highlights
                    .iter()
                    .find(|highlight| highlight.kind == Some(dependent_kind))
                    .expect("selected tier range");
                assert_eq!(source_text(&source, dependent.range), target_token);
                if matches!(row.tier, Tier::Mor | Tier::Gra(_)) {
                    let destination =
                        goto_definition(&syntax, &uri, target_position).expect("definition");
                    match destination {
                        GotoDefinitionResponse::Scalar(location) => {
                            assert_eq!(location.range, main_range)
                        }
                        other @ (GotoDefinitionResponse::Array(_)
                        | GotoDefinitionResponse::Link(_)) => {
                            panic!("unexpected destination {other:?}")
                        }
                    }
                }
                if matches!(row.main_click, MainSelection::Lexical) {
                    let main_position = row.main.position(&source);
                    let forward =
                        find_alignment_hover_info(&syntax, main_position).expect("main hover");
                    let aligned = match row.tier {
                        Tier::Mor => forward.aligned_to_mor,
                        Tier::Pho => forward.aligned_to_pho,
                        Tier::Mod => forward.aligned_to_mod,
                        Tier::Sin => forward.aligned_to_sin,
                        Tier::Gra(_) => forward.aligned_to_gra,
                    }
                    .expect("forward relationship");
                    match row.tier {
                        Tier::Pho | Tier::Mod | Tier::Sin => assert_eq!(aligned, target_token),
                        Tier::Mor => assert!(
                            aligned.contains(
                                target_token
                                    .split('|')
                                    .nth(1)
                                    .expect("MOR stem")
                                    .split('~')
                                    .next()
                                    .expect("main stem")
                            ),
                            "{aligned}"
                        ),
                        Tier::Gra(relation) => assert!(aligned.starts_with(relation), "{aligned}"),
                    }
                    let forward_highlights =
                        document_highlights(&syntax, main_position).expect("main highlights");
                    if !matches!(row.tier, Tier::Gra(_)) {
                        assert!(
                            forward_highlights
                                .iter()
                                .any(|highlight| highlight.range == dependent.range),
                            "{forward_highlights:?}"
                        );
                    }
                }
            }
        }
    }
}
