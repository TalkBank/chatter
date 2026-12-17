//! `ResponseCache`: persistence across reopen, corrupt-file refusal, and the
//! provider-level guarantee that a cache hit performs no HTTP request.
//!
//! The workspace denies `unwrap_used` / `expect_used` / `panic` here as in
//! production code, so each test returns `Result` and propagates failures.

use httpmock::{Method, MockServer};

use talkbank_llm::{CachePath, HttpJudgmentProvider, HttpProviderConfig, ResponseCache};
use talkbank_transform::speaker_id::{EndpointUrl, JudgmentProvider, ModelId};

use crate::fixture::{completion, minimal_request};

// Test concurrency talkbank-llm-cache-tests-isolation: unique roots isolate cases. The writer
// contract uses scoped threads and a sixteen-party barrier. The ownership child receives its path
// through child-only environment without parent-global mutation; the parent retains its lock until
// the child exits.

// Test state talkbank-llm-cache-tests-state: every case owns a unique TempDir and actual cache-
// file/OS-lock owner. Publication tests mutate disk paths deliberately; the cache-hit journey also
// owns an ephemeral loopback HTTP server. Only the cross-process case reexecutes the test binary.

/// A cache written by one `ResponseCache` handle is readable by a fresh
/// handle opened later against the same path: the write-through-on-put
/// contract, not an in-memory-only cache.
/// Guards: Published responses survive the destruction and reopening of their owning cache.
/// Kind: contract
/// Not a type: `ExclusiveCache` admits one OS-locked owner and `PreparedSnapshot` consumes staged
///   published states before committing memory. These tests observe the real
///   filesystem/lock effects left outside that graph; HTTP retry/decoder policies use the separate
///   finite attempt double. The real cache file must yield k1=v1 under a fresh owner after the
///   original handle drops.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn cache_roundtrips_across_reopen() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir: {error:?}"))?;
    let path = dir.path().join("llm-cache.json");
    let cache =
        ResponseCache::open(CachePath(path.clone())).map_err(|error| format!("open: {error:?}"))?;
    cache
        .put("k1", "v1".to_string())
        .map_err(|error| format!("put: {error:?}"))?;
    drop(cache);
    let reopened =
        ResponseCache::open(CachePath(path)).map_err(|error| format!("reopen: {error:?}"))?;
    assert_eq!(reopened.get("k1").as_deref(), Some("v1"));
    Ok(())
}

/// A missing cache file is an empty cache, not an error: the common case of
/// a first run with no prior cache must not require the operator to
/// pre-create anything.
/// Guards: A missing cache data file admits an initially empty response store.
/// Kind: contract
/// Not a type: `ExclusiveCache` admits one OS-locked owner and `PreparedSnapshot` consumes staged
///   published states before committing memory. These tests observe the real
///   filesystem/lock effects left outside that graph; HTTP retry/decoder policies use the separate
///   finite attempt double. The actual absent path must open and return no row for the supplied
///   missing key.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn missing_cache_file_is_an_empty_cache() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir: {error:?}"))?;
    let path = dir.path().join("does-not-exist.json");
    let cache = ResponseCache::open(CachePath(path))
        .map_err(|error| format!("open on missing file: {error:?}"))?;
    assert_eq!(cache.get("anything"), None);
    Ok(())
}

/// A cache file that exists but is not valid JSON is a hard error: silently
/// treating it as empty would re-pay every LLM call without telling the
/// operator why, and silently ignoring it would risk masking a real bug.
/// Guards: Corrupt persistent data cannot be admitted as an empty successful cache.
/// Kind: contract
/// Not a type: `ExclusiveCache` admits one OS-locked owner and `PreparedSnapshot` consumes staged
///   published states before committing memory. These tests observe the real
///   filesystem/lock effects left outside that graph; HTTP retry/decoder policies use the separate
///   finite attempt double. The literal not-json bytes must produce `CacheError` Corrupt from the
///   filesystem-backed constructor.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn corrupt_cache_file_is_a_hard_error() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir: {error:?}"))?;
    let path = dir.path().join("llm-cache.json");
    std::fs::write(&path, "not json {{{").map_err(|error| format!("write junk: {error:?}"))?;
    assert!(matches!(
        ResponseCache::open(CachePath(path)),
        Err(talkbank_llm::CacheError::Corrupt { .. })
    ));
    Ok(())
}

/// A second `judge` call for the exact same request is served from the
/// cache: the mock server sees exactly one hit even though `judge` is
/// called twice.
/// Guards: An identical cached judgment suppresses the second actual HTTP request.
/// Kind: journey
/// Not a type: `ExclusiveCache` admits one OS-locked owner and `PreparedSnapshot` consumes staged
///   published states before committing memory. These tests observe the real
///   filesystem/lock effects left outside that graph; HTTP retry/decoder policies use the separate
///   finite attempt double. Both calls must yield the supplied true merge judgment while the
///   loopback server observes exactly one request.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn second_judge_call_is_served_from_cache() -> Result<(), Box<dyn std::error::Error>> {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(Method::POST).path("/v1/chat/completions");
        then.status(200).json_body(completion("stop"));
    });
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir: {error:?}"))?;
    let cache = ResponseCache::open(CachePath(dir.path().join("c.json")))
        .map_err(|error| format!("open: {error:?}"))?;
    let config = HttpProviderConfig::new(
        EndpointUrl(format!("{}/v1", server.base_url())),
        ModelId("test-model".into()),
    );
    let provider = HttpJudgmentProvider::with_cache(config, cache);
    let req = minimal_request();
    let first = provider
        .judge(&req)
        .map_err(|error| format!("first judge: {error:?}"))?;
    let second = provider
        .judge(&req)
        .map_err(|error| format!("second judge: {error:?}"))?;
    assert!(first.merge_applicable());
    assert!(second.merge_applicable());
    mock.assert_calls(1); // the second call never reached the server
    Ok(())
}

/// A cut-off reply is refused and leaves no cache entry, and one that an
/// earlier version stored is asked for again instead of being served.
/// Guards: A reply without a judgment is neither stored nor served. One used to be stored and
///   then answer every later run.
/// Kind: journey
/// Not a type: `JudgedReply` is the only value the provider stores, but the cache file is bytes
///   that another version or program may have written.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn a_reply_without_a_judgment_is_neither_stored_nor_served()
-> Result<(), Box<dyn std::error::Error>> {
    let server = MockServer::start();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("c.json");
    let open_provider = || -> Result<_, talkbank_llm::CacheError> {
        Ok(HttpJudgmentProvider::with_cache(
            HttpProviderConfig::new(
                EndpointUrl(format!("{}/v1", server.base_url())),
                ModelId("test-model".into()),
            ),
            ResponseCache::open(CachePath(path.clone()))?,
        ))
    };
    let request = minimal_request();

    let mut cut_off = server.mock(|when, then| {
        when.method(Method::POST).path("/v1/chat/completions");
        then.status(200).json_body(completion("length"));
    });
    assert!(open_provider()?.judge(&request).is_err());
    assert!(!path.exists(), "a refused reply must not be stored");
    cut_off.delete();

    let finished = server.mock(|when, then| {
        when.method(Method::POST).path("/v1/chat/completions");
        then.status(200).json_body(completion("stop"));
    });
    open_provider()?.judge(&request)?;
    let stored = std::fs::read_to_string(&path)?;
    let as_cut_off = stored.replace("stop", "length");
    assert_ne!(as_cut_off, stored, "the stop reason must be in the file");
    std::fs::write(&path, as_cut_off)?;
    open_provider()?.judge(&request)?;
    finished.assert_calls(2);
    assert_eq!(std::fs::read_to_string(&path)?, stored);
    Ok(())
}

/// A failed disk write must not turn a later lookup into an uncommitted hit.
/// Guards: A pre-publication write failure preserves the last committed memory/disk pair and allows
///   retry.
/// Kind: contract
/// Not a type: `ExclusiveCache` admits one OS-locked owner and `PreparedSnapshot` consumes staged
///   published states before committing memory. These tests observe the real
///   filesystem/lock effects left outside that graph; HTTP retry/decoder policies use the separate
///   finite attempt double. Replacing the destination with a real directory must refuse the write,
///   preserve old bytes and memory, then permit a successful restored-path retry and reopen.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn failed_put_preserves_memory_and_existing_disk_entries() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir: {error:?}"))?;
    let path = dir.path().join("cache.json");
    let retained = dir.path().join("retained.json");
    let cache =
        ResponseCache::open(CachePath(path.clone())).map_err(|error| format!("open: {error:?}"))?;
    cache
        .put("old", "retained response".into())
        .map_err(|error| format!("initial put: {error:?}"))?;
    let before = std::fs::read(&path).map_err(|error| format!("read old cache: {error:?}"))?;
    // The JSON file is closed between puts. Move only that file, leaving the
    // open lease and staged-file directory in place on every platform. A
    // directory at the destination forces the real publication rename to fail.
    std::fs::rename(&path, &retained).map_err(|error| format!("retain old cache: {error:?}"))?;
    std::fs::create_dir(&path)
        .map_err(|error| format!("obstruct replacement destination: {error:?}"))?;

    assert!(cache.put("new", "uncommitted response".into()).is_err());
    assert_eq!(
        cache.get("new"),
        None,
        "failed writes cannot publish memory hits"
    );
    assert_eq!(cache.get("old").as_deref(), Some("retained response"));
    assert_eq!(std::fs::read(&retained)?, before);
    assert!(path.is_dir(), "publication must preserve the obstruction");
    std::fs::remove_dir(&path).map_err(|error| format!("remove obstruction: {error:?}"))?;
    std::fs::rename(&retained, &path)
        .map_err(|error| format!("restore retained cache: {error:?}"))?;
    cache
        .put("new", "committed response".into())
        .map_err(|error| format!("retry: {error:?}"))?;
    drop(cache);
    let reopened =
        ResponseCache::open(CachePath(path)).map_err(|error| format!("reopen: {error:?}"))?;
    assert_eq!(reopened.get("old").as_deref(), Some("retained response"));
    assert_eq!(reopened.get("new").as_deref(), Some("committed response"));
    Ok(())
}

/// A second handle must not load a stale snapshot and later overwrite the owner.
/// Guards: Exclusive cache ownership applies across handles and independent processes.
/// Kind: contract
/// Not a type: `ExclusiveCache` admits one OS-locked owner and `PreparedSnapshot` consumes staged
///   published states before committing memory. These tests observe the real
///   filesystem/lock effects left outside that graph; HTTP retry/decoder policies use the separate
///   finite attempt double. The actual held OS lock must reject the second local and subprocess
///   opener, then permit admission after owner destruction.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn a_second_cache_owner_is_rejected_until_the_first_drops() -> Result<(), Box<dyn std::error::Error>>
{
    const PROBE: &str = "TALKBANK_LLM_TEST_LOCK_PROBE";
    if let Some(path) = std::env::var_os(PROBE) {
        assert!(matches!(
            ResponseCache::open(CachePath(path.into())),
            Err(talkbank_llm::CacheError::InUse { .. })
        ));
        return Ok(());
    }
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir: {error:?}"))?;
    let path = dir.path().join("cache.json");
    let first = ResponseCache::open(CachePath(path.clone()))
        .map_err(|error| format!("first owner: {error:?}"))?;
    assert!(ResponseCache::open(CachePath(path.clone())).is_err());
    let status = std::process::Command::new(
        std::env::current_exe().map_err(|error| format!("test executable: {error:?}"))?,
    )
    .args([
        "--exact",
        "cache_tests::a_second_cache_owner_is_rejected_until_the_first_drops",
    ])
    .env(PROBE, &path)
    .status()
    .map_err(|error| format!("run independent opener: {error:?}"))?;
    assert!(status.success(), "another process must be rejected too");
    drop(first);
    assert!(ResponseCache::open(CachePath(path)).is_ok());
    Ok(())
}

/// Concurrent puts must retain every completed update on disk, in key order.
/// Guards: Concurrent publication cannot discard another writer's committed entry.
/// Kind: contract
/// Not a type: `ExclusiveCache` admits one OS-locked owner and `PreparedSnapshot` consumes staged
///   published states before committing memory. These tests observe the real
///   filesystem/lock effects left outside that graph; HTTP retry/decoder policies use the separate
///   finite attempt double. Sixteen actual synchronized writers must produce the exact serialized
///   key/value map and retain every entry after reopen.
/// State: [talkbank-llm-cache-tests-state]
/// Concurrency: [talkbank-llm-cache-tests-isolation]
#[test]
fn simultaneous_writers_publish_every_entry() -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::BTreeMap;
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir: {error:?}"))?;
    let path = dir.path().join("cache.json");
    let cache =
        ResponseCache::open(CachePath(path.clone())).map_err(|error| format!("open: {error:?}"))?;
    let start = std::sync::Barrier::new(16);
    std::thread::scope(|scope| -> Result<(), Box<dyn std::error::Error>> {
        let writers: Vec<_> = (0..16)
            .map(|index| {
                let cache = &cache;
                let start = &start;
                scope.spawn(move || {
                    start.wait();
                    cache
                        .put(&format!("key-{index:02}"), format!("response-{index}"))
                        .map_err(|error| format!("put {index}: {error:?}"))
                })
            })
            .collect();
        for writer in writers {
            writer.join().map_err(|_| "a writer thread panicked")??;
        }
        Ok(())
    })?;
    let expected: BTreeMap<_, _> = (0..16)
        .map(|index| (format!("key-{index:02}"), format!("response-{index}")))
        .collect();
    assert_eq!(
        std::fs::read_to_string(&path)?,
        serde_json::to_string(&expected)?
    );
    drop(cache);
    let reopened =
        ResponseCache::open(CachePath(path)).map_err(|error| format!("reopen: {error:?}"))?;
    for (key, value) in expected {
        assert_eq!(reopened.get(&key), Some(value));
    }
    Ok(())
}
