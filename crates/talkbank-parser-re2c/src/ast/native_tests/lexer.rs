//! Native AST of main tiers whose lexing once dropped words.

/// Main-tier admission preserves each word around the filler.
/// The lexer produces 7 Word tokens, but the chumsky parser was producing only 1.
/// Guards: Main-tier admission preserves all seven original words around a filler.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The complete parsed source sequence is
///   compared to seven independent original spellings.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn parse_main_tier_filler_utterance() {
    let input = "*INV:\tokay , so , &-um how is your talking .\n";
    let mt = super::ast_main_tier(input).expect("main-tier admission");
    let words = mt
        .tier_body
        .contents
        .iter()
        .filter_map(|item| {
            let crate::ast::ContentItem::Word(word) = item else {
                return None;
            };
            Some(word.raw_text())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        words,
        ["okay", "so", "&-um", "how", "is", "your", "talking"]
    );
}

/// File-level admission with a bullet preserves the complete filler utterance.
/// Guards: file dispatch retains filler words beside a media bullet.
/// Kind: transcript
/// Not a type: admitted ranges cannot establish the grammar choice that formerly dropped content around fillers and media bullets.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn parse_file_filler_with_bullet() {
    let input = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tINV Investigator\n@ID:\teng|corpus|INV|||||Investigator|||\n*INV:\tokay , so , &-um how is your talking . \x1561209_62810\x15\n@End\n";
    let parsed = super::parse_clean(input);
    let utterance = parsed
        .lines()
        .iter()
        .find_map(|line| {
            let crate::ast::Line::Utterance(utterance) = line else {
                return None;
            };
            Some(utterance)
        })
        .expect("one authored utterance");
    let body = &utterance.main_tier().tier().tier_body;
    let words: Vec<_> = body
        .contents
        .iter()
        .filter_map(|item| {
            let crate::ast::ContentItem::Word(word) = item else {
                return None;
            };
            Some(word.raw_text())
        })
        .collect();
    assert_eq!(
        words,
        ["okay", "so", "&-um", "how", "is", "your", "talking"]
    );
    assert_eq!(
        body.media_bullet.as_ref().expect("authored bullet").text(),
        "\x1561209_62810\x15"
    );
}

/// Error-marker colon-space spelling survives main-tier admission.
/// Guards: A colon-space error marker does not truncate the containing main tier.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The replacement/error/retrace source must
///   cross native admission and preserve multiple content positions.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn parse_main_tier_error_marker_with_colon() {
    let input = "*INV:\tthat's with the attic [: accident] [* s: ur] [//] thing .\n";
    let result = super::ast_main_tier(input);
    assert!(
        result.is_some(),
        "parse_main_tier should succeed for error marker with colon, got None"
    );
    let mt = result.unwrap();
    assert!(
        mt.tier_body.contents.len() >= 4,
        "expected at least 4 content items, got {}",
        mt.tier_body.contents.len()
    );
}
