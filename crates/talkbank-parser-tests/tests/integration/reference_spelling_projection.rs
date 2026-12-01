//! Source, cleaned ownership, and imported spelling for one authored witness.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::alignment::helpers::{TierDomain, TierWord};
use talkbank_model::model::{UtteranceContent, Word};
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{ChatCleanedText, ChatRawText};

pub(super) fn check(
    source: &str,
    tree: &ValidChatFile,
    native: &ValidChatFile,
    restored: &ValidChatFile,
) {
    const LONG: &str = "antidisestablishmentarianism";
    let spellings = [(LONG, LONG), ("caf(é)@c", "café"), ("xxx", "xxx")];
    for parsed in [tree, native] {
        for (word, (raw, cleaned)) in words(parsed).into_iter().zip(spellings) {
            let span = word.location.span().expect("source word coordinates");
            assert_eq!(source.get(span.start()..span.end()), Some(raw));
            assert_eq!(ChatRawText::from_word_raw(word).as_str(), raw);
            let source_view = ChatCleanedText::from_word(word);
            let selected = TierWord::admit(word, TierDomain::Pho).expect("selected spelling");
            let owned = ChatCleanedText::from(selected);
            assert_eq!(owned.as_str(), cleaned);
            assert_eq!(source_view, owned);
            if raw == LONG {
                assert!(std::ptr::eq(owned.as_str(), word.cleaned_text()));
                assert!(std::ptr::eq(source_view.as_str(), word.cleaned_text()));
            }
            let expected = serde_json::to_string(cleaned).expect("authored string JSON");
            let wire = serde_json::to_string(&owned).expect("projected lexical string JSON");
            assert_eq!(wire, expected);
            assert_eq!(
                serde_json::from_str::<ChatCleanedText>(&wire).expect("import lexical string"),
                owned,
            );
        }
    }

    for (word, (raw, cleaned)) in words(restored).into_iter().zip(spellings) {
        assert!(word.location.span().is_none());
        assert_eq!(word.raw_text(), raw);
        assert_eq!(word.cleaned_text(), cleaned);
    }

    let [_, marked, _] = words(tree);
    let mut expected = serde_json::to_value(marked).expect("marked word JSON");
    expected["word_id"] = serde_json::json!("fixture-word");
    let identified = marked.clone().with_word_id("fixture-word");
    let wire = serde_json::to_value(identified).expect("identified word JSON");
    assert_eq!(wire, expected);
    let imported: Word = serde_json::from_value(wire).expect("import identified word");
    assert_eq!(imported.word_id.as_deref(), Some("fixture-word"));
    assert_eq!(imported.raw_text(), "caf(é)@c");
}

fn words(file: &ValidChatFile) -> [&Word; 3] {
    let utterance = file
        .document()
        .utterances()
        .next()
        .expect("authored utterance");
    let [
        UtteranceContent::Word(long),
        UtteranceContent::Word(marked),
        UtteranceContent::Word(marker),
    ] = &utterance.main.content.content[..]
    else {
        panic!("expected three authored words");
    };
    [long, marked, marker]
}
