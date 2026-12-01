//! Desktop requests must select the same parser identity for execution and cache.

use super::*;
use chatter_desktop_lib::events::FrontendFileStatus;
use talkbank_transform::ParserKind;

/// Guards: Switching desktop parsers preserves independent durable cache miss and hit histories
/// Kind: journey
/// Not a type: ValidationConfig derives one parser-specific cache identity and ValidationRun admits
///   the pool for that identity before streaming. The four actual Re2c/TreeSitter runs must
///   independently miss then hit the native cache map for unchanged reference bytes.
/// State: One owned temporary SQLite cache and committed reference source are needed to observe
///   actual persistence across parser selections.
/// Concurrency: The test owns its ValidationState and completes each stream before changing parser
///   configuration.
#[test]
fn parser_toggle_reuses_only_its_own_cached_verdict() {
    let cache_dir = tempfile::tempdir().unwrap();
    let state = ValidationState::new_at(cache_dir.path().to_path_buf());
    let file = workspace_root().join("corpus/reference/core/basic-conversation.cha");
    for (parser_kind, expected_hit) in [
        (ParserKind::Re2c, false),
        (ParserKind::TreeSitter, false),
        (ParserKind::Re2c, true),
        (ParserKind::TreeSitter, true),
    ] {
        let config = ValidationConfig {
            parser_kind,
            jobs: Some(std::num::NonZeroUsize::MIN),
            ..ValidationConfig::default()
        };
        let cache = state.cache_for_config(&config).expect("test cache opens");
        let (events, _cancel) =
            validate_target_streaming_with_config(file.clone(), &bound(config, cache)).unwrap();
        let statuses: Vec<_> = events
            .iter()
            .filter_map(|event| {
                let FrontendEvent::FileComplete { status, .. } = event else {
                    return None;
                };
                Some(status)
            })
            .collect();
        assert_eq!(statuses.len(), 1);
        assert!(
            matches!(statuses[0], FrontendFileStatus::Valid { cache_hit } if cache_hit == expected_hit),
            "unexpected cache behavior for {parser_kind:?}: {:?}",
            statuses[0]
        );
    }
}
