//! Roundtrip test cache operations.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use sqlx::SqlitePool;

use talkbank_model::ResolvedPath;
use talkbank_model::validation::AlignmentValidation;

use super::cache_utils::{
    self as cache_utils, CacheKey, CachedAt, alignment_column, roundtrip_column,
    roundtrip_from_column,
};
use super::error::CacheError;
use super::trait_def::{CacheLookup, ContentHash, RoundtripOutcome};
use super::types::CacheIdentity;

/// The cached roundtrip verdict for `content`.
///
/// `rules_version` is bound into the `version` column so a roundtrip outcome
/// produced under a different validation rule set is a cache MISS. A
/// database failure, or a tested row with no verdict, is an `Err`.
pub async fn get_roundtrip(
    pool: &SqlitePool,
    identity: &CacheIdentity,
    path: &ResolvedPath,
    content: &ContentHash,
    alignment: AlignmentValidation,
) -> Result<CacheLookup<RoundtripOutcome>, CacheError> {
    let key = CacheKey::of(path, identity.roundtrip_namespace());

    let row = sqlx::query_as::<_, (String, i64, Option<i64>)>(
        "SELECT content_hash, roundtrip_tested, roundtrip_passed
         FROM file_cache
         WHERE path_hash = ?1 AND version = ?2 AND check_alignment = ?3 AND parser_kind = ?4",
    )
    .bind(key.as_str())
    .bind(identity.rules_version().as_str())
    .bind(alignment_column(alignment))
    .bind(identity.parser().cache_label())
    .fetch_optional(pool)
    .await
    .map_err(|source| CacheError::Database { source })?;

    match row {
        // A verdict for other content is no verdict for this content.
        Some((cached_hash, ..)) if cached_hash != content.as_str() => Ok(CacheLookup::Miss),
        None | Some((_, 0, _)) => Ok(CacheLookup::Miss),
        // Not roundtrip-tested: no roundtrip verdict.
        Some((_, 1, Some(passed))) => Ok(CacheLookup::Hit(roundtrip_from_column(passed)?)),
        Some((_, 1, None)) => Err(CacheError::CorruptColumn {
            column: "roundtrip_passed",
            value: None,
        }),
        Some((_, tested, _)) => Err(CacheError::CorruptColumn {
            column: "roundtrip_tested",
            value: Some(tested),
        }),
    }
}

/// Store the roundtrip verdict for `content`.
///
/// The row is tagged with `rules_version`, so it is only ever served back to a
/// query carrying the same validation rule set.
pub async fn set_roundtrip(
    pool: &SqlitePool,
    identity: &CacheIdentity,
    path: &ResolvedPath,
    content: &ContentHash,
    alignment: AlignmentValidation,
    outcome: RoundtripOutcome,
) -> Result<(), CacheError> {
    let key = CacheKey::of(path, identity.roundtrip_namespace());
    let path_str = cache_utils::column(path);
    let passed = roundtrip_column(outcome);

    sqlx::query(
        "INSERT OR REPLACE INTO file_cache
         (path_hash, file_path, content_hash, version, cached_at, check_alignment, is_valid,
          roundtrip_tested, roundtrip_passed, parser_kind)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9)",
    )
    .bind(key.as_str())
    .bind(&path_str)
    .bind(content.as_str())
    .bind(identity.rules_version().as_str())
    .bind(CachedAt::now().column())
    .bind(alignment_column(alignment))
    .bind(passed) // is_valid mirrors roundtrip result
    .bind(passed)
    .bind(identity.parser().cache_label())
    .execute(pool)
    .await
    .map_err(|source| CacheError::Database { source })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_pool() -> Result<SqlitePool, Box<dyn std::error::Error>> {
        let pool = SqlitePool::connect("sqlite::memory:")
            .await
            .map_err(|error| format!("open sqlite in-memory: {error:?}"))?;
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .map_err(|error| format!("run migrations: {error:?}"))?;
        Ok(pool)
    }

    /// Guards: Rewriting a roundtrip key retains one row and the latest verdict.
    /// Kind: boundary
    /// Not a type: Parser-qualified `CacheIdentity` `ContentHash` and `AlignmentValidation` carry the
    ///   complete roundtrip row key before SQL effects. Actual SQLite must contain one
    ///   parser-qualified row after Failed then Passed writes and read back Passed.
    /// State: The async contract owns a fresh migrated in-memory SQLite pool and one resolved path
    ///   identity for actual uniqueness/readback behavior.
    /// Concurrency: The database and runtime task are isolated from every other test and no on-disk
    ///   cache or global settings are used.
    #[tokio::test]
    async fn set_roundtrip_replaces_existing_row_for_same_key()
    -> Result<(), Box<dyn std::error::Error>> {
        let pool = test_pool().await?;
        let path = ResolvedPath::of_file(std::path::Path::new("sample.cha"))
            .map_err(|error| format!("resolvable path: {error:?}"))?;
        let content = ContentHash::of("@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|demo|CHI|2;00.00|||Target_Child|||\n*CHI:\thello .\n@End\n".as_bytes());
        let identity = CacheIdentity::new(
            crate::RulesVersion::for_testing("test-rules"),
            talkbank_model::ParserKind::TreeSitter,
        );
        for outcome in [RoundtripOutcome::Failed, RoundtripOutcome::Passed] {
            set_roundtrip(
                &pool,
                &identity,
                &path,
                &content,
                AlignmentValidation::Structure,
                outcome,
            )
            .await
            .map_err(|error| format!("cache roundtrip result: {error:?}"))?;
        }

        let key = CacheKey::of(&path, identity.roundtrip_namespace());
        let row_count: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM file_cache
             WHERE path_hash = ?1 AND version = ?2 AND check_alignment = ?3 AND parser_kind = ?4",
        )
        .bind(key.as_str())
        .bind(identity.rules_version().as_str())
        .bind(0_i32)
        .bind("tree-sitter")
        .fetch_one(&pool)
        .await
        .map_err(|error| format!("count roundtrip rows: {error:?}"))?;

        assert_eq!(
            row_count.0, 1,
            "cache should keep exactly one row per roundtrip key"
        );
        assert_eq!(
            get_roundtrip(
                &pool,
                &identity,
                &path,
                &content,
                AlignmentValidation::Structure
            )
            .await?,
            CacheLookup::Hit(RoundtripOutcome::Passed),
            "latest roundtrip result should win"
        );
        Ok(())
    }
}
