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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemExteriorPlacement {
    /// Selected donor coordinate, translated to original parents by the caller.
    pub donor: DonorIdx,
    /// Exact, case-sensitive reference gem label.
    pub label: String,
    /// Observed hull of every utterance inside the reference gem.
    pub reference_interval: std::ops::RangeInclusive<u64>,
    /// Unmodified selected donor interval.
    pub donor_interval: std::ops::RangeInclusive<u64>,
    /// Strict interval relation used for placement.
    pub exterior: GemExterior,
}

#[derive(Clone)]
pub(super) struct TimedGem {
    label: String,
    start: u64,
    end: u64,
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
        let mut extent: Option<(u64, u64)> = None;
        for line in &reference.lines()[opening + 1..closing] {
            match line {
                Line::Unreadable(_) | Line::Record(_) => return Err(MergeError::UnreadableLine),
                Line::Utterance(row) => {
                    let Some(bullet) = row
                        .main
                        .content
                        .bullet
                        .as_ref()
                        .and_then(talkbank_model::BulletState::as_parsed)
                    else {
                        return Err(MergeError::InvalidGemExterior);
                    };
                    let (start, end) = (bullet.timing.start_ms, bullet.timing.end_ms);
                    if start > end {
                        return Err(MergeError::InvalidGemExterior);
                    }
                    extent = Some(match extent {
                        None => (start, end),
                        Some((before, after)) => (before.min(start), after.max(end)),
                    });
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
        let Some((start, end)) = extent else {
            return Err(MergeError::InvalidGemExterior);
        };
        Ok(Self {
            label: label.into(),
            start,
            end,
        })
    }

    fn classify(&self, timing: MediaTiming) -> Option<GemExterior> {
        if timing.start_ms > timing.end_ms {
            return None;
        }
        if timing.end_ms < self.start {
            Some(GemExterior::Before)
        } else if timing.start_ms > self.end {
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
            reference_interval: self.start..=self.end,
            donor_interval: timing.start_ms..=timing.end_ms,
            exterior,
        })
    }
}
