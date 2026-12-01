// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Consumer contracts for the public cache facade and validation identity.
//! Row payloads are supplied bytes. Only canonical location admission and
//! real SQLite behavior need an external adapter here.

use talkbank_cache::{CacheError, ValidationCache, VerdictReader};
use talkbank_model::ResolvedPath;
use talkbank_model::validation::AlignmentValidation::Structure;
use talkbank_transform::{CacheLookup, CacheOutcome, CachePool};

// Test concurrency talkbank-transform-cache-tests-isolation: pools and admitted roots are
// independent per test. Operations run sequentially without shared files or global cache
// configuration.

// Test state talkbank-transform-cache-tests-state: each contract owns a unique empty TempDir
// solely for canonical location admission and a real isolated in-memory SQLite pool/runtime.
// ContentHash uses literal supplied bytes; no CHAT fixture is written or read.

/// Guards: The public cache facade clears its stored population and reports zero entries.
/// Kind: contract
/// Not a type: CacheIdentity carries the parser/rule namespace, ResolvedPath admits each location
///   once and ContentHash carries the supplied byte identity. Real storage effects belong to
///   CachePool; runner policy matrices already use RecordingCache. One actual SQLite row must be
///   readable before clear then become a miss with deletion count one and final total zero.
/// State: [talkbank-transform-cache-tests-state]
/// Concurrency: [talkbank-transform-cache-tests-isolation]
#[test]
fn cache_clear_all() -> Result<(), CacheError> {
    let directory = tempfile::tempdir().map_err(|error| CacheError::Message(error.to_string()))?;
    let path = ResolvedPath::of_file(&directory.path().join("row.cha")).expect("admitted location");
    let content = talkbank_cache::ContentHash::of(b"supplied cache payload");
    let cache = CachePool::in_memory(talkbank_cache::CacheIdentity::new(
        talkbank_cache::RulesVersion::current(),
        talkbank_model::ParserKind::TreeSitter,
    ))?;
    cache.set(&path, &content, Structure, CacheOutcome::Valid)?;
    assert_eq!(
        cache.get(&path, &content, Structure)?,
        CacheLookup::Hit(CacheOutcome::Valid)
    );
    assert_eq!(cache.clear(&talkbank_transform::CacheScope::All)?, 1);
    assert_eq!(cache.get(&path, &content, Structure)?, CacheLookup::Miss);
    assert_eq!(cache.stats()?.total_entries, 0);
    Ok(())
}

/// Guards: The VerdictReader adapter distinguishes path identity with identical content.
/// Kind: contract
/// Not a type: CacheIdentity carries the parser/rule namespace, ResolvedPath admits each location
///   once and ContentHash carries the supplied byte identity. Real storage effects belong to
///   CachePool; runner policy matrices already use RecordingCache. Two admitted locations with the
///   same payload hash must retain opposite verdicts while a third location misses through the
///   trait-object reader.
/// State: [talkbank-transform-cache-tests-state]
/// Concurrency: [talkbank-transform-cache-tests-isolation]
#[test]
fn cache_multiple_paths_independent() -> Result<(), CacheError> {
    let directory = tempfile::tempdir().map_err(|error| CacheError::Message(error.to_string()))?;
    let path_a =
        ResolvedPath::of_file(&directory.path().join("a.cha")).expect("admitted A location");
    let path_b =
        ResolvedPath::of_file(&directory.path().join("b.cha")).expect("admitted B location");
    let content = talkbank_cache::ContentHash::of(b"same supplied payload");
    let cache = CachePool::in_memory(talkbank_cache::CacheIdentity::new(
        talkbank_cache::RulesVersion::current(),
        talkbank_model::ParserKind::TreeSitter,
    ))?;
    cache.set(&path_a, &content, Structure, CacheOutcome::Valid)?;
    cache.set(&path_b, &content, Structure, CacheOutcome::Invalid)?;
    let reader: &dyn talkbank_cache::VerdictReader = &cache;
    assert_eq!(
        reader.get(&path_a, &content, Structure)?,
        CacheLookup::Hit(CacheOutcome::Valid)
    );
    assert_eq!(
        reader.get(&path_b, &content, Structure)?,
        CacheLookup::Hit(CacheOutcome::Invalid)
    );
    assert_eq!(
        reader.get(
            &ResolvedPath::of_file(&directory.path().join("absent.cha")).unwrap(),
            &content,
            Structure
        )?,
        CacheLookup::Miss
    );
    Ok(())
}

/// Source-level parser fixes must invalidate verdicts without a version bump.
/// Backend row namespaces must still share one generation for retention.
/// Guards: Validation identity incorporates implementation changes beyond the grammar generation.
/// Kind: policy
/// Not a type: ValidationConfig computes a retained CacheIdentity from the current rules and
///   combined producer fingerprints before a cache is used. The current producer identity must
///   differ from the grammar-only key and remain shared across the two parser-selector namespaces.
/// State: none
/// Concurrency: none
#[test]
fn parser_implementations_extend_the_grammar_generation() {
    let config = talkbank_transform::ValidationConfig::default();
    let old = talkbank_cache::RulesVersion::current_with_rule_selection(
        &config.rules,
        talkbank_parser::GRAMMAR_FINGERPRINT,
    );
    assert_ne!(config.cache_identity().rules_version(), &old);
    let alternative = talkbank_transform::ValidationConfig {
        parser_kind: talkbank_model::ParserKind::Re2c,
        ..config.clone()
    };
    assert_eq!(
        config.cache_identity().rules_version(),
        alternative.cache_identity().rules_version()
    );
}
