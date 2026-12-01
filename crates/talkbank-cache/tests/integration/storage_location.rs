//! Statistics must describe the storage opened by this handle.

use talkbank_cache::{
    CacheError, CacheIdentity, CacheOnDisk, CachePool, DatabaseFile, InspectionCache, ParserKind,
    ReadOnlyCache, RulesVersion, StorageStats,
};

/// What an inspection of `dir` found, expected to be a current cache.
fn current(dir: &std::path::Path) -> Result<InspectionCache, Box<dyn std::error::Error>> {
    Ok(match CacheOnDisk::inspect_directory(dir.to_path_buf())? {
        CacheOnDisk::Current(cache) => cache,
        CacheOnDisk::Absent(_) => return Err(format!("no database in {}", dir.display()).into()),
        CacheOnDisk::OlderSchema(_) => {
            return Err(format!("an older schema in {}", dir.display()).into());
        }
    })
}

// Test concurrency talkbank-cache-storage-location-isolation: unique roots isolate ledger mutation
// removal and reopening. Runtime/pool handles are closed before final filesystem observations
// without global cache changes.

// Test state talkbank-cache-storage-location-state: each adapter contract owns temporary
// directories and actual SQLite files/pools where needed. Inspection and explicit initialization
// are observed as separate effects; in-memory statistics use a real isolated pool.

/// A directory cache reports the directory it opened and its database file,
/// which opening created, through the validation, inspection and
/// maintenance handles.
/// Guards: Validation inspection and maintenance statistics retain the actual opened database
///   location.
/// Kind: boundary
/// Not a type: `CacheOnDisk` admits absent older current and newer schema observations into closed
///   variants. Consuming maintenance transitions re-observe actual storage before effects, since an
///   earlier filesystem observation cannot guarantee later existence. All three real storage views
///   must report the owned directory and a present nonempty database file.
/// State: [talkbank-cache-storage-location-state]
/// Concurrency: [talkbank-cache-storage-location-isolation]
#[test]
fn explicit_directory_statistics_retain_opened_location() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempfile::tempdir()?;
    let identity = CacheIdentity::new(
        RulesVersion::for_testing("location"),
        ParserKind::TreeSitter,
    );
    let cache = CachePool::with_directory(dir.path().to_path_buf(), identity)?;
    let inspection = current(dir.path())?;
    let inspected = inspection.stats()?.storage;
    let maintenance = inspection.into_maintenance()?;
    for storage in [
        cache.stats()?.storage,
        inspected,
        maintenance.stats()?.storage,
    ] {
        match storage {
            StorageStats::Directory {
                cache_dir,
                database: DatabaseFile::Present { size_bytes, .. },
                ..
            } => {
                assert_eq!(cache_dir, dir.path());
                assert!(size_bytes > 0, "an opened database file is not empty");
            }
            other @ (StorageStats::InMemory | StorageStats::Directory { .. }) => {
                return Err(
                    format!("expected the opened directory with its file, got {other:?}").into(),
                );
            }
        }
    }
    Ok(())
}

/// Guards: In-memory database statistics contain no invented disk location.
/// Kind: boundary
/// Not a type: `CacheOnDisk` admits absent older current and newer schema observations into closed
///   variants. Consuming maintenance transitions re-observe actual storage before effects, since an
///   earlier filesystem observation cannot guarantee later existence. The actual in-memory cache
///   must report `InMemory` and zero stored entries.
/// State: [talkbank-cache-storage-location-state]
/// Concurrency: [talkbank-cache-storage-location-isolation]
#[test]
fn in_memory_statistics_have_no_filesystem_location() -> Result<(), Box<dyn std::error::Error>> {
    let identity = CacheIdentity::new(
        RulesVersion::for_testing("location"),
        ParserKind::TreeSitter,
    );
    let cache = CachePool::in_memory(identity)?;
    let stats = cache.stats()?;
    assert_eq!(stats.storage, StorageStats::InMemory);
    assert_eq!(stats.total_entries, 0);
    Ok(())
}

/// A read-only open writes nothing: with no cache it creates no directory,
/// lock or database and refuses; over a database no build migrated it
/// refuses without migrating it.
/// Guards: Read-only admission cannot create missing storage or initialize an empty database.
/// Kind: boundary
/// Not a type: `CacheOnDisk` admits absent older current and newer schema observations into closed
///   variants. Consuming maintenance transitions re-observe actual storage before effects, since an
///   earlier filesystem observation cannot guarantee later existence. Actual missing and
///   uninitialized paths must retain their refusal and byte/directory contents while an explicitly
///   created current database opens read-only.
/// State: [talkbank-cache-storage-location-state]
/// Concurrency: [talkbank-cache-storage-location-isolation]
#[test]
fn a_read_only_open_creates_and_migrates_nothing() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let identity = || {
        CacheIdentity::new(
            RulesVersion::for_testing("read-only"),
            ParserKind::TreeSitter,
        )
    };
    let absent = dir.path().join("absent");
    assert!(matches!(
        ReadOnlyCache::open_directory(absent.clone(), identity()),
        Err(CacheError::NoCacheDatabase { .. })
    ));
    assert!(!absent.exists(), "a read-only open created its directory");

    let unmigrated = dir.path().join("unmigrated");
    std::fs::create_dir_all(&unmigrated)?;
    let database = talkbank_cache::cache_db_path(&unmigrated);
    std::fs::write(&database, b"")?;
    assert!(matches!(
        ReadOnlyCache::open_directory(unmigrated.clone(), identity()),
        Err(CacheError::SchemaNotCurrent { .. })
    ));
    assert_eq!(std::fs::metadata(&database)?.len(), 0, "migrated");
    let entries: Vec<_> = std::fs::read_dir(&unmigrated)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<_, _>>()?;
    assert_eq!(
        entries,
        [database
            .file_name()
            .ok_or("the database path has a file name")?
            .to_owned()]
    );

    // A cache a writing run made is read.
    let made = dir.path().join("made");
    CachePool::with_directory(made.clone(), identity())?.close();
    ReadOnlyCache::open_directory(made, identity())
        .map_err(|error| format!("an existing cache opens: {error:?}"))?
        .close();
    Ok(())
}

/// One look tells the three states of a cache directory apart and writes
/// nothing: no database (nothing created), an older schema (not migrated),
/// a current one. Only the older schema's own transition migrates it, and a
/// schema newer than this build's is refused rather than called older.
/// Guards: Inspection preserves absent uninitialized current and newer-ledger distinctions.
/// Kind: boundary
/// Not a type: `CacheOnDisk` admits absent older current and newer schema observations into closed
///   variants. Consuming maintenance transitions re-observe actual storage before effects, since an
///   earlier filesystem observation cannot guarantee later existence. The actual storage-state
///   matrix must leave initial files untouched, permit explicit initialization and refuse a
///   synthetic newer migration ledger with its typed error.
/// State: [talkbank-cache-storage-location-state]
/// Concurrency: [talkbank-cache-storage-location-isolation]
#[test]
fn an_inspection_tells_the_directory_states_apart_and_writes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let absent = dir.path().join("absent");
    match CacheOnDisk::inspect_directory(absent.clone())? {
        CacheOnDisk::Absent(found) => assert_eq!(found.cache_dir(), absent),
        CacheOnDisk::OlderSchema(_) | CacheOnDisk::Current(_) => {
            return Err("an absent directory holds no database".into());
        }
    }
    assert!(!absent.exists(), "an inspection created its directory");

    let older = dir.path().join("older");
    std::fs::create_dir_all(&older)?;
    let database = talkbank_cache::cache_db_path(&older);
    std::fs::write(&database, b"")?;
    let CacheOnDisk::OlderSchema(found) = CacheOnDisk::inspect_directory(older.clone())? else {
        return Err("an unmigrated database has an older schema".into());
    };
    assert_eq!(std::fs::metadata(&database)?.len(), 0, "migrated");
    let maintenance = found.migrate()?;
    assert_eq!(maintenance.stats()?.total_entries, 0);
    maintenance.close();
    current(&older)?.close();

    // A newer build's ledger: a migration version past every one this build
    // knows. Written through a migrated cache, then stamped one version on.
    let newer = dir.path().join("newer");
    CachePool::with_directory(
        newer.clone(),
        CacheIdentity::new(RulesVersion::for_testing("newer"), ParserKind::TreeSitter),
    )?
    .close();
    let database = talkbank_cache::cache_db_path(&newer);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let options = sqlx::sqlite::SqliteConnectOptions::new().filename(&database);
            let pool = sqlx::SqlitePool::connect_with(options).await?;
            sqlx::query(
                "INSERT INTO _sqlx_migrations \
                 (version, description, success, checksum, execution_time) \
                 SELECT MAX(version) + 1, 'newer', 1, X'00', 0 FROM _sqlx_migrations",
            )
            .execute(&pool)
            .await?;
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        })?;
    assert!(matches!(
        CacheOnDisk::inspect_directory(newer.clone()),
        Err(CacheError::SchemaNewer { .. })
    ));
    assert!(matches!(
        CachePool::with_directory(
            newer,
            CacheIdentity::new(RulesVersion::for_testing("refused"), ParserKind::TreeSitter),
        ),
        Err(CacheError::Migration(_))
    ));
    // Refusal retains no query capability or pending inspection worker.
    std::fs::remove_file(&database)?;
    Ok(())
}

/// A failed ledger query also completes inspection shutdown. This is an
/// external resource contract: a mock cannot prove the OS releases the file.
/// Guards: Failed migration-ledger observation releases its real database resource.
/// Kind: boundary
/// Not a type: `CacheOnDisk` admits absent older current and newer schema observations into closed
///   variants. Consuming maintenance transitions re-observe actual storage before effects, since an
///   earlier filesystem observation cannot guarantee later existence. A deliberately incomplete
///   SQLite ledger must produce Database refusal and allow the database file to be removed
///   afterward.
/// State: [talkbank-cache-storage-location-state]
/// Concurrency: [talkbank-cache-storage-location-isolation]
#[test]
fn a_failed_ledger_read_releases_its_database() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let database = talkbank_cache::cache_db_path(dir.path());
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let options = sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&database)
                .create_if_missing(true);
            let pool = sqlx::SqlitePool::connect_with(options).await?;
            // Deliberately malformed external schema: the ledger reader's
            // query requires the missing `success` column.
            sqlx::query("CREATE TABLE _sqlx_migrations (version INTEGER)")
                .execute(&pool)
                .await?;
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        })?;
    assert!(matches!(
        CacheOnDisk::inspect_directory(dir.path().to_path_buf()),
        Err(CacheError::Database { .. })
    ));
    std::fs::remove_file(&database)?;
    Ok(())
}

/// Maintenance acts only on the database the look found: one that vanished
/// between the look and the writable open is refused, not recreated.
/// Guards: A maintenance transition cannot recreate a database deleted after inspection.
/// Kind: boundary
/// Not a type: `CacheOnDisk` admits absent older current and newer schema observations into closed
///   variants. Consuming maintenance transitions re-observe actual storage before effects, since an
///   earlier filesystem observation cannot guarantee later existence. The actual inspected empty
///   database must be removable and the later consuming migration must yield `NoCacheDatabase` while
///   leaving it absent.
/// State: [talkbank-cache-storage-location-state]
/// Concurrency: [talkbank-cache-storage-location-isolation]
#[test]
fn a_database_gone_since_the_look_is_not_recreated() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let database = talkbank_cache::cache_db_path(dir.path());
    std::fs::write(&database, b"")?;
    let CacheOnDisk::OlderSchema(found) = CacheOnDisk::inspect_directory(dir.path().to_path_buf())?
    else {
        return Err("an unmigrated database has an older schema".into());
    };
    std::fs::remove_file(&database)?;
    assert!(matches!(
        found.migrate(),
        Err(CacheError::NoCacheDatabase { .. })
    ));
    assert!(!database.exists(), "maintenance recreated the database");
    Ok(())
}
