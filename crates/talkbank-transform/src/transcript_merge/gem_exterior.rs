//! Opt-in ordering of speech strictly outside a fully timed reference gem.
use super::*;
use talkbank_model::model::MediaTiming;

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

#[derive(Clone)]
pub(super) struct TimedGem {
    label: String,
    /// The hull of every timed row inside the gem: an admitted interval.
    extent: MediaTiming,
}

impl TimedGem {
    pub(super) fn bind(reference: &ChatFile, label: &str) -> Result<Self, MergeError> {
        // A unique, explicitly paired gem is required. Nested markers are not
        // flattened, and an untimed row cannot disappear from the extent proof.
        let mut opening = None;
        let mut closing = None;
        for (index, line) in reference.lines().iter().enumerate() {
            let Line::Header(header) = line else {
                continue;
            };
            // Select the one marker slot this header fills; a second marker
            // with the same label is refused whichever side it is on.
            let slot = if let Header::BeginGem { label: Some(value) } = header.as_ref()
                && value.as_str() == label
            {
                &mut opening
            } else if let Header::EndGem { label: Some(value) } = header.as_ref()
                && value.as_str() == label
            {
                &mut closing
            } else {
                continue;
            };
            if slot.replace(index).is_some() {
                return Err(MergeError::InvalidGemExterior);
            }
        }
        let (Some(opening), Some(closing)) = (opening, closing) else {
            return Err(MergeError::InvalidGemExterior);
        };
        if opening >= closing {
            return Err(MergeError::InvalidGemExterior);
        }
        // The reference ordinal of the first row inside the gem, so a row whose
        // bullet does not admit is named in the reference's own utterance
        // space, as the merge's source walk names one.
        let mut ordinal = reference.lines()[..=opening]
            .iter()
            .filter(|line| matches!(line, Line::Utterance(_)))
            .count();
        let mut extent: Option<MediaTiming> = None;
        for line in &reference.lines()[opening + 1..closing] {
            match line {
                Line::Unreadable(_) | Line::Record(_) => return Err(MergeError::UnreadableLine),
                Line::Utterance(row) => {
                    let origin = ReferenceIdx(UtteranceIdx::new(ordinal));
                    ordinal += 1;
                    // Every row must be timed: an untimed row (no bullet, or
                    // one kept as rejected source) cannot be left out of the
                    // extent, so the gem is refused.
                    let Some(bullet) = row
                        .main
                        .content
                        .bullet
                        .as_ref()
                        .and_then(talkbank_model::BulletState::as_parsed)
                    else {
                        return Err(MergeError::InvalidGemExterior);
                    };
                    // A timed row's bullet admits for any valid reference
                    // (E362), so this refusal is unreachable for one; it is
                    // reported as the non-positive timing it is, never folded
                    // into "untimed".
                    let timing = bullet.timing.try_admit().map_err(|reason| {
                        MergeError::NonPositiveTiming {
                            origin: origin.into(),
                            reason,
                        }
                    })?;
                    extent = Some(extent.map_or(timing, |hull| hull.hull(timing)));
                }
                Line::Header(header)
                    if matches!(
                        header.as_ref(),
                        Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
                    ) =>
                {
                    return Err(MergeError::InvalidGemExterior);
                }
                Line::Header(_) => {}
            }
        }
        let Some(extent) = extent else {
            return Err(MergeError::InvalidGemExterior);
        };
        Ok(Self {
            label: label.into(),
            extent,
        })
    }

    /// The closed "strictly before or strictly after" rule: a donor interval
    /// is [`GemExterior::Before`] the gem when it ENDS before the gem's
    /// earliest start (`end < start`), [`GemExterior::After`] when it STARTS
    /// after the gem's latest end (`start > end`), and neither otherwise.
    ///
    /// Both comparisons are strict on closed endpoints, so a donor that
    /// touches the gem (`donor.end == gem.start`, or `donor.start ==
    /// gem.end`) is neither. This is deliberately not
    /// [`MediaTiming::overlaps`], which is half-open and would call touching
    /// intervals disjoint: placing a touching donor outside the gem would be
    /// a policy change, not a refactor.
    fn classify(&self, timing: MediaTiming) -> Option<GemExterior> {
        if timing.end_ms() < self.extent.start_ms() {
            Some(GemExterior::Before)
        } else if timing.start_ms() > self.extent.end_ms() {
            Some(GemExterior::After)
        } else {
            None
        }
    }

    /// The placement this policy decides for a donor utterance, timed by the
    /// `timing` admitted with it, meeting one of this gem's markers, when it
    /// decides one: a donor interval strictly
    /// before the gem precedes its `@Bg`, one strictly after follows its
    /// `@Eg`. Any other marker, label or interval decides nothing here.
    ///
    /// One answer carries both the direction ([`GemExteriorPlacement::exterior`])
    /// and its evidence, so the two cannot be computed apart and disagree.
    pub(super) fn place(
        &self,
        header: &Header,
        donor: DonorIdx,
        timing: MediaTiming,
    ) -> Option<GemExteriorPlacement> {
        let exterior = self.classify(timing)?;
        let marker = match (header, exterior) {
            (Header::BeginGem { label: Some(label) }, GemExterior::Before)
            | (Header::EndGem { label: Some(label) }, GemExterior::After) => label,
            _ => return None,
        };
        (marker.as_str() == self.label).then(|| GemExteriorPlacement {
            donor,
            label: self.label.clone(),
            reference_interval: self.extent,
            donor_interval: timing,
            exterior,
        })
    }
}
