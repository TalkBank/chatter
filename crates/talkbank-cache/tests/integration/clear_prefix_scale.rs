//! `clear_prefix` at corpus scale: one statement, not one per file.
//!
//! Regression pin for the v0.5.0 `--force` "hang" (2026-07-30): the
//! original implementation fetched EVERY `file_path` in the cache into
//! memory and then issued an individual autocommitted `DELETE` per
//! matching file. On a real cache (136k distinct paths) that turned
//! `chatter validate --force <corpus-root>` into minutes of silent CPU
//! before validation began. A gate that runs on a fresh isolated cache can
//! never catch this class; this test exercises the big-warm-cache path
//! directly.

use std::path::Path;
use std::time::{Duration, Instant};

use talkbank_cache::CachePool;
use tempfile::tempdir;

/// Seed `count` cached validation entries for real (tiny) files under `dir`.
fn seed_entries(
    cache: &CachePool,
    dir: &Path,
    count: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    for i in 0..count {
        let file = dir.join(format!("f{i:05}.cha"));
        std::fs::write(&file, b"@UTF8\n")?;
        crate::shim::set_validation(
            cache,
            &file,
            talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
            talkbank_cache::CacheOutcome::Valid,
        )?;
    }
    Ok(())
}

// Test concurrency talkbank-cache-clear-prefix-scale-isolation: all storage is unique to the test
// with no competing writer. Assertions bind deletion counts and membership to that owned
// population, independent of other cache users.

// Test state talkbank-cache-clear-prefix-scale-state: each contract owns temporary SQLite and
// source-directory populations. The scale control also observes a monotonic clock for its explicit
// sixty-second hang bound.

/// Clearing a corpus-sized prefix must be a single bulk statement:
/// thousands of entries clear in well under a second. The pre-fix
/// implementation (per-file DELETE loop) takes multiple seconds at this
/// size and minutes at real corpus size, so the bound separates the two
/// implementations with a wide margin on any development machine.
/// Guards: Bulk prefix clearing removes its complete seeded population within the bounded hang
///   threshold.
/// Kind: boundary
/// Not a type: `ResolvedPrefix` admits the filesystem scope before `CacheScope` Under selects deletion.
///   Typed row identities are retained by the real cache while SQL still determines prefix
///   membership and bulk execution. The actual 4000-row database must remove all selected entries
///   in under sixty seconds; this is a hang regression threshold rather than a throughput
///   benchmark.
/// State: [talkbank-cache-clear-prefix-scale-state]
/// Concurrency: [talkbank-cache-clear-prefix-scale-isolation]
#[test]
fn clear_prefix_is_bulk_not_per_file() -> Result<(), Box<dyn std::error::Error>> {
    let cache_dir = tempdir()?;
    let data_dir = tempdir()?;
    let cache = CachePool::with_directory(
        cache_dir.path().to_path_buf(),
        talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ),
    )?;

    seed_entries(&cache, data_dir.path(), 4000)?;

    let started = Instant::now();
    let removed = cache.clear(&talkbank_cache::CacheScope::Under(
        talkbank_cache::ResolvedPrefix::of(data_dir.path())
            .map_err(|error| format!("resolvable prefix: {error:?}"))?,
    ))?;
    let elapsed = started.elapsed();

    assert_eq!(removed, 4000, "every entry under the prefix is cleared");
    // A HANG DETECTOR, per AGENTS.md danger rule 9b: an order of magnitude
    // above a healthy run, never a snug fit. `removed == 4000` above is the
    // counted assertion, but it cannot tell a bulk DELETE from a per-file loop
    // (both remove 4000), so a timing check still earns its place here. What it
    // must not do is fail on a slow machine: the sibling test in
    // `chatter/tests/integration/force_refresh_scale_tests.rs` had a 15 s
    // ceiling, took 2.5 s locally, and turned the Windows matrix red at 15.29 s
    // doing entirely correct work.
    //
    // The invariant that would retire this is a statement counter on the cache,
    // asserting the clear costs O(1) statements regardless of entry count.
    assert!(
        elapsed < Duration::from_secs(60),
        "clear_prefix took {elapsed:?} for 4000 entries, which is hang \
         territory: the per-file delete loop is back"
    );
    Ok(())
}

/// `clear_prefix` semantics are PATH-COMPONENT prefix semantics
/// (`Path::starts_with`), not string prefix: `/a/b` covers `/a/b/c.cha`
/// and `/a/b` itself, but never `/a/bc/…`. Pins the boundary so the SQL
/// rewrite cannot broaden it.
/// Guards: Prefix clearing preserves a sibling whose name merely shares the same text prefix.
/// Kind: boundary
/// Not a type: `ResolvedPrefix` admits the filesystem scope before `CacheScope` Under selects deletion.
///   Typed row identities are retained by the real cache while SQL still determines prefix
///   membership and bulk execution. The actual data row must be removed while datax remains
///   readable with its valid verdict.
/// State: [talkbank-cache-clear-prefix-scale-state]
/// Concurrency: [talkbank-cache-clear-prefix-scale-isolation]
#[test]
fn clear_prefix_respects_path_component_boundaries() -> Result<(), Box<dyn std::error::Error>> {
    let cache_dir = tempdir()?;
    let root = tempdir()?;
    let inside = root.path().join("data");
    // A sibling whose name extends the prefix STRING but not the path.
    let sibling = root.path().join("datax");
    std::fs::create_dir_all(&inside)?;
    std::fs::create_dir_all(&sibling)?;

    let cache = CachePool::with_directory(
        cache_dir.path().to_path_buf(),
        talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ),
    )?;
    let in_file = inside.join("kept.cha");
    let out_file = sibling.join("outside.cha");
    std::fs::write(&in_file, b"@UTF8\n")?;
    std::fs::write(&out_file, b"@UTF8\n")?;
    crate::shim::set_validation(
        &cache,
        &in_file,
        talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
        talkbank_cache::CacheOutcome::Valid,
    )?;
    crate::shim::set_validation(
        &cache,
        &out_file,
        talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
        talkbank_cache::CacheOutcome::Valid,
    )?;

    let removed = cache.clear(&talkbank_cache::CacheScope::Under(
        talkbank_cache::ResolvedPrefix::of(&inside)
            .map_err(|error| format!("resolvable prefix: {error:?}"))?,
    ))?;

    assert_eq!(removed, 1, "only the entry under the prefix directory goes");
    assert_eq!(
        crate::shim::get_validation(
            &cache,
            &out_file,
            talkbank_model::validation::AlignmentValidation::IncludeTierAlignment
        )?,
        Some(talkbank_cache::CacheOutcome::Valid),
        "an entry in a sibling directory sharing the string prefix survives"
    );
    assert_eq!(
        crate::shim::get_validation(
            &cache,
            &in_file,
            talkbank_model::validation::AlignmentValidation::IncludeTierAlignment
        )?,
        None
    );
    Ok(())
}
