//! Every blocking cache operation must work from inside a Tokio runtime.
//!
//! `ConfinedRuntime` owns the internal executor without lending it out. These
//! adapter contracts exercise its interaction with a real ambient Tokio runtime
//! and SQLite. The file-backed contract also covers pool destruction there.

#[path = "integration/shim.rs"]
mod shim;

use talkbank_cache::CachePool;

/// A cache rooted somewhere disposable, never the developer's real one.
fn scratch_cache() -> Result<(CachePool, tempfile::TempDir), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir().map_err(|error| format!("owned cache directory: {error:?}"))?;
    let cache = CachePool::with_directory(
        dir.path().to_owned(),
        talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ),
    )
    .map_err(|error| format!("open cache: {error:?}"))?;
    Ok((cache, dir))
}

/// Drive `operation` the way Tauri drives a command, and report a panic as one.
///
/// `catch_unwind` rather than letting it propagate, so a failure names the
/// operation that nested a runtime instead of just aborting the test binary.
///
/// `AssertUnwindSafe` because `CachePool` holds a `SqlitePool` and is therefore
/// not `UnwindSafe`. The assertion is honest here: the only panic this is meant
/// to catch is "cannot start a runtime from within a runtime", which happens
/// before any cache state is touched, and the test fails immediately on
/// catching one rather than continuing to use the cache.
fn inside_a_runtime(
    label: &str,
    operation: impl FnOnce() -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // ONE worker. `Runtime::new()` is the multi-thread default, which is a
    // worker per core (28 on the machine this was written on) spun up and torn
    // down for a single `block_on`. Eight calls in this file made that 224
    // thread spawns for work that never needs more than one.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .map_err(|error| format!("outer runtime: {error:?}"))?;
    let outcome = runtime
        .block_on(async { std::panic::catch_unwind(std::panic::AssertUnwindSafe(operation)) });
    match outcome {
        // The operation ran to completion; its own failure is the test's.
        Ok(result) => result.map_err(|error| format!("`{label}` failed: {error}").into()),
        Err(panic) => {
            // Report the ORIGINAL message. An earlier version of this helper
            // substituted its own explanation, which would have asserted a cause it
            // had not read: any panic at all would have been reported as a nested
            // runtime.
            let cause = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "<non-string panic payload>".to_owned());
            Err(format!(
                "`{label}` PANICKED when called from inside a Tokio runtime, which is \
             the desktop app's calling context. Original panic: {cause}"
            )
            .into())
        }
    }
}

// Test concurrency talkbank-cache-blocking-api-inside-runtime-isolation: no fixed temporary names
// or process-global configuration are used. Maintenance operations share one ambient runtime
// sequentially; each test owns its independent SQLite root.

// Test state talkbank-cache-blocking-api-inside-runtime-state: each contract owns a one-worker
// ambient Tokio runtime and real cache runtime/pool. File-backed controls own unique TempDir
// roots; only the verdict control writes a source file and observes it once.

/// The read and write path used during a run.
///
/// Surviving category: behaviour a signature cannot describe. Nothing in
/// `fn set_validation(&self, ...)` says which thread may call it.
/// Guards: A real cache verdict can be written and read while Tokio is entered.
/// Kind: contract
/// Not a type: `ConfinedRuntime` keeps executor ownership behind its blocking bridge. The fixture
///   owns its disposable cache root and a captured source identity; a pure decision double cannot
///   observe actual Tokio ambient-context nesting or pool destruction. The actual SQLite operations
///   must return Valid for one captured file identity without an ambient-runtime panic.
/// State: [talkbank-cache-blocking-api-inside-runtime-state]
/// Concurrency: [talkbank-cache-blocking-api-inside-runtime-isolation]
#[test]
fn verdict_reads_and_writes_work_from_inside_a_runtime() -> Result<(), Box<dyn std::error::Error>> {
    let (cache, dir) = scratch_cache()?;
    let probe = dir.path().join("probe.cha");
    std::fs::write(&probe, "@UTF8\n@Begin\n@End\n")
        .map_err(|error| format!("write probe: {error:?}"))?;

    let snapshot = shim::FileSnapshot::read(&probe)?;
    inside_a_runtime("set_validation / get_validation", || {
        snapshot
            .set_validation(
                &cache,
                talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
                talkbank_cache::CacheOutcome::Valid,
            )
            .map_err(|error| format!("set_validation inside a runtime: {error:?}"))?;
        assert_eq!(
            snapshot.get_validation(
                &cache,
                talkbank_model::validation::AlignmentValidation::IncludeTierAlignment
            )?,
            Some(talkbank_cache::CacheOutcome::Valid),
            "a verdict written from inside a runtime must read back"
        );
        Ok(())
    })?;
    Ok(())
}

/// The maintenance surface behind `chatter cache clear` and the desktop menu.
///
/// Surviving category: behaviour a signature cannot describe, as above. Kept as
/// one test over a list rather than five near-identical ones, so adding an
/// operation to the cache means adding a line here rather than copying a block.
/// Guards: Every maintenance adapter completes while the caller drives Tokio.
/// Kind: contract
/// Not a type: `ConfinedRuntime` keeps executor ownership behind its blocking bridge. The fixture
///   owns its disposable cache root and a captured source identity; a pure decision double cannot
///   observe actual Tokio ambient-context nesting or pool destruction. Stats scoped clear path
///   clear purge and full clear must all complete through the real confined executor during one
///   entered runtime.
/// State: [talkbank-cache-blocking-api-inside-runtime-state]
/// Concurrency: [talkbank-cache-blocking-api-inside-runtime-isolation]
#[test]
fn every_maintenance_operation_works_from_inside_a_runtime()
-> Result<(), Box<dyn std::error::Error>> {
    let (cache, dir) = scratch_cache()?;

    inside_a_runtime("maintenance", || {
        cache
            .stats()
            .map_err(|error| format!("stats inside a runtime: {error:?}"))?;
        cache
            .clear(&talkbank_cache::CacheScope::Under(
                shim::cached(&dir.path().join("absent"))?.into(),
            ))
            .map_err(|error| format!("clear prefix inside a runtime: {error:?}"))?;
        cache
            .clear_paths(&[shim::cached(&dir.path().join("absent.cha"))?])
            .map_err(|error| format!("clear paths inside a runtime: {error:?}"))?;
        cache
            .purge_nonexistent()
            .map_err(|error| format!("purge inside a runtime: {error:?}"))?;
        cache
            .clear(&talkbank_cache::CacheScope::All)
            .map_err(|error| format!("clear all inside a runtime: {error:?}"))?;
        Ok(())
    })?;
    Ok(())
}

/// An in-memory cache must open AND drop from inside a runtime.
///
/// This is the test that found the second half of the bug. `Drop for Runtime`
/// blocks and blocking is illegal in an async context, so before
/// `ConfinedRuntime` moved runtime ownership to its own thread, this panicked
/// with "Cannot drop a runtime in a context where blocking is not allowed".
///
/// Surviving category: behaviour a signature cannot describe. Nothing in
/// `fn in_memory() -> Result<Self, CacheError>` says which contexts may drop
/// the value it returns.
/// Guards: An in-memory pool can be created and destroyed while Tokio is entered.
/// Kind: contract
/// Not a type: `ConfinedRuntime` keeps executor ownership behind its blocking bridge. The fixture
///   owns its disposable cache root and a captured source identity; a pure decision double cannot
///   observe actual Tokio ambient-context nesting or pool destruction. The actual sqlx pool and
///   confined runtime destructor must complete within the ambient executor context.
/// State: [talkbank-cache-blocking-api-inside-runtime-state]
/// Concurrency: [talkbank-cache-blocking-api-inside-runtime-isolation]
#[test]
fn an_in_memory_cache_opens_and_drops_inside_a_runtime() -> Result<(), Box<dyn std::error::Error>> {
    inside_a_runtime("in_memory + drop", || {
        let cache = CachePool::in_memory(talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ))
        .map_err(|error| format!("in_memory inside a runtime: {error:?}"))?;
        drop(cache);
        Ok(())
    })?;
    Ok(())
}

/// The same for a file-backed cache, which is what both apps actually use.
///
/// Kept separate from the in-memory case rather than merged: they are different
/// constructors building different pools, and the first version of this file
/// covered only one of them, which is the mistake the whole file is about.
///
/// Surviving category: behaviour a signature cannot describe.
/// Guards: A persistent pool can be created and destroyed while Tokio is entered.
/// Kind: contract
/// Not a type: `ConfinedRuntime` keeps executor ownership behind its blocking bridge. The fixture
///   owns its disposable cache root and a captured source identity; a pure decision double cannot
///   observe actual Tokio ambient-context nesting or pool destruction. The actual SQLite open
///   migration and confined-runtime destruction must complete within the ambient executor context.
/// State: [talkbank-cache-blocking-api-inside-runtime-state]
/// Concurrency: [talkbank-cache-blocking-api-inside-runtime-isolation]
#[test]
fn a_file_backed_cache_opens_and_drops_inside_a_runtime() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempfile::tempdir().map_err(|error| format!("owned cache directory: {error:?}"))?;
    inside_a_runtime("with_directory + drop", || {
        let cache = CachePool::with_directory(
            dir.path().to_owned(),
            talkbank_cache::CacheIdentity::new(
                talkbank_cache::RulesVersion::current(),
                talkbank_model::ParserKind::TreeSitter,
            ),
        )
        .map_err(|error| format!("open inside a runtime: {error:?}"))?;
        drop(cache);
        Ok(())
    })?;
    Ok(())
}
