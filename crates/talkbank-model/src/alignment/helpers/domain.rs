//! Domain selector for alignment counting and matching helpers.
//!
//! Each dependent tier applies slightly different alignment eligibility rules
//! over the same main-tier content. This enum makes those policy branches
//! explicit so helper APIs can stay deterministic and auditable.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Sign_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Timing_Tier>

/// The tiers aligned by POSITION against main-tier units: `%mor`, `%pho`
/// and `%sin`. This is the domain a count or an extraction takes.
///
/// `%wor` is deliberately not a value. Its correspondence with the main tier
/// is [`WorMainTierProjection`]'s, which answers the count through
/// `bind_timing` and the words through `corroborate_wor_timing`; a count or
/// an extraction that could be asked a `%wor` question would answer it with
/// a second walk, and on 2026-09-08 two such arms and one downstream walker
/// were found agreeing with the projection only by test. One such walk is
/// still open: `helpers::overlap` measures overlap-marker positions on the
/// `%wor` scale with its own traversal, and is the next closure. Converting
/// to [`TierDomain`] is how a positional domain reaches the descent and
/// membership rules, which serve every tier.
///
/// [`WorMainTierProjection`]: crate::alignment::WorMainTierProjection
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PositionalDomain {
    /// Morphological analysis alignment (`%mor`).
    Mor,
    /// Phonological alignment (`%pho`).
    Pho,
    /// Sign/speech-act alignment (`%sin`).
    Sin,
}

/// The failed conversion below: the domain was `%wor` or speech, the two
/// domains that are not positional (`%wor` has its own projection; speech
/// matching aligns with no dependent tier at all). A unit, because no caller
/// acts differently on which of the two it was.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NotPositional;

impl TryFrom<TierDomain> for PositionalDomain {
    type Error = NotPositional;

    /// `%wor` and speech are the domains a count cannot be asked about; see
    /// the type doc for who owns `%wor`.
    fn try_from(domain: TierDomain) -> Result<Self, NotPositional> {
        match domain {
            TierDomain::Mor => Ok(Self::Mor),
            TierDomain::Pho => Ok(Self::Pho),
            TierDomain::Sin => Ok(Self::Sin),
            TierDomain::Wor | TierDomain::Speech => Err(NotPositional),
        }
    }
}

impl From<PositionalDomain> for TierDomain {
    fn from(domain: PositionalDomain) -> Self {
        match domain {
            PositionalDomain::Mor => Self::Mor,
            PositionalDomain::Pho => Self::Pho,
            PositionalDomain::Sin => Self::Sin,
        }
    }
}

/// The tier whose eligibility rules a walk, a descent verdict or a word
/// membership question is asked under.
///
/// The same utterance content can produce different alignment-unit counts for
/// different tiers. For example, `%pho` may count pauses that `%mor` skips.
/// Counting and extraction take [`PositionalDomain`], which has no `%wor`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TierDomain {
    /// Morphological analysis alignment (`%mor`).
    ///
    /// Uses morpheme-oriented counting rules and skips content that has no
    /// morphological interpretation (for example, retraced material).
    Mor,
    /// Phonological alignment (`%pho`).
    ///
    /// Uses pronunciation-oriented counting rules, which are intentionally more
    /// permissive for produced speech content.
    Pho,
    /// Sign/speech-act alignment (`%sin`).
    ///
    /// Follows `%sin` grouping semantics while still mapping back to the same
    /// main-tier index domain used by other aligners.
    Sin,
    /// Word-timing membership (`%wor`).
    ///
    /// Primarily follows `%pho`-like word counting but keeps `%wor`-specific
    /// exclusions (such as timestamp-shaped tokens). Reached by the walks,
    /// the descent rule and the membership rule; the tier's count and
    /// pairing are
    /// [`WorMainTierProjection`](crate::alignment::WorMainTierProjection)'s,
    /// and `helpers::overlap` still measures marker positions on this scale
    /// with a traversal of its own (recorded as the next closure).
    Wor,
    /// What was said, for matching a transcript's words against words from
    /// outside CHAT (a recognizer's transcript of the same recording).
    ///
    /// Not a dependent tier: no tier aligns with it, so it is not
    /// positional. It enters every container and excludes nothing by
    /// annotation, because retraced, reformulated and `[e]` material was
    /// produced; an omitted word was not said, so it is not taken. The
    /// selection that reads it is
    /// [`SpokenWords`](crate::model::SpokenWords).
    Speech,
}
