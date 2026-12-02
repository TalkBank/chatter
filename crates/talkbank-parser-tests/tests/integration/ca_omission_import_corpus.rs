//! Spec-backed editable-model admission, not new parser-reachability claims.

use super::*;
use talkbank_model::alignment::helpers::{WordItem, WordItemMut, walk_words, walk_words_mut};
use talkbank_model::model::{
    Line, ParseHealthState, WordCategory, WordCompoundMarker, WordContent, WordContents,
    WrittenWordRefusal,
};
use talkbank_model::{ErrorCode, ErrorCollector, RuleSelection};

/// An imported draft is not proof of valid CA omission structure. Exercise
/// deletion and typed component substitution without reparsing its CHAT output.
/// Guards: An imported CA omission edited into a shape one pair of parentheses cannot write (no
///   text, a shortening, a join beside it) is refused by the word's constructor rather than
///   silently normalized, and the unedited control survives JSON and validates unchanged
/// Kind: boundary
/// Not a type: The closed Edit variant owns its actual source-derived shortening or compound
///   payload and determines the expected construction result. JSON is explicit raw draft admission.
///   Immutable seed bytes are encoded once for all five edits. Four source-derived component edits
///   must be refused with `CaOmissionNotOneSpan` where the word is built, and the preserved word
///   must round-trip through JSON into a valid model. Native parse admission cannot certify
///   deliberately edited JSON inputs; the raw JSON edge remains open to these exact structures.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn ca_omission_imports_require_checked_structure_without_silent_normalization() {
    let parser = TreeSitterParser::new().expect("parser");
    let read = |path: &str| {
        let source =
            std::fs::read_to_string(workspace_root().join(path)).expect("canonical source");
        strict_parse(parser.parse_chat_file(&source)).expect("canonical syntax")
    };
    let seed =
        read("spec/rules/E212/ca-omission-normalizes-while-a-prefixed-word-retains-spoken.cha");
    let shortening_source =
        read("spec/rules/E212/category-prefixed-standalone-shortening-in-ca-mode.cha");
    let compound_source = read("spec/rules/E232/stress-before-a-nonempty-first-compound-part.cha");
    let mut shortening = None;
    let mut compound = None;
    for file in [&shortening_source, &compound_source] {
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                if let WordItem::Word(word) = item {
                    for piece in word.content() {
                        if let WordContent::Shortening(_) = piece {
                            shortening = Some(vec![piece.clone()]);
                        } else if let WordContent::CompoundMarker(value) = piece {
                            compound = Some(*value);
                        }
                    }
                }
            });
        }
    }
    let shortening = shortening.expect("authored shortening witness");
    let compound = compound.expect("authored compound witness");

    // The variant owns the edit and its expected admission outcome; there is
    // no independent boolean that could disagree with the selected operation.
    enum Edit {
        Preserve,
        Delete,
        ShorteningOnly(Vec<WordContent>),
        AppendShortening(Vec<WordContent>),
        AppendCompound(WordCompoundMarker),
    }
    let seed_wire = serde_json::to_vec(seed.document()).expect("canonical model wire");
    for edit in [
        Edit::Preserve,
        Edit::Delete,
        Edit::ShorteningOnly(shortening.clone()),
        Edit::AppendShortening(shortening),
        Edit::AppendCompound(compound),
    ] {
        let mut draft: ChatFile = talkbank_parser_tests::test_error::json_import(
            std::str::from_utf8(&seed_wire).expect("UTF-8 JSON"),
        )
        .expect("imported draft");
        let mut witnesses = 0;
        let mut refused_edits = 0;
        for line in draft.lines_mut() {
            if let Line::Utterance(utterance) = line {
                assert!(utterance.parse_health().is_unknown());
                walk_words_mut(
                    utterance.edit_tiers().main.content.content.as_mut_slice(),
                    None,
                    &mut |item| {
                        if let WordItemMut::Word(word) = item
                            && word.category() == Some(&WordCategory::CAOmission)
                        {
                            witnesses += 1;
                            let content = match &edit {
                                Edit::Preserve => word.content().to_vec(),
                                Edit::Delete => Vec::new(),
                                Edit::ShorteningOnly(piece) => piece.clone(),
                                Edit::AppendShortening(piece) => {
                                    let mut content = word.content().to_vec();
                                    content.extend(piece.iter().cloned());
                                    content
                                }
                                Edit::AppendCompound(piece) => {
                                    let mut content = word.content().to_vec();
                                    content.push(WordContent::CompoundMarker(*piece));
                                    content
                                }
                            };
                            let content =
                                WordContents::new(content).expect("each edit keeps runs delimited");
                            match (&edit, word.clone().with_content(content)) {
                                (Edit::Preserve, Ok(edited)) => *word = edited,
                                (
                                    Edit::Delete
                                    | Edit::ShorteningOnly(_)
                                    | Edit::AppendShortening(_)
                                    | Edit::AppendCompound(_),
                                    Err(WrittenWordRefusal::CaOmissionNotOneSpan(_)),
                                ) => refused_edits += 1,
                                (_, outcome) => panic!("unexpected edit outcome: {outcome:?}"),
                            }
                        }
                    },
                );
            }
        }
        assert_eq!(witnesses, 1, "one spec-authored omission must be edited");
        // An edit that leaves no single parenthesized body (no text, a
        // shortening, a join beside it) has no CHAT that reads back as the
        // word, so the word's constructor refuses it and it never reaches
        // validation.
        match edit {
            Edit::Preserve => assert_eq!(refused_edits, 0),
            Edit::Delete
            | Edit::ShorteningOnly(_)
            | Edit::AppendShortening(_)
            | Edit::AppendCompound(_) => {
                assert_eq!(refused_edits, 1);
                continue;
            }
        }
        // Roundtrip the *edited* structure through JSON, not CHAT. Wire
        // acceptance remains draft admission and cannot restore parser proof.
        let wire = serde_json::to_string(&draft).expect("edited wire");
        let imported: ChatFile =
            talkbank_parser_tests::test_error::json_import(&wire).expect("editable model import");
        assert!(draft.semantic_eq(&imported));
        assert!(imported.utterances().all(|u| u.parse_health().is_unknown()));
        // One validation: every proof aligns, so there is no coverage to vary.
        {
            let errors = ErrorCollector::new();
            let result = imported.clone().validate_construction(
                RuleSelection::new(),
                &errors,
                TranscriptName::Anonymous,
            );
            // Only the preserved control reaches validation.
            let admitted = result.expect("legal spec control must be admitted");
            assert!(admitted.document().semantic_eq(&imported));
            assert!(
                admitted
                    .document()
                    .utterances()
                    .all(|u| u.parse_health() == ParseHealthState::Constructed)
            );
            assert!(
                !errors
                    .to_vec()
                    .iter()
                    .any(|e| e.code == ErrorCode::InvalidWordFormat)
            );
        }
    }
}
