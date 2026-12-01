//! Candidate catalogs rendered through admitted edit-site capabilities.

use super::PrefixCompletionSite;
use tower_lsp::lsp_types::*;

pub(super) const ANNOTATIONS: &[(&str, &str)] = &[
    ("[//]", "Retracing/correction with different words"),
    ("[/]", "Partial repetition"),
    ("[///]", "Multiple retracing/false starts"),
    ("[: replacement]", "Replacement, actual intended word"),
    ("[=! text]", "Paralinguistic, action/sound description"),
    ("[= text]", "Explanation, clarification of context"),
    ("[*]", "Error marker, marks preceding word as error"),
    ("[+ gram]", "Postcode, grammatical utterance"),
    ("[+ bch]", "Postcodes, backchannel"),
    ("[+ trn]", "Postcode, translation utterance"),
    ("[?]", "Best guess, uncertain transcription"),
    ("[>]", "Overlap follows, speaker is overlapped"),
    ("[<]", "Overlap precedes, speaker overlaps"),
    ("[% comment]", "Comment on preceding word or scope"),
    ("[!]", "Stressing, emphasis"),
    ("[!!]", "Contrastive stressing, strong emphasis"),
];

/// Complete an unfinished annotation prefix inside a native main-tier context.
pub(super) fn complete_bracket_annotation(range: Range) -> Vec<CompletionItem> {
    ANNOTATIONS
        .iter()
        .map(|(code, desc)| CompletionItem {
            label: code.to_string(),
            kind: Some(CompletionItemKind::SNIPPET),
            detail: Some(desc.to_string()),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                range,
                new_text: code.to_string(),
            })),
            ..Default::default()
        })
        .collect()
}

/// Complete dependent tier types after `%`
pub(super) fn complete_tier_type(site: PrefixCompletionSite<'_>) -> Vec<CompletionItem> {
    // Common tier types with descriptions
    let tier_types = [
        ("mor", "Morphological analysis"),
        ("gra", "Grammatical relations"),
        ("pho", "Phonological transcription"),
        ("mod", "Model phonology"),
        ("sin", "Gesture/sign annotations"),
        ("act", "Action coding"),
        ("cod", "General coding"),
        ("com", "Comments"),
        ("exp", "Explanations"),
        ("add", "Additional information"),
        ("sit", "Situational information"),
        ("spa", "Spatial information"),
        ("int", "Intonation"),
        ("gpx", "Gestural transcription"),
    ];

    tier_types
        .into_iter()
        .filter_map(|(name, desc)| {
            Some(CompletionItem {
                label: name.to_string(),
                kind: Some(CompletionItemKind::KEYWORD),
                detail: Some(desc.to_string()),
                text_edit: Some(site.edit(&format!("%{name}"), &format!("%{name}:\t"))?),
                ..Default::default()
            })
        })
        .collect()
}

/// Suggest model-serialized tags for an already recognized postcode extent.
pub(super) fn complete_postcode(range: Range) -> Vec<CompletionItem> {
    // Suggestions, not a closed vocabulary or automatic analysis policy.
    let postcodes = [
        ("bch", "Backchannel"),
        ("exc", "Exclude utterance from analysis"),
        ("gram", "Grammatical utterance"),
        ("trn", "Translation utterance"),
    ];

    postcodes
        .into_iter()
        .map(|(code, desc)| {
            // A completion item is synthesized text, not a source position.
            let postcode =
                talkbank_model::model::Postcode::new(talkbank_model::Location::Unlocated, code)
                    .to_string();
            CompletionItem {
                label: postcode.clone(),
                kind: Some(CompletionItemKind::VALUE),
                detail: Some(desc.to_string()),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range,
                    new_text: postcode,
                })),
                ..Default::default()
            }
        })
        .collect()
}
