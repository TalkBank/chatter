//! Regression test for the validation-rules-version cache key.
//!
//! # The bug this pins
//!
//! The validation-result cache is keyed on file content, path, and alignment
//! mode, but historically the only "version" dimension was the
//! `talkbank-cache` crate's package version (`CARGO_PKG_VERSION`). That string
//! does NOT change when the validation *rules* change (a new rule like E370,
//! "retrace marker must be followed by material", is added in `talkbank-model`,
//! not `talkbank-cache`). So a "Valid" result cached before E370 existed kept
//! being served after E370 was added, even though a fresh validation now
//! rejects the file. `chatter validate` (the designated authority on CHAT
//! validity) therefore returned a stale "Valid" verdict.
//!
//! # What "fixed" means
//!
//! The cache key must incorporate a *validation-rules version*: any change to
//! the active rule set must invalidate prior entries. The test models a rules
//! change by opening two caches over the *same* SQLite directory under two
//! different [`RulesVersion`] values, and asserts that a result written under
//! the first rules version is invisible to a lookup under the second.

use std::io::Write as _;

use talkbank_cache::{CachePool, RulesVersion};

/// A minimal but well-formed CHAT file. Content is irrelevant to this test
/// (we only care about cache-key behavior), but the cache reads the file from
/// disk to compute its content hash, so the file must exist.
const CHAT_CONTENT: &str = "@UTF8\n@Begin\n@End\n";

/// Write `content` to `dir/name` and return the path. The caller keeps `dir`
/// alive so the file stays on disk for the duration of the test.
fn write_temp_cha(
    dir: &std::path::Path,
    name: &str,
    content: &str,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let path = dir.join(name);
    let mut file =
        std::fs::File::create(&path).map_err(|error| format!("create temp cha file: {error:?}"))?;
    file.write_all(content.as_bytes())
        .map_err(|error| format!("write temp cha content: {error:?}"))?;
    Ok(path)
}

// Test concurrency talkbank-cache-rules-version-invalidation-isolation: cache generations are
// opened sequentially under unique temporary roots; the fixture bytes remain unchanged and no user
// cache is consulted.

// Test state talkbank-cache-rules-version-invalidation-state: each contract owns one persistent
// SQLite root and a separate stable source-file root because real close/reopen key isolation is
// observed.

/// Guards: A persistent verdict cannot cross a validation-rule generation change.
/// Kind: boundary
/// Not a type: `CacheIdentity` carries the admitted version and parser namespace into each pool. File
///   content remains fixed while actual persistent handles are reopened under a distinct
///   observation identity. The actual row must be readable under its original rules identity and
///   miss under the later rules identity with identical stored path/content.
/// State: [talkbank-cache-rules-version-invalidation-state]
/// Concurrency: [talkbank-cache-rules-version-invalidation-isolation]
#[test]
fn validation_result_is_not_served_across_a_rules_version_change()
-> Result<(), Box<dyn std::error::Error>> {
    // A persistent, shared cache directory: both cache handles below open the
    // SAME on-disk SQLite database, exactly as two `chatter validate` runs
    // would on the same machine across a rule-set change.
    let cache_dir =
        tempfile::tempdir().map_err(|error| format!("create temp cache dir: {error:?}"))?;

    // A separate directory for the CHAT fixture, kept stable across both runs
    // so the content hash is identical (isolating the rules-version dimension).
    let file_dir =
        tempfile::tempdir().map_err(|error| format!("create temp file dir: {error:?}"))?;
    let file_path = write_temp_cha(file_dir.path(), "sample.cha", CHAT_CONTENT)?;

    // Two distinct rules versions, standing in for "before rule E370" and
    // "after rule E370". Real callers obtain this from the active rule set;
    // here we inject it directly to drive the cache-key behavior.
    let rules_before = RulesVersion::for_testing("rules-without-e370");
    let rules_after = RulesVersion::for_testing("rules-with-e370");

    // --- Run 1: validate under the OLD rule set, cache "Valid" ---
    {
        let cache = CachePool::with_directory(
            cache_dir.path().to_path_buf(),
            talkbank_cache::CacheIdentity::new(
                rules_before,
                talkbank_model::ParserKind::TreeSitter,
            ),
        )
        .map_err(|error| format!("open cache under old rules version: {error:?}"))?;
        crate::shim::set_validation(
            &cache,
            &file_path,
            talkbank_model::validation::AlignmentValidation::Structure,
            talkbank_cache::CacheOutcome::Valid,
        )
        .map_err(|error| format!("cache a valid result under old rules: {error:?}"))?;

        // Sanity check: the same rules version reads its own entry back.
        assert_eq!(
            crate::shim::get_validation(
                &cache,
                &file_path,
                talkbank_model::validation::AlignmentValidation::Structure
            )?,
            Some(talkbank_cache::CacheOutcome::Valid),
            "a result must be readable under the rules version that wrote it"
        );
    }

    // --- Run 2: the rule set has changed; the OLD "Valid" must NOT be served ---
    {
        let cache = CachePool::with_directory(
            cache_dir.path().to_path_buf(),
            talkbank_cache::CacheIdentity::new(rules_after, talkbank_model::ParserKind::TreeSitter),
        )
        .map_err(|error| format!("open cache under new rules version: {error:?}"))?;

        assert_eq!(
            crate::shim::get_validation(
                &cache,
                &file_path,
                talkbank_model::validation::AlignmentValidation::Structure
            )?,
            None,
            "a result cached under a different validation-rules version must be a \
             cache MISS, forcing fresh re-validation; serving the stale 'Valid' here \
             is the E370 silent-staleness bug"
        );
    }
    Ok(())
}

/// Regression test for the PARSE-behaviour dimension of the cache key.
///
/// # The bug this pins
///
/// A grammar change (in the separate `tree-sitter-talkbank` crate) alters
/// what parses, which alters what validates, exactly like a validation-rule
/// change does. `talkbank-cache` cannot compute a grammar fingerprint itself
/// (see `rules_version.rs`'s module doc comment for why depending on the
/// parser crate is banned here), so `RulesVersion::current_with_rule_selection`
/// takes it as a mandatory caller-supplied `parser_fingerprint` parameter on
/// `RulesVersion::current_with_rule_selection` instead. This test drives that parameter directly, standing in for "the
/// real `talkbank_parser::GRAMMAR_FINGERPRINT` before a grammar edit" and
/// "... after one", the same way `RulesVersion::for_testing` stands in for a
/// validation-rules change in the sibling test above.
///
/// # What "fixed" means
///
/// A validation result written under one `parser_fingerprint` must be
/// invisible to a lookup that supplies a different one, even when the
/// [`talkbank_model::RuleSelection`] and the compiled-in validation rule set
/// are otherwise identical. This is the cache-level half of the fix;
/// the CLI/desktop-level half (composing `talkbank_parser::GRAMMAR_FINGERPRINT`
/// into the call) cannot be exercised from this crate, since `talkbank-cache`
/// does not and must not depend on the parser crate.
/// Guards: A persistent verdict cannot cross a parser-behavior fingerprint change.
/// Kind: boundary
/// Not a type: `CacheIdentity` carries the admitted version and parser namespace into each pool. File
///   content remains fixed while actual persistent handles are reopened under a distinct
///   observation identity. The actual row under grammar-fp-a must remain readable there and miss
///   under grammar-fp-b with equal rule selection and source bytes.
/// State: [talkbank-cache-rules-version-invalidation-state]
/// Concurrency: [talkbank-cache-rules-version-invalidation-isolation]
#[test]
fn validation_result_is_not_served_across_a_parser_fingerprint_change()
-> Result<(), Box<dyn std::error::Error>> {
    let cache_dir =
        tempfile::tempdir().map_err(|error| format!("create temp cache dir: {error:?}"))?;

    let file_dir =
        tempfile::tempdir().map_err(|error| format!("create temp file dir: {error:?}"))?;
    let file_path = write_temp_cha(file_dir.path(), "sample.cha", CHAT_CONTENT)?;

    // Same rule selection throughout: only the parser fingerprint differs
    // between the two runs, isolating the dimension under test.
    let rules = talkbank_model::RuleSelection::new();
    let rules_before_grammar_change =
        RulesVersion::current_with_rule_selection(&rules, "grammar-fp-a");
    let rules_after_grammar_change =
        RulesVersion::current_with_rule_selection(&rules, "grammar-fp-b");

    // --- Run 1: validate under the OLD grammar, cache "Valid" ---
    {
        let cache = CachePool::with_directory(
            cache_dir.path().to_path_buf(),
            talkbank_cache::CacheIdentity::new(
                rules_before_grammar_change,
                talkbank_model::ParserKind::TreeSitter,
            ),
        )
        .map_err(|error| format!("open cache under old parser fingerprint: {error:?}"))?;
        crate::shim::set_validation(
            &cache,
            &file_path,
            talkbank_model::validation::AlignmentValidation::Structure,
            talkbank_cache::CacheOutcome::Valid,
        )
        .map_err(|error| format!("cache a valid result under old parser fingerprint: {error:?}"))?;

        assert_eq!(
            crate::shim::get_validation(
                &cache,
                &file_path,
                talkbank_model::validation::AlignmentValidation::Structure
            )?,
            Some(talkbank_cache::CacheOutcome::Valid),
            "a result must be readable under the parser fingerprint that wrote it"
        );
    }

    // --- Run 2: the grammar has changed; the OLD "Valid" must NOT be served ---
    {
        let cache = CachePool::with_directory(
            cache_dir.path().to_path_buf(),
            talkbank_cache::CacheIdentity::new(
                rules_after_grammar_change,
                talkbank_model::ParserKind::TreeSitter,
            ),
        )
        .map_err(|error| format!("open cache under new parser fingerprint: {error:?}"))?;

        assert_eq!(
            crate::shim::get_validation(
                &cache,
                &file_path,
                talkbank_model::validation::AlignmentValidation::Structure
            )?,
            None,
            "a result cached under a different parser fingerprint must be a cache \
             MISS, forcing fresh re-validation under the new grammar; serving the \
             stale 'Valid' here is the same silent-staleness bug as the \
             validation-rules-version case, one dimension over"
        );
    }
    Ok(())
}
