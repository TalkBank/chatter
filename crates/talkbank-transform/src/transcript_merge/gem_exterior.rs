//! Opt-in ordering of speech strictly outside a fully timed reference gem.
use super::*;
use talkbank_model::ErrorFreeLine;
use talkbank_model::model::{HeaderLine, MediaTiming};
use talkbank_model::validation::DeferredTimingChatRef;

/// Which exterior of the reference gem contains a complete donor interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemExterior {
    /// The donor ends strictly before the gem's earliest speech.
    Before,
    /// The donor starts strictly after the gem's latest speech.
    After,
}

impl GemExterior {
    /// A stable name for this relation, for a caller that stores it.
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}

/// Source-derived placement evidence; not acoustic or lexical authority.
///
/// Made only by the gem policy when it places a donor utterance, so its
/// intervals are admitted ([`MediaTiming`], start before end) and its
/// [`Self::exterior`] is the relation the policy computed from exactly those
/// two intervals: no caller can build one whose direction contradicts its
/// evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemExteriorPlacement {
    donor: DonorIdx,
    label: String,
    reference_interval: MediaTiming,
    donor_interval: MediaTiming,
    exterior: GemExterior,
}

impl GemExteriorPlacement {
    /// Selected donor coordinate, translated to original parents by the caller.
    #[must_use]
    pub const fn donor(&self) -> DonorIdx {
        self.donor
    }

    /// Exact, case-sensitive reference gem label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Observed hull of every utterance inside the reference gem.
    #[must_use]
    pub const fn reference_interval(&self) -> MediaTiming {
        self.reference_interval
    }

    /// Unmodified selected donor interval.
    #[must_use]
    pub const fn donor_interval(&self) -> MediaTiming {
        self.donor_interval
    }

    /// Strict interval relation used for placement.
    #[must_use]
    pub const fn exterior(&self) -> GemExterior {
        self.exterior
    }
}

pub(super) struct TimedGem<'source> {
    label: &'source str,
    opening: &'source HeaderLine,
    closing: &'source HeaderLine,
    /// The hull of every timed row inside the gem: an admitted interval.
    extent: MediaTiming,
}

impl<'source> TimedGem<'source> {
    pub(super) fn bind(
        reference: DeferredTimingChatRef<'source>,
        label: &str,
    ) -> Result<Self, MergeError> {
        // A unique, explicitly paired gem is required. Nested markers are not
        // flattened, and an untimed row cannot disappear from the extent proof.
        let lines = reference.error_free_lines();
        let mut opening = None;
        let mut closing = None;
        let mut ordinal = 0;
        for (index, line) in lines.iter().enumerate() {
            let header = match line {
                ErrorFreeLine::Header(header) => header,
                ErrorFreeLine::Utterance(_) => {
                    ordinal += 1;
                    continue;
                }
            };
            // Select the one marker slot this header fills; a second marker
            // with the same label is refused whichever side it is on.
            let duplicate = if let Header::BeginGem { label: Some(value) } = header.as_ref()
                && value.as_str() == label
            {
                opening
                    .replace((index, ordinal, header, value.as_str()))
                    .is_some()
            } else if let Header::EndGem { label: Some(value) } = header.as_ref()
                && value.as_str() == label
            {
                closing.replace((index, header)).is_some()
            } else {
                continue;
            };
            if duplicate {
                return Err(MergeError::InvalidGemExterior);
            }
        }
        let (Some((start, first_utterance, opening, label)), Some((end, closing))) =
            (opening, closing)
        else {
            return Err(MergeError::InvalidGemExterior);
        };
        // The reference ordinal of the first row inside the gem, so a row whose
        // bullet does not admit is named in the reference's own utterance
        // space, as the merge's source walk names one.
        let interior = lines
            .get(start + 1..end)
            .ok_or(MergeError::InvalidGemExterior)?;
        let mut ordinal = first_utterance;
        let mut extent: Option<MediaTiming> = None;
        for line in interior.iter() {
            match line {
                ErrorFreeLine::Utterance(row) => {
                    let origin = ReferenceIdx::new(UtteranceIdx::new(ordinal));
                    ordinal += 1;
                    // A timed row's bullet admits for any valid reference
                    // (E362), so this refusal is unreachable for one; it is
                    // reported as the non-positive timing it is, never folded
                    // into "untimed".
                    let timing = row
                        .terminal_timing()
                        .map_err(|reason| MergeError::NonPositiveTiming {
                            origin: origin.into(),
                            reason,
                        })?
                        .ok_or(MergeError::InvalidGemExterior)?;
                    extent = Some(extent.map_or(timing, |hull| hull.hull(timing)));
                }
                ErrorFreeLine::Header(header)
                    if matches!(
                        header.as_ref(),
                        Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
                    ) =>
                {
                    return Err(MergeError::InvalidGemExterior);
                }
                ErrorFreeLine::Header(_) => {}
            }
        }
        let Some(extent) = extent else {
            return Err(MergeError::InvalidGemExterior);
        };
        Ok(Self {
            label,
            opening,
            closing,
            extent,
        })
    }

    /// Transfer the admitted role while visiting its line in the same reference.
    pub(super) fn marker_at(&self, reference_line: &HeaderLine) -> Option<GemMarker<'_>> {
        let exterior = if std::ptr::eq(reference_line, self.opening) {
            GemExterior::Before
        } else if std::ptr::eq(reference_line, self.closing) {
            GemExterior::After
        } else {
            return None;
        };
        Some(GemMarker {
            gem: self,
            exterior,
        })
    }
}

/// One specific bound reference boundary and the exterior it can establish.
#[derive(Clone, Copy)]
pub(super) struct GemMarker<'gem> {
    gem: &'gem TimedGem<'gem>,
    exterior: GemExterior,
}

impl GemMarker<'_> {
    /// Use the one comparison this boundary admits. Touching intervals
    /// provide no exterior evidence at either marker.
    pub(super) fn place(
        self,
        donor: DonorIdx,
        timing: MediaTiming,
    ) -> Option<GemExteriorPlacement> {
        let outside = match self.exterior {
            GemExterior::Before => timing.end_ms() < self.gem.extent.start_ms(),
            GemExterior::After => timing.start_ms() > self.gem.extent.end_ms(),
        };
        outside.then(|| GemExteriorPlacement {
            donor,
            label: self.gem.label.to_owned(),
            reference_interval: self.gem.extent,
            donor_interval: timing,
            exterior: self.exterior,
        })
    }
}
