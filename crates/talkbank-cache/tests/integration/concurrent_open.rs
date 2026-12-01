//! Concurrency safety of opening a file-backed cache.
//!
//! Two openers racing a FRESH cache database both try to apply migration
//! version 1 to an empty `_sqlx_migrations`, and without serialization the
//! loser dies with `UNIQUE constraint failed: _sqlx_migrations.version`, which
//! breaks cache init. This exercises many simultaneous opens over one fresh
//! directory and requires every one to succeed. It reproduces the race against
//! the pre-fix code and guards the fix.

use std::sync::{Arc, Barrier};
use std::thread;

use talkbank_cache::CachePool;

/// Guards: All twelve simultaneous thread openers migrate and use one fresh cache
/// Kind: contract
/// Not a type: `CachePool` exposes only a completed open after directory migration locking and
///   pruning admission. The shim carries resolved probe identity and typed namespace into the real
///   cache. Constructor success alone does not certify a usable SQLite connection. Twelve actual
///   native SQLite openers released by one Barrier must each complete a real typed write/read. A
///   deterministic double cannot recreate SQLite connection and migration-lock contention.
/// State: One private temporary cache directory and a read-only probe are shared by twelve owned
///   threads. The probe bytes are fingerprint input and `CacheOutcome` is an explicit storage control
///   rather than a parser-validity claim.
/// Concurrency: An invocation-local Arc Barrier releases twelve threads against one fresh database.
///   Every handle is joined and every failure is collected. Separate tests use separate
///   directories.
#[test]
fn concurrent_opens_on_fresh_cache_dir_all_succeed() -> Result<(), Box<dyn std::error::Error>> {
    // Enough openers, released together by a barrier, to make the migration
    // race reliable.
    const OPENERS: usize = 12;
    let dir = tempfile::TempDir::new().map_err(|error| format!("temp dir: {error:?}"))?;
    let cache_dir = dir.path().join("cache");

    // The cache keys on a content fingerprint of the file, so the probe must
    // exist on disk for `set`/`get` to hash it.
    let probe = Arc::new(dir.path().join("probe.cha"));
    std::fs::write(probe.as_path(), "@UTF8\n@Begin\n@End\n")
        .map_err(|error| format!("write probe: {error:?}"))?;

    let barrier = Arc::new(Barrier::new(OPENERS));

    let handles: Vec<_> = (0..OPENERS)
        .map(|i| {
            let cache_dir = cache_dir.clone();
            let barrier = Arc::clone(&barrier);
            let probe = Arc::clone(&probe);
            thread::spawn(move || -> Result<(), String> {
                // Line every opener up so they hit migration at the same instant.
                barrier.wait();
                let cache = CachePool::with_directory(
                    cache_dir,
                    talkbank_cache::CacheIdentity::new(
                        talkbank_cache::RulesVersion::current(),
                        talkbank_model::ParserKind::TreeSitter,
                    ),
                )
                .map_err(|e| format!("open: {e}"))?;
                // Also exercise a write + read so the pool is actually usable,
                // not merely constructed.
                crate::shim::set_validation(
                    &cache,
                    probe.as_path(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                    talkbank_cache::CacheOutcome::Valid,
                )
                .map_err(|e| format!("set (opener {i}): {e}"))?;
                match crate::shim::get_validation(
                    &cache,
                    probe.as_path(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                )
                .map_err(|e| format!("get (opener {i}): {e}"))?
                {
                    Some(talkbank_cache::CacheOutcome::Valid) => Ok(()),
                    other => Err(format!("get (opener {i}) returned {other:?}")),
                }
            })
        })
        .collect();

    let mut failures = Vec::new();
    for handle in handles {
        match handle.join() {
            Ok(Ok(())) => {}
            Ok(Err(message)) => failures.push(message),
            Err(_) => failures.push("opener thread panicked".to_string()),
        }
    }

    assert!(
        failures.is_empty(),
        "concurrent opens on a fresh cache dir must all succeed, but {} failed: {:#?}",
        failures.len(),
        failures
    );
    Ok(())
}
