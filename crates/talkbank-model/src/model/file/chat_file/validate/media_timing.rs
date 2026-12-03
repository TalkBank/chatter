//! Observe the timing surface once and settle the file's media requirements.

use crate::model::{
    Bullet, BulletState, KnownMediaStatus, KnownMediaType, MediaHeader, MediaStatus, MediaType,
    RecordedWorTiming, Utterance, WorTimingEvidence,
};
use crate::{
    DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, Header, Location, ParseError, Span,
};
use std::ops::ControlFlow;

use super::super::{RecordedTranscriptTiming, TranscriptTimingEvidence};
use super::ChatFile;
use super::media_name::{MediaNameSite, check_media_filename_match};

/// A finished search without main-tier timing distinguishes absence from a
/// rejected timing token. Both can use a fallback word interval.
#[derive(Default)]
enum MainTimingGap {
    #[default]
    Absent,
    Rejected,
}

impl MainTimingGap {
    const fn observe_bullet<'file>(&mut self, state: &'file BulletState) -> Option<&'file Bullet> {
        match state {
            BulletState::Parsed(bullet) => Some(bullet),
            BulletState::Unparsed { .. } => {
                *self = Self::Rejected;
                None
            }
        }
    }

    /// The turn's first parsed media bullet in document order (internal
    /// bullets, then the terminal one), noting a rejected one passed on the
    /// way.
    fn observe_turn<'file>(&mut self, utterance: &'file Utterance) -> Option<&'file Bullet> {
        let first = utterance.main.content.try_for_each_media_bullet(|bullet| {
            match self.observe_bullet(bullet.state()) {
                Some(parsed) => ControlFlow::Break(parsed),
                None => ControlFlow::Continue(()),
            }
        });
        match first {
            ControlFlow::Break(bullet) => Some(bullet),
            ControlFlow::Continue(()) => None,
        }
    }
}

enum TimingSurface<'file> {
    Main(&'file Bullet),
    Word(RecordedWorTiming<'file>),
}

impl<'file> TimingSurface<'file> {
    const fn bullet(&self) -> &'file Bullet {
        match self {
            Self::Main(bullet) => bullet,
            Self::Word(timing) => timing.bullet(),
        }
    }
}

enum TranscriptTiming<'file> {
    Absent,
    RejectedMain,
    Recorded(TimingSurface<'file>),
}

/// Main timing can supersede a retained word interval until the first
/// parsed main bullet is observed.
#[derive(Default)]
struct TimingSearch<'file> {
    main_gap: MainTimingGap,
    first_word: Option<RecordedWorTiming<'file>>,
}

impl<'file> TimingSearch<'file> {
    fn observe(&mut self, utterance: &'file Utterance) -> Option<&'file Bullet> {
        if let Some(bullet) = self.main_gap.observe_turn(utterance) {
            return Some(bullet);
        }
        // A word bullet remains evidence even when inferred word
        // correspondence has drifted.
        if self.first_word.is_none()
            && let Some(tier) = utterance.wor_tier()
            && let WorTimingEvidence::Recorded(timing) = tier.timing_evidence()
        {
            self.first_word = Some(timing);
        }
        None
    }

    const fn finish(self) -> TranscriptTiming<'file> {
        match (self.main_gap, self.first_word) {
            (MainTimingGap::Absent | MainTimingGap::Rejected, Some(word)) => {
                TranscriptTiming::Recorded(TimingSurface::Word(word))
            }
            (MainTimingGap::Absent, None) => TranscriptTiming::Absent,
            (MainTimingGap::Rejected, None) => TranscriptTiming::RejectedMain,
        }
    }
}

impl ChatFile {
    /// Observe timing presence for this immutable model. The retained bullet
    /// witnesses a written timing surface. Interval validity and publication
    /// require their own admission.
    #[must_use]
    pub fn timing_evidence(&self) -> TranscriptTimingEvidence<'_> {
        let mut search = TimingSearch::default();
        let timing = self
            .utterances()
            .find_map(|utterance| search.observe(utterance))
            .map_or_else(
                || search.finish(),
                |main| TranscriptTiming::Recorded(TimingSurface::Main(main)),
            );
        match timing {
            TranscriptTiming::Recorded(surface) => {
                TranscriptTimingEvidence::Recorded(RecordedTranscriptTiming {
                    bullet: surface.bullet(),
                })
            }
            TranscriptTiming::Absent | TranscriptTiming::RejectedMain => {
                TranscriptTimingEvidence::Absent
            }
        }
    }
}

/// The first actual `@Media` supplies the filename. Each linkage obligation
/// retains its first issuer, even when duplicate declarations invalidate the file.
#[derive(Default)]
pub(super) struct MediaHeaders<'file>(Option<DeclaredMedia<'file>>);

struct DeclaredMedia<'file> {
    first: MediaNameSite<'file>,
    expected: Option<Location>,
    unlinked: Option<Location>,
}

impl<'file> MediaHeaders<'file> {
    pub(super) fn observe(&mut self, header: &'file Header, location: Location) {
        if let Header::Media(media) = header {
            let declarations = self.0.get_or_insert_with(|| DeclaredMedia {
                first: MediaNameSite::new(media, location),
                expected: None,
                unlinked: None,
            });
            declarations.observe_linkage(media, location);
        }
    }

    pub(super) fn check_filename(&self, stem: &str, errors: &impl ErrorSink) {
        if let Some(media) = &self.0 {
            check_media_filename_match(&media.first, stem, errors);
        }
    }
}

impl DeclaredMedia<'_> {
    fn observe_linkage(&mut self, media: &MediaHeader, location: Location) {
        match (&media.media_type, &media.status) {
            (MediaType::Known(KnownMediaType::Audio | KnownMediaType::Video), None) => {
                self.expected.get_or_insert(location);
            }
            (_, Some(MediaStatus::Known(KnownMediaStatus::Unlinked))) => {
                self.unlinked.get_or_insert(location);
            }
            (MediaType::Unsupported(_), None)
            | (
                _,
                Some(
                    MediaStatus::Known(KnownMediaStatus::Missing | KnownMediaStatus::Notrans)
                    | MediaStatus::Unsupported(_),
                ),
            ) => {}
        }
    }
}

/// One set of mutually exclusive media outcomes. E544 can become a
/// regeneration or merge obligation. E752 is always reported. E552 (an
/// `unlinked` declaration over timing) is reported by every phase except a
/// merge deferral, which keeps it as a pending linkage, as it keeps an
/// untimed `unlinked` declaration: in both, the merged draft's timing
/// decides the linkage, and the draft's complete validation refuses it if
/// it is left unsettled. An untimed `unlinked` declaration is consistent.
enum MediaTimingDisposition<'file> {
    Consistent,
    /// A linked declaration with no timing evidence: E544's condition.
    UntimedDeclaration(Location),
    /// An `unlinked` declaration with no timing evidence: consistent as it
    /// stands; a successor's timing decides its linkage.
    UntimedUnlinked(Location),
    Contradiction(TimingConflict<'file>),
}

enum TimingConflict<'file> {
    NoDeclaration(TimingSurface<'file>),
    DeclaredUnlinked {
        location: Location,
        surface: TimingSurface<'file>,
    },
}

impl TimingConflict<'_> {
    fn diagnostic(&self) -> ParseError {
        match self {
            Self::NoDeclaration(surface) => media_diagnostic(
                ErrorCode::TimingWithoutMedia,
                surface.bullet().location,
                "transcript has timing bullets but no @Media header declares the media they index; add an @Media header (or remove the timing bullets)",
            ),
            Self::DeclaredUnlinked { location, surface } => unlinked_timing(*location, surface),
        }
    }
}

/// Only these declaration states need a transcript timing observation.
#[derive(Clone, Copy)]
enum RequiredTiming {
    Undeclared,
    Linked(Location),
    Unlinked {
        location: Location,
        linked: Option<Location>,
    },
}

impl RequiredTiming {
    const fn evaluate(self, timing: TranscriptTiming<'_>) -> MediaTimingDisposition<'_> {
        use MediaTimingDisposition::{
            Consistent, Contradiction, UntimedDeclaration, UntimedUnlinked,
        };
        match (self, timing) {
            (Self::Undeclared, TranscriptTiming::Recorded(surface)) => {
                Contradiction(TimingConflict::NoDeclaration(surface))
            }
            (Self::Unlinked { location, .. }, TranscriptTiming::Recorded(surface)) => {
                Contradiction(TimingConflict::DeclaredUnlinked { location, surface })
            }
            (
                Self::Linked(location)
                | Self::Unlinked {
                    linked: Some(location),
                    ..
                },
                TranscriptTiming::Absent,
            ) => UntimedDeclaration(location),
            (
                Self::Unlinked {
                    location,
                    linked: None,
                },
                TranscriptTiming::Absent,
            ) => UntimedUnlinked(location),
            (
                Self::Linked(_) | Self::Unlinked { .. } | Self::Undeclared,
                TranscriptTiming::RejectedMain,
            )
            | (Self::Linked(_), TranscriptTiming::Recorded(_))
            | (Self::Undeclared, TranscriptTiming::Absent) => Consistent,
        }
    }
}

/// Admit the relevant declaration before observing turns. Once main
/// timing settles it, further turns cannot change the disposition.
pub(super) struct MediaTimingScan<'file>(MediaTimingState<'file>);

enum MediaTimingState<'file> {
    Searching {
        requirement: RequiredTiming,
        search: TimingSearch<'file>,
    },
    Decided(MediaTimingDisposition<'file>),
}

impl<'file> MediaHeaders<'file> {
    pub(super) fn timing_scan(&self) -> MediaTimingScan<'file> {
        let requirement = match self.0.as_ref() {
            None => RequiredTiming::Undeclared,
            Some(DeclaredMedia {
                unlinked: Some(location),
                expected,
                ..
            }) => RequiredTiming::Unlinked {
                location: *location,
                linked: *expected,
            },
            Some(DeclaredMedia {
                unlinked: None,
                expected: Some(location),
                ..
            }) => RequiredTiming::Linked(*location),
            Some(DeclaredMedia {
                unlinked: None,
                expected: None,
                ..
            }) => {
                return MediaTimingScan(MediaTimingState::Decided(
                    MediaTimingDisposition::Consistent,
                ));
            }
        };
        MediaTimingScan(MediaTimingState::Searching {
            requirement,
            search: TimingSearch::default(),
        })
    }
}

impl<'file> MediaTimingScan<'file> {
    pub(super) fn observe(&mut self, utterance: &'file Utterance) {
        if let MediaTimingState::Searching {
            requirement,
            search,
        } = &mut self.0
            && let Some(main) = search.observe(utterance)
        {
            self.0 = MediaTimingState::Decided(
                requirement.evaluate(TranscriptTiming::Recorded(TimingSurface::Main(main))),
            );
        }
    }

    /// The settled linkage: the scan's decision, or the end of the search
    /// when no main-tier bullet decided it.
    pub(super) fn finish(self) -> MediaLinkage<'file> {
        MediaLinkage(match self.0 {
            MediaTimingState::Decided(disposition) => disposition,
            MediaTimingState::Searching {
                requirement,
                search,
            } => requirement.evaluate(search.finish()),
        })
    }
}

/// The file's settled media linkage disposition, for a validation phase to
/// settle. Opaque: the phase reads only what
/// [`MediaLinkage::untimed_declaration`] or [`MediaLinkage::deferred_media`]
/// hands it.
pub(super) struct MediaLinkage<'file>(MediaTimingDisposition<'file>);

impl MediaLinkage<'_> {
    /// Report a contradiction (E552, E752), which every complete or
    /// regenerating phase reports, and hand back the untimed linked
    /// declaration (E544's condition) for the phase to settle. An untimed
    /// `unlinked` declaration is consistent here.
    pub(super) fn untimed_declaration(self, errors: &impl ErrorSink) -> Option<Location> {
        match self.0 {
            MediaTimingDisposition::UntimedDeclaration(location) => Some(location),
            MediaTimingDisposition::Consistent | MediaTimingDisposition::UntimedUnlinked(_) => None,
            MediaTimingDisposition::Contradiction(conflict) => {
                errors.report(conflict.diagnostic());
                None
            }
        }
    }

    /// The merge deferral's reading: hand back the declaration it leaves to
    /// its successor, and report only a contradiction no successor can
    /// settle (E752, timing with no `@Media` at all).
    ///
    /// - A linked declaration with no timing (E544's condition) is
    ///   [`DeferredMedia::UntimedLinked`](crate::validation::DeferredMedia::UntimedLinked).
    /// - An `unlinked` declaration is
    ///   [`DeferredMedia::LinkagePending`](crate::validation::DeferredMedia::LinkagePending)
    ///   whether or not this input is timed: an untimed one is consistent
    ///   now, and a timed one (E552 on its own) is a merge input whose
    ///   declaration describes its source, not timing the merge tool placed
    ///   on it. Either way the merged draft's timing decides the linkage,
    ///   and an unsettled draft is refused.
    ///
    /// The outcomes are exclusive, so at most one of these happens.
    pub(super) fn deferred_media(
        self,
        errors: &impl ErrorSink,
    ) -> Option<crate::validation::DeferredMedia> {
        use crate::validation::DeferredMedia;
        match self.0 {
            MediaTimingDisposition::Consistent => None,
            MediaTimingDisposition::UntimedDeclaration(location) => {
                Some(DeferredMedia::untimed_linked(location))
            }
            MediaTimingDisposition::UntimedUnlinked(location)
            | MediaTimingDisposition::Contradiction(TimingConflict::DeclaredUnlinked {
                location,
                ..
            }) => Some(DeferredMedia::linkage_pending(location)),
            MediaTimingDisposition::Contradiction(conflict @ TimingConflict::NoDeclaration(_)) => {
                errors.report(conflict.diagnostic());
                None
            }
        }
    }
}

fn unlinked_timing(location: Location, surface: &TimingSurface<'_>) -> ParseError {
    let message = match surface {
        TimingSurface::Main(_) => {
            "@Media header declares `unlinked`, but the transcript has timing bullets; remove `unlinked` from the @Media header (the media is in fact linked)"
        }
        TimingSurface::Word(_) => {
            "@Media header declares `unlinked`, but the %wor tier carries word-level timing bullets \
             (not visible in normal display); either the transcript is in fact aligned to the media \
             (remove `unlinked` from the @Media header) or the %wor tier is stale and should be removed"
        }
    };
    media_diagnostic(ErrorCode::MediaUnlinkedWithTiming, location, message)
}

pub(super) fn report_missing_media_timing(location: Location, errors: &impl ErrorSink) {
    errors.report(media_diagnostic(
        ErrorCode::MediaLinkageWithoutTiming,
        location,
        "@Media header declares linkage but transcript has no timing evidence (no main-tier bullets, no %wor timing); add `, unlinked` / `, missing` / `, notrans` status, or add timing bullets",
    ));
}

fn media_diagnostic(code: ErrorCode, location: Location, message: &str) -> ParseError {
    ParseError::new(
        code,
        DiagnosticLocation::from(location.start_point()),
        ErrorContext::new("", Span::new(0, 0), "media_linkage"),
        message,
    )
}
