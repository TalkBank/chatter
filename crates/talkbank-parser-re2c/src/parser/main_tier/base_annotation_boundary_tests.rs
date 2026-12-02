//! Tests of annotation boundaries and the base annotation chain.

use super::*;

/// Guards: language precode lowering preserves the lexeme extent and rejects foreign source or empty payload.
/// Kind: boundary
/// Not a type: lexed token payloads and source views enter the lower-level combinator before a located language precode exists; the empty payload is a lexed `[*]` marker's, since only the lexer constructs payloads.
/// State: [re2c-compiled-in-inputs]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn language_precode_admission_keeps_location_and_refuses_invalid_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    const REFERENCE: &str = include_str!("../../../../../corpus/reference/tiers/wor.cha");
    let start = REFERENCE
        .find("[- zho]")
        .ok_or("expected the reference to hold a [- zho] precode")?;
    let spelling = &REFERENCE[start..start + "[- zho]".len()];
    let lexed = crate::parser::LexedSource::new(spelling, crate::lexer::COND_MAIN_CONTENT)?;
    let admitted = language_precode(SourceText::new(REFERENCE))
        .parse(lexed.tokens())
        .into_result()
        .map_err(|errors| format!("expected the language precode to parse: {errors:?}"))?;
    assert_eq!(admitted.code.as_str(), "zho");
    assert_eq!(
        admitted.location.span(),
        Some(talkbank_model::Span::new(start, start + spelling.len()))
    );

    let foreign = REFERENCE.to_owned();
    assert!(
        language_precode(SourceText::new(&foreign))
            .parse(lexed.tokens())
            .into_result()
            .is_err()
    );
    // An empty code with a located lexeme: no precode rule emits one, so take
    // the empty payload of a lexed `[*]` marker.
    let empty = "[*]";
    let lexed_empty = crate::lex_line(empty, crate::lexer::COND_MAIN_CONTENT);
    let Some((Token::ErrorMarkerAnnotation(marker), _)) = lexed_empty.tokens().first() else {
        return Err(format!("expected an error marker, got {:?}", lexed_empty.tokens()).into());
    };
    assert_eq!(marker.text(), "");
    let malformed = [Token::Langcode(*marker)];
    assert!(
        language_precode(SourceText::new(empty))
            .parse(malformed.as_slice())
            .into_result()
            .is_err()
    );
    Ok(())
}

/// Guards: shortening admission requires authored content between its delimiters.
/// Kind: boundary
/// Not a type: raw rich-token body text crosses the word constructor before nonempty shortening proof exists.
/// State: [re2c-compiled-in-inputs]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn rich_word_empty_shortening_is_rejected_at_admission() {
    for (body, accepted) in [("som(e)", true), ("som()", false)] {
        let tokens = [Token::Word {
            raw_text: body,
            prefix: None,
            body,
            form_marker: None,
            lang_suffix: None,
            pos_tag: None,
        }];
        assert_eq!(
            unannotated_word(SourceText::new(body))
                .parse(tokens.as_slice())
                .into_result()
                .is_ok(),
            accepted
        );
    }
}

/// Guards: rich-word admission rejects equal text backed by a different source allocation.
/// Kind: boundary
/// Not a type: the low-level combinator receives a source view and token slice whose pointer relationship must be admitted.
/// State: [re2c-compiled-in-inputs]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn rich_word_source_admission_refuses_a_foreign_buffer() -> Result<(), Box<dyn std::error::Error>> {
    // Reuse the shortening boundary's legal spelling with real lexer tokens.
    let original = "som(e)".to_owned();
    let foreign = original.clone();
    let lexed = crate::parser::LexedSource::new(&original, crate::lexer::COND_MAIN_CONTENT)?;
    assert!(
        unannotated_word(SourceText::new(&original))
            .parse(lexed.tokens())
            .into_result()
            .is_ok()
    );
    assert!(
        unannotated_word(SourceText::new(&foreign))
            .parse(lexed.tokens())
            .into_result()
            .is_err()
    );
    Ok(())
}

/// Guards: Rich-word POS admission refuses empty whitespace numeric and non-Latin payloads.
/// Kind: boundary
/// Not a type: `BaseAnnotation` and word-POS admission expose closed admitted variants before
///   main-tier construction can consume them. Raw hand-built Word tokens deliberately exercise
///   payload values the lexer must never issue to checked consumers.
/// State: none
/// Concurrency: none
#[test]
fn malformed_rich_word_pos_payloads_are_rejected_at_admission() {
    for payload in ["", "n v", "n\tv", "n\n@End", "n$adj", "n1", "名"] {
        let tokens = [Token::Word {
            raw_text: "word",
            prefix: None,
            body: "word",
            form_marker: None,
            lang_suffix: None,
            pos_tag: Some(payload),
        }];
        assert!(
            unannotated_word(SourceText::new("word"))
                .parse(tokens.as_slice())
                .into_result()
                .is_err(),
            "accepted POS payload {payload:?}"
        );
    }
}

/// Guards: Authored scoped and retrace markers can attach to a base.
/// Kind: policy
/// Not a type: A constructed BaseAnnotation can carry a scoped or retrace
///   payload only. The lexer and annotation grammar still decide which
///   authored markers reach that projection, including the three refusals.
/// State: The real lexer and parser run on each immutable marker spelling.
/// Concurrency: Every source, token stream and parser is local to the case.
#[test]
fn base_annotations_refuse_word_replacement_and_tier_codes()
-> Result<(), Box<dyn std::error::Error>> {
    for (source, attaches) in [
        ("[: replacement]", false),
        ("[- eng]", false),
        ("[+ code]", false),
        ("[=! softly]", true),
        ("[//]", true),
    ] {
        let lexed = crate::parser::LexedSource::new(source, crate::lexer::COND_MAIN_CONTENT)?;
        let parsed = annotation(lexed.source_text())
            .parse(lexed.tokens())
            .into_result()
            .map_err(|errors| format!("expected {source} to parse as an annotation: {errors:?}"))?;
        assert_eq!(
            BaseAnnotation::admit(parsed).is_some(),
            attaches,
            "{source}"
        );
    }
    Ok(())
}
