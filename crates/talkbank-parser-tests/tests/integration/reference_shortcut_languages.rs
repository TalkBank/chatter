//! Authored word and span shortcuts use the alternate of their own utterance.

use serde::Deserialize;
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{LanguageMetadata, LanguageSource};

pub(super) fn check(models: [&ValidChatFile; 3], json: &str) {
    let wire: serde_json::Value = serde_json::from_str(json).expect("exported model");
    let streamed: Vec<_> = wire["lines"]
        .as_array()
        .expect("document lines")
        .iter()
        .filter_map(|line| line.get("language_analysis"))
        .map(|analysis| LanguageMetadata::deserialize(analysis).expect("exported language rows"))
        .collect();
    let [english, spanish] = streamed.as_slice() else {
        panic!("expected two authored utterances");
    };
    check_assignments(english, "eng", "spa", 2, 3, LanguageSource::Default);
    check_assignments(spanish, "spa", "eng", 1, 2, LanguageSource::TierScoped);

    for model in models {
        let resolved = model.analyze_languages();
        assert!(
            resolved
                .utterances()
                .map(|language| language.metadata())
                .eq(&streamed),
            "streaming JSON and retained analysis agree for every turn"
        );
    }
}

fn check_assignments(
    metadata: &LanguageMetadata,
    baseline: &str,
    alternate: &str,
    initial_words: usize,
    scoped_words: usize,
    inherited: LanguageSource,
) {
    assert_eq!(
        metadata.tier_language.as_ref().map(|code| code.as_str()),
        Some(baseline)
    );
    let expected = std::iter::repeat_n((baseline, &inherited), initial_words)
        .chain(std::iter::repeat_n(
            (alternate, &LanguageSource::SpanShortcut),
            scoped_words,
        ))
        .chain([
            (baseline, &inherited),
            (alternate, &LanguageSource::WordShortcut),
        ]);
    assert!(
        metadata
            .word_languages
            .iter()
            .map(|word| {
                let [code] = word.languages.languages() else {
                    panic!("authored shortcut must resolve to one language");
                };
                (code.as_str(), &word.source)
            })
            .eq(expected),
        "unexpected assignments {metadata:?}"
    );
}
