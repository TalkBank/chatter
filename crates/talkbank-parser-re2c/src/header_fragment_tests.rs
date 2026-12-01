//! Public parser contract across independent backends and source boundaries.
#![allow(clippy::unwrap_used)]

use talkbank_model::{ChatParser, ErrorCollector};

/// Guards: Both one-header APIs refuse trailing headers speech and unsupported source.
/// Kind: contract
/// Not a type: Fragment admission carries a checked source range and headers use closed shared
///   model variants. Complete consumption and native byte interpretation remain observed at the
///   public parser edge. Four exact two-line strings exercise complete consumption at origin 200.
/// State: none
/// Concurrency: none
#[test]
fn header_fragment_requires_the_complete_input() {
    fn rejected(parser: &impl ChatParser, input: &str) {
        let errors = ErrorCollector::new();
        assert!(
            parser.parse_header(input, 200, &errors).is_rejected(),
            "{} accepted only part of {input:?}",
            parser.parser_name()
        );
        assert!(!errors.is_empty());
    }
    let canonical = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = crate::Re2cParser::new();
    for input in [
        "@Languages:\teng\n@Comment:\tsecond header",
        "@Comment:\tfirst header\n@Date:\t01-JAN-2020",
        "@Comment:\tfirst header\n*CHI:\thello .",
        "@Comment:\tfirst header\nunsupported source line",
    ] {
        rejected(&canonical, input);
        rejected(&re2c, input);
    }
}

/// Guards: Both header APIs accept supported newline and folded comment source.
/// Kind: contract
/// Not a type: Fragment admission carries a checked source range and headers use closed shared
///   model variants. Complete consumption and native byte interpretation remain observed at the
///   public parser edge. LF CRLF accented content and a tabbed continuation exercise transport
///   bytes through real parsers.
/// State: none
/// Concurrency: none
#[test]
fn header_fragment_preserves_folding_and_line_endings() {
    fn accepted(parser: &impl ChatParser, input: &str) {
        let errors = ErrorCollector::new();
        assert!(
            parser.parse_header(input, 200, &errors).is_parsed(),
            "{input:?}"
        );
        assert!(
            errors.is_empty(),
            "{}: {:?}",
            parser.parser_name(),
            errors.into_vec()
        );
    }
    let canonical = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = crate::Re2cParser::new();
    for input in [
        "@Languages:\teng\n",
        "@Comment:\tcafé\r\n",
        "@Comment:\tfirst line\n\tcontinued content",
    ] {
        accepted(&canonical, input);
        accepted(&re2c, input);
    }
}

/// Guards: Header refusal reports document coordinates with fragment-relative context.
/// Kind: contract
/// Not a type: Fragment admission carries a checked source range and headers use closed shared
///   model variants. Complete consumption and native byte interpretation remain observed at the
///   public parser edge. The two-header café source at origins zero and 200 must preserve exact
///   diagnostic geometry.
/// State: none
/// Concurrency: none
#[test]
fn header_fragment_diagnostic_keeps_source_and_document_coordinates()
-> Result<(), Box<dyn std::error::Error>> {
    use talkbank_model::{ErrorCode, Span};
    fn check(parser: &impl ChatParser) -> Result<(), Box<dyn std::error::Error>> {
        let input = "@Languages:\teng\n@Comment:\tcafé";
        for offset in [0, 200] {
            let errors = ErrorCollector::new();
            assert!(parser.parse_header(input, offset, &errors).is_rejected());
            let errors = errors.into_vec();
            let error = errors
                .iter()
                .find(|error| error.code == ErrorCode::TierValidationError)
                .unwrap();
            assert_eq!(
                error
                    .location
                    .span()
                    .ok_or("expected a located diagnostic")?,
                Span::new(offset, offset + input.len())
            );
            let context = error.context.as_ref().unwrap();
            assert_eq!(context.source_text, input);
            assert_eq!(context.span, Span::new(0, input.len()));
        }
        Ok(())
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap())?;
    check(&crate::Re2cParser::new())?;
    Ok(())
}

/// Guards: Media file and fragment parsing preserve shared semantics and trim comma padding.
/// Kind: contract
/// Not a type: Fragment admission carries a checked source range and headers use closed shared
///   model variants. Complete consumption and native byte interpretation remain observed at the
///   public parser edge. Five compiled media specimens across three transports exercise actual
///   header extraction, normalization (the padded comma written clean) and JSON.
/// State: none
/// Concurrency: none
#[test]
fn media_shared_construction_preserves_fields_and_trims_comma_padding() {
    use talkbank_model::{
        SemanticEq,
        model::{Header, WriteChat},
    };
    let parser = crate::Re2cParser::new();
    for fixture in [
        include_str!("../../../corpus/reference/core/headers-media.cha"),
        include_str!("../../../corpus/reference/core/headers-media-notrans.cha"),
        include_str!("../../../corpus/reference/core/headers-media-url.cha"),
        include_str!("../../../corpus/reference/core/headers-media-http-url.cha"),
        include_str!("../../../corpus/reference/headers/media-comma-padding.cha"),
    ] {
        let authored = fixture
            .lines()
            .find(|line| line.starts_with("@Media:"))
            .unwrap();
        let normalized = authored.replace(" ,", ",");
        for newline in ["\n", "\r\n", "\r"] {
            let source = fixture.replace('\n', newline);
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(&source, 200, &errors)
                .into_option()
                .unwrap();
            let whole = file
                .headers()
                .find(|header| matches!(header, Header::Media(_)))
                .unwrap();
            let fragment = parser
                .parse_header(&format!("{authored}{newline}"), 200, &errors)
                .into_option()
                .unwrap();
            assert!(errors.is_empty(), "{:?}", errors.to_vec());
            assert!(whole.semantic_eq(&fragment));
            assert_eq!(fragment.to_chat_string(), normalized);
            let decoded: Header =
                serde_json::from_str(&serde_json::to_string(&fragment).unwrap()).unwrap();
            assert!(decoded.semantic_eq(&fragment));
        }
    }
}
