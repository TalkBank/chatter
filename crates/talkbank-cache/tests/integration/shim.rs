//! Test shim over the typed cache API, for tests written against files on
//! disk: it reads the file and hashes what it read, as the validation runner
//! does, and keys it by the file's `ResolvedPath`. Typed end to end: the
//! coverage and the verdict are the cache's own types, never booleans the
//! shim would have to translate.
//!
//! ONE copy for every crate's tests: talkbank-transform and
//! talkbank-parser-tests include this file with `#[path]`, so each test
//! target uses part of it.
#![allow(dead_code)]

use std::path::Path;
use std::sync::Mutex;
use talkbank_cache::{
    CacheError, CacheLookup, CacheOutcome, CachePool, ContentHash, ResolvedPath, RoundtripOutcome,
    ValidationCache, VerdictReader,
};
use talkbank_model::validation::AlignmentValidation;

/// The hash of the file's current bytes.
pub fn content(path: &Path) -> Result<ContentHash, Box<dyn std::error::Error>> {
    Ok(ContentHash::of(&std::fs::read(path)?))
}

/// The cache's form of the file's path.
pub fn cached(path: &Path) -> Result<ResolvedPath, Box<dyn std::error::Error>> {
    Ok(ResolvedPath::of_file(path).map_err(|error| format!("resolvable path: {error:?}"))?)
}

/// A lookup's verdict, `None` for a miss; a failed lookup fails the test.
pub fn verdict<V>(lookup: Result<CacheLookup<V>, CacheError>) -> Result<Option<V>, CacheError> {
    Ok(match lookup? {
        CacheLookup::Hit(outcome) => Some(outcome),
        CacheLookup::Miss => None,
    })
}

/// One observed canonical file location and the hash of the bytes read there.
/// A snapshot queries those captured bytes even if the external file later
/// changes. Observe again when the contract needs the current file contents.
pub struct FileSnapshot {
    path: ResolvedPath,
    content: ContentHash,
}

impl FileSnapshot {
    pub fn read(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let path = cached(path)?;
        let content = content(path.as_path())?;
        Ok(Self { path, content })
    }

    pub fn set_validation(
        &self,
        cache: &CachePool,
        alignment: AlignmentValidation,
        outcome: CacheOutcome,
    ) -> Result<(), CacheError> {
        cache.set(&self.path, &self.content, alignment, outcome)
    }
    pub fn get_validation(
        &self,
        cache: &CachePool,
        alignment: AlignmentValidation,
    ) -> Result<Option<CacheOutcome>, CacheError> {
        verdict(cache.get(&self.path, &self.content, alignment))
    }
    pub fn set_roundtrip(
        &self,
        cache: &CachePool,
        alignment: AlignmentValidation,
        outcome: RoundtripOutcome,
    ) -> Result<(), CacheError> {
        cache.set_roundtrip(&self.path, &self.content, alignment, outcome)
    }
    pub fn get_roundtrip(
        &self,
        cache: &CachePool,
        alignment: AlignmentValidation,
    ) -> Result<Option<RoundtripOutcome>, CacheError> {
        verdict(cache.get_roundtrip(&self.path, &self.content, alignment))
    }
}

/// Observe the file's current bytes for this one write.
pub fn set_validation(
    cache: &CachePool,
    path: &Path,
    alignment: AlignmentValidation,
    outcome: CacheOutcome,
) -> Result<(), Box<dyn std::error::Error>> {
    Ok(FileSnapshot::read(path)?.set_validation(cache, alignment, outcome)?)
}

/// Observe the file's current bytes for this one lookup.
pub fn get_validation(
    cache: &CachePool,
    path: &Path,
    alignment: AlignmentValidation,
) -> Result<Option<CacheOutcome>, Box<dyn std::error::Error>> {
    Ok(FileSnapshot::read(path)?.get_validation(cache, alignment)?)
}

/// Observe the file's current bytes for this roundtrip write.
pub fn set_roundtrip(
    cache: &CachePool,
    path: &Path,
    alignment: AlignmentValidation,
    outcome: RoundtripOutcome,
) -> Result<(), Box<dyn std::error::Error>> {
    Ok(FileSnapshot::read(path)?.set_roundtrip(cache, alignment, outcome)?)
}

/// Observe the file's current bytes for this roundtrip lookup.
pub fn get_roundtrip(
    cache: &CachePool,
    path: &Path,
    alignment: AlignmentValidation,
) -> Result<Option<RoundtripOutcome>, Box<dyn std::error::Error>> {
    Ok(FileSnapshot::read(path)?.get_roundtrip(cache, alignment)?)
}

/// Test data: valid for an even index, invalid for an odd one, so a row
/// read back for the wrong file shows.
pub const fn alternating(index: usize) -> CacheOutcome {
    match index % 2 {
        0 => CacheOutcome::Valid,
        _ => CacheOutcome::Invalid,
    }
}

/// A test cache's refusal to store.
pub fn refused(reason: &str) -> CacheError {
    CacheError::Message(reason.to_owned())
}

/// One write a [`RefusingCache`] was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attempt {
    /// A validation verdict for this file, coverage and outcome.
    Validation(ResolvedPath, AlignmentValidation, CacheOutcome),
    /// A roundtrip verdict for this file, coverage and outcome.
    Roundtrip(ResolvedPath, AlignmentValidation, RoundtripOutcome),
}

/// A cache that has no verdict for anything and refuses every write,
/// recording what it was asked to store. Opened for `identity`, as a run's
/// cache is opened for its configuration's.
pub struct RefusingCache {
    identity: talkbank_cache::CacheIdentity,
    attempts: Mutex<Vec<Attempt>>,
}

impl RefusingCache {
    /// A refusing cache for `identity`.
    pub const fn new(identity: talkbank_cache::CacheIdentity) -> Self {
        Self {
            identity,
            attempts: Mutex::new(Vec::new()),
        }
    }

    /// Every write attempted so far, in order.
    pub fn attempts(&self) -> Result<Vec<Attempt>, Box<dyn std::error::Error>> {
        Ok(self
            .attempts
            .lock()
            .map_err(|error| format!("attempt log: {error:?}"))?
            .clone())
    }
}

impl VerdictReader for RefusingCache {
    fn identity(&self) -> &talkbank_cache::CacheIdentity {
        &self.identity
    }

    fn get(
        &self,
        _: &ResolvedPath,
        _: &ContentHash,
        _: AlignmentValidation,
    ) -> Result<CacheLookup<CacheOutcome>, CacheError> {
        Ok(CacheLookup::Miss)
    }

    fn get_roundtrip(
        &self,
        _: &ResolvedPath,
        _: &ContentHash,
        _: AlignmentValidation,
    ) -> Result<CacheLookup<RoundtripOutcome>, CacheError> {
        Ok(CacheLookup::Miss)
    }
}

impl ValidationCache for RefusingCache {
    fn set(
        &self,
        path: &ResolvedPath,
        _: &ContentHash,
        alignment: AlignmentValidation,
        outcome: CacheOutcome,
    ) -> Result<(), CacheError> {
        self.attempts
            .lock()
            .map_err(|error| CacheError::Message(format!("attempt log: {error}")))?
            .push(Attempt::Validation(path.clone(), alignment, outcome));
        Err(refused("test storage refuses persistence"))
    }

    fn set_roundtrip(
        &self,
        path: &ResolvedPath,
        _: &ContentHash,
        alignment: AlignmentValidation,
        outcome: RoundtripOutcome,
    ) -> Result<(), CacheError> {
        self.attempts
            .lock()
            .map_err(|error| CacheError::Message(format!("attempt log: {error}")))?
            .push(Attempt::Roundtrip(path.clone(), alignment, outcome));
        Err(refused("test storage refuses persistence"))
    }
}
