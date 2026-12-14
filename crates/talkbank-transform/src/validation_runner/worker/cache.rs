//! The validation run's cache: serving a file's verdict from it, reading
//! and writing it, and the status a cached verdict gives.
//!
//! These are effects of the run, decided by what the cache holds and whether
//! it fails, never by the CHAT a file contains: a file served from the cache
//! is not parsed. Their contract tests are in `validation_runner/tests.rs`
//! (`clean_file_cached_as_valid`, `warnings_only_file_cached_as_invalid`,
//! `a_failing_cache_is_counted_and_the_file_still_validated`,
//! `internal_failure_is_neither_valid_nor_invalid_and_never_cached`,
//! `roundtrip_internal_failure_is_not_a_mismatch_or_cached_verdict`,
//! `a_run_without_a_cache_has_no_hit_rate`).

use super::super::config::{RoundtripCheck, RunCache};
use super::super::types::{
    CacheUse, FileDiagnostics, FileStatus, RoundtripVerdict, ValidationTally,
};
use super::ReadTranscript;
use crate::paths::StoredTranscript;
use talkbank_cache::{
    CacheLookup, CacheOutcome, ContentHash, RoundtripOutcome, ValidationCache, VerdictReader,
};
use talkbank_model::validation::AlignmentValidation;

/// A worker's cache rights. Only the writing case holds a write capability.
enum CacheAccess<'a> {
    ReadOnly(&'a dyn VerdictReader),
    ReadWrite(&'a dyn ValidationCache),
}

/// Cache access bound to one stored transcript and the bytes read from it.
///
/// Admit the run's capability before hashing. An uncached run needs no key.
/// Every operation on a binding uses the same resolved path, content hash
/// and validation coverage.
pub(super) struct CacheBinding<'a> {
    access: CacheAccess<'a>,
    stored: &'a StoredTranscript,
    hash: ContentHash,
    alignment: AlignmentValidation,
}

impl<'a> CacheBinding<'a> {
    pub(super) fn for_source(
        cache: &'a RunCache,
        source: &ReadTranscript<'a>,
        alignment: AlignmentValidation,
    ) -> Option<Self> {
        let access = match cache {
            RunCache::Absent => return None,
            RunCache::ReadOnly(reader) => CacheAccess::ReadOnly(reader.as_ref()),
            RunCache::ReadWrite(cache) => CacheAccess::ReadWrite(cache.as_ref()),
        };
        Some(Self {
            access,
            stored: source.stored,
            hash: ContentHash::of(source.text().as_bytes()),
            alignment,
        })
    }

    /// Inspect the stored validation verdict. A clean hit can skip parsing.
    /// An invalid hit is checked afresh so the user gets current findings.
    pub(super) fn serve(
        &self,
        roundtrip: RoundtripCheck,
        tally: &mut ValidationTally,
    ) -> Served<'_> {
        let Some(CacheOutcome::Valid) = self.lookup(tally, |cache| {
            cache.get(self.stored.resolved(), &self.hash, self.alignment)
        }) else {
            return Served::Validate(RoundtripLookup::Pending(self));
        };
        tracing::debug!(file = ?self.stored.path(), "Cache hit (valid) - skipping reparse");
        match (self.alignment, roundtrip) {
            // A partial check establishes that it found nothing.
            (AlignmentValidation::Structure, _) => {
                Served::Hit(FileStatus::Unverified { warnings: None })
            }
            (AlignmentValidation::IncludeTierAlignment, RoundtripCheck::Skip) => {
                Served::Hit(FileStatus::Valid {
                    roundtrip: RoundtripVerdict::NotRequested,
                    warnings: None,
                })
            }
            (AlignmentValidation::IncludeTierAlignment, RoundtripCheck::Run) => {
                match self.roundtrip(tally) {
                    Some(verdict) => Served::Hit(cached_roundtrip_status(verdict, None)),
                    None => Served::Validate(RoundtripLookup::Missed(self)),
                }
            }
        }
    }

    pub(super) fn writer(&self) -> Option<CacheWriter<'_>> {
        match self.access {
            CacheAccess::ReadOnly(_) => None,
            CacheAccess::ReadWrite(store) => Some(CacheWriter {
                binding: self,
                store,
            }),
        }
    }

    fn roundtrip(&self, tally: &mut ValidationTally) -> Option<RoundtripOutcome> {
        self.lookup(tally, |cache| {
            cache.get_roundtrip(self.stored.resolved(), &self.hash, self.alignment)
        })
    }

    /// Count a read failure and continue with a fresh verdict.
    fn lookup<V>(
        &self,
        tally: &mut ValidationTally,
        query: impl FnOnce(&dyn VerdictReader) -> Result<CacheLookup<V>, talkbank_cache::CacheError>,
    ) -> Option<V> {
        let reader: &dyn VerdictReader = match self.access {
            CacheAccess::ReadOnly(reader) => reader,
            CacheAccess::ReadWrite(cache) => cache,
        };
        match query(reader) {
            Ok(CacheLookup::Hit(outcome)) => Some(outcome),
            Ok(CacheLookup::Miss) => None,
            Err(error) => {
                tracing::warn!(file = ?self.stored.path(), %error, "Cache read failed; validating without it");
                tally.record_cache_error();
                None
            }
        }
    }
}

/// The write capability for one admitted transcript and coverage.
pub(super) struct CacheWriter<'a> {
    binding: &'a CacheBinding<'a>,
    store: &'a dyn ValidationCache,
}

impl<'a> CacheWriter<'a> {
    /// Hold the validation fact until the worker can commit it.
    pub(super) fn validated(self, outcome: CacheOutcome) -> CachePublication<'a> {
        CachePublication {
            writer: self,
            outcome,
        }
    }

    fn write_roundtrip(self, outcome: RoundtripOutcome, tally: &mut ValidationTally) {
        let binding = self.binding;
        let written = self.store.set_roundtrip(
            binding.stored.resolved(),
            &binding.hash,
            binding.alignment,
            outcome,
        );
        self.observe_write(written, tally);
    }

    fn observe_write(
        &self,
        written: Result<(), talkbank_cache::CacheError>,
        tally: &mut ValidationTally,
    ) {
        if let Err(error) = written {
            tracing::warn!(file = ?self.binding.stored.path(), %error, "Cache write failed");
            tally.record_cache_error();
        }
    }
}

/// The complete validation verdict tied to its writable cache destination.
pub(super) struct CachePublication<'a> {
    writer: CacheWriter<'a>,
    outcome: CacheOutcome,
}

impl CachePublication<'_> {
    pub(super) fn publish(self, tally: &mut ValidationTally) {
        let binding = self.writer.binding;
        let written = self.writer.store.set(
            binding.stored.resolved(),
            &binding.hash,
            binding.alignment,
            self.outcome,
        );
        self.writer.observe_write(written, tally);
    }
}

/// A cache verdict fully determines this file's status or leaves a fresh check.
pub(super) enum Served<'a> {
    Hit(FileStatus),
    Validate(RoundtripLookup<'a>),
}

/// What the worker knows about a cached roundtrip before checking the file.
pub(super) enum RoundtripLookup<'a> {
    /// The run has no cache.
    Uncached,
    /// A cache may have a roundtrip verdict, even without a clean validation hit.
    Pending(&'a CacheBinding<'a>),
    /// The cache was already checked for a roundtrip and had no verdict.
    Missed(&'a CacheBinding<'a>),
}

impl<'a> RoundtripLookup<'a> {
    /// Move from a possible read to its result. A miss carries the binding
    /// forward for the eventual write, with no path to query again.
    pub(super) fn resolve(self, tally: &mut ValidationTally) -> RoundtripResolution<'a> {
        match self {
            Self::Uncached => RoundtripResolution::Run(PendingRoundtrip { writer: None }),
            Self::Pending(binding) => match binding.roundtrip(tally) {
                Some(verdict) => RoundtripResolution::Cached(verdict),
                None => RoundtripResolution::Run(PendingRoundtrip {
                    writer: binding.writer(),
                }),
            },
            Self::Missed(binding) => RoundtripResolution::Run(PendingRoundtrip {
                writer: binding.writer(),
            }),
        }
    }

    pub(super) fn fresh_use(&self) -> CacheUse {
        match self {
            Self::Uncached => CacheUse::NotConsulted,
            Self::Pending(_) | Self::Missed(_) => CacheUse::Miss,
        }
    }
}

/// The final cache observation before serialization and reparsing.
pub(super) enum RoundtripResolution<'a> {
    Cached(RoundtripOutcome),
    Run(PendingRoundtrip<'a>),
}

/// A completed lookup leaves a real roundtrip still to do, with a write
/// destination only when the original binding could write.
pub(super) struct PendingRoundtrip<'a> {
    writer: Option<CacheWriter<'a>>,
}

impl PendingRoundtrip<'_> {
    /// Publish only a completed roundtrip verdict. An adapter fault never
    /// reaches this transition.
    pub(super) fn record(self, outcome: RoundtripOutcome, tally: &mut ValidationTally) {
        if let Some(writer) = self.writer {
            writer.write_roundtrip(outcome, tally);
        }
    }
}

/// The status a cached roundtrip verdict gives a valid file with these
/// warnings. One place for both routes to a cached roundtrip: a
/// cached-valid file (no warnings), and a freshly validated one.
pub(super) fn cached_roundtrip_status(
    roundtrip: RoundtripOutcome,
    warnings: Option<FileDiagnostics>,
) -> FileStatus {
    match roundtrip {
        RoundtripOutcome::Passed => FileStatus::Valid {
            roundtrip: RoundtripVerdict::Passed,
            warnings,
        },
        RoundtripOutcome::Failed => FileStatus::RoundtripFailed {
            reason: "Roundtrip failed (cached)".to_owned(),
            diff: None,
            warnings,
        },
    }
}
