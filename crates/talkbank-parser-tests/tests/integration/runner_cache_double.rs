//! A synchronized typed verdict store for runner policy and scheduling contracts.
//! Actual SQLite persistence is qualified by the focused cache adapter journey.

use std::sync::Mutex;
use talkbank_cache::{
    CacheError, CacheIdentity, CacheLookup, CacheOutcome, ContentHash, ResolvedPath,
    RoundtripOutcome, ValidationCache, VerdictReader,
};
use talkbank_model::validation::AlignmentValidation;

#[derive(PartialEq, Eq)]
struct Key {
    path: ResolvedPath,
    content: ContentHash,
    alignment: AlignmentValidation,
}

impl Key {
    fn capture(path: &ResolvedPath, content: &ContentHash, alignment: AlignmentValidation) -> Self {
        Self {
            path: path.clone(),
            content: content.clone(),
            alignment,
        }
    }
}

struct Entries<V>(Vec<(Key, V)>);

impl<V: Copy> Entries<V> {
    fn get(&self, key: &Key) -> CacheLookup<V> {
        match self.0.iter().find(|(stored, _)| stored == key) {
            Some((_, verdict)) => CacheLookup::Hit(*verdict),
            None => CacheLookup::Miss,
        }
    }

    fn set(&mut self, key: Key, verdict: V) {
        if let Some((_, stored)) = self.0.iter_mut().find(|(stored, _)| stored == &key) {
            *stored = verdict;
        } else {
            self.0.push((key, verdict));
        }
    }
}

struct StoredVerdicts {
    validation: Entries<CacheOutcome>,
    roundtrip: Entries<RoundtripOutcome>,
}

pub(super) struct MemoryCache {
    identity: CacheIdentity,
    entries: Mutex<StoredVerdicts>,
}

impl MemoryCache {
    pub(super) fn new(identity: CacheIdentity) -> Self {
        Self {
            identity,
            entries: Mutex::new(StoredVerdicts {
                validation: Entries(Vec::new()),
                roundtrip: Entries(Vec::new()),
            }),
        }
    }
}

impl VerdictReader for MemoryCache {
    fn identity(&self) -> &CacheIdentity {
        &self.identity
    }

    fn get(
        &self,
        path: &ResolvedPath,
        content: &ContentHash,
        alignment: AlignmentValidation,
    ) -> Result<CacheLookup<CacheOutcome>, CacheError> {
        Ok(self
            .entries
            .lock()
            .expect("verdict lock")
            .validation
            .get(&Key::capture(path, content, alignment)))
    }

    fn get_roundtrip(
        &self,
        path: &ResolvedPath,
        content: &ContentHash,
        alignment: AlignmentValidation,
    ) -> Result<CacheLookup<RoundtripOutcome>, CacheError> {
        Ok(self
            .entries
            .lock()
            .expect("verdict lock")
            .roundtrip
            .get(&Key::capture(path, content, alignment)))
    }
}

impl ValidationCache for MemoryCache {
    fn set(
        &self,
        path: &ResolvedPath,
        content: &ContentHash,
        alignment: AlignmentValidation,
        outcome: CacheOutcome,
    ) -> Result<(), CacheError> {
        self.entries
            .lock()
            .expect("verdict lock")
            .validation
            .set(Key::capture(path, content, alignment), outcome);
        Ok(())
    }

    fn set_roundtrip(
        &self,
        path: &ResolvedPath,
        content: &ContentHash,
        alignment: AlignmentValidation,
        outcome: RoundtripOutcome,
    ) -> Result<(), CacheError> {
        self.entries
            .lock()
            .expect("verdict lock")
            .roundtrip
            .set(Key::capture(path, content, alignment), outcome);
        Ok(())
    }
}
