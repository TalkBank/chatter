//! The `%mod` and `%pho` tiers of an utterance, typed by which they are.
//!
//! `%mod` and `%pho` share one body type ([`PhoTier`]); only the enclosing
//! [`DependentTier`] variant says which a tier is. This module is the one
//! place that reads the variant and attaches the answer to the borrow as a
//! type ([`ModSource`](super::ModSource) or [`PhoSource`](super::PhoSource)),
//! so everything computed from the tier (an alignment's index space, a
//! diagnostic's code, an item lookup) follows from the type and cannot be
//! crossed with the other tier's.
//!
//! It also owns the one definition of "the source tier" of an utterance:
//! [`DependentTier::phonology_source`] classifies one tier, and
//! `Utterance::phonology_source` takes the first tier of the kind, parsed or
//! retained as text. The convenience accessors (`Utterance::mod_tier`,
//! `Utterance::pho_tier`), the main-tier alignments and the Phon companion
//! admission all read that one definition.

use std::fmt;
use std::marker::PhantomData;

use super::identity::PhonSource;
use crate::Location;
use crate::model::dependent_tier::DependentTier;
use crate::model::{PhoItem, PhoTier, PhoTierType};

/// A parsed `%mod` or `%pho` tier, borrowed, with its identity as the type
/// parameter `S`.
///
/// There is no constructor from a bare [`PhoTier`], which does not know
/// which tier it is: a value comes from the enclosing [`DependentTier`]
/// variant ([`Self::in_tier`]) or from an utterance
/// (`Utterance::phonology_tier`).
pub struct PhonologyTierRef<'a, S: PhonSource> {
    body: &'a PhoTier,
    source: PhantomData<fn() -> S>,
}

// Manual impls: a derive would demand `S: Clone`, and `S` is only a tag.
impl<S: PhonSource> Clone for PhonologyTierRef<'_, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S: PhonSource> Copy for PhonologyTierRef<'_, S> {}

impl<S: PhonSource> fmt::Debug for PhonologyTierRef<'_, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PhonologyTierRef")
            .field("kind", &S::TIER)
            .field("body", self.body)
            .finish()
    }
}

impl<'a, S: PhonSource> PhonologyTierRef<'a, S> {
    /// `tier` as the parsed `S` tier, when its variant says it is one.
    #[must_use]
    pub fn in_tier(tier: &'a DependentTier) -> Option<Self> {
        tier.phonology_source::<S>()?.parsed()
    }

    /// Which of the two tiers this is, as a value.
    #[must_use]
    pub const fn kind(self) -> PhoTierType {
        S::TIER
    }

    /// The tier body. Borrowing never clones its items.
    #[must_use]
    pub const fn body(self) -> &'a PhoTier {
        self.body
    }

    /// The item at a position in this tier's own index space. `None` when
    /// the position is past the end.
    pub fn item(self, index: S::Index) -> Option<&'a PhoItem> {
        self.body.items.get(index.into())
    }
}

/// A `%mod` or `%pho` tier as an utterance holds it: parsed into items, or
/// retained as unparsed source text. Either way the tier is present.
pub struct SourceTier<'a, S: PhonSource>(SourceTierState<'a, S>);

enum SourceTierState<'a, S: PhonSource> {
    /// The tier parsed into items.
    Parsed(PhonologyTierRef<'a, S>),
    /// The tier is retained as unparsed source text at this location. It is
    /// present, and it has no items to read.
    Unparsed(Location),
}

impl<'a, S: PhonSource> SourceTier<'a, S> {
    /// The tier's items, when it parsed. `None` for a tier retained as text.
    #[must_use]
    pub const fn parsed(self) -> Option<PhonologyTierRef<'a, S>> {
        self.parsed_ref()
    }

    pub(crate) const fn parsed_ref(&self) -> Option<PhonologyTierRef<'a, S>> {
        match self.0 {
            SourceTierState::Parsed(tier) => Some(tier),
            SourceTierState::Unparsed(_) => None,
        }
    }

    /// Where the tier is, parsed or not.
    #[must_use]
    pub const fn location(&self) -> Location {
        match &self.0 {
            SourceTierState::Parsed(tier) => tier.body.location,
            SourceTierState::Unparsed(location) => *location,
        }
    }
}

impl DependentTier {
    /// This tier as the `S` source (`%mod` or `%pho`), parsed or retained
    /// as text. `None` for every other tier, the other source included.
    ///
    /// The one place a `DependentTier` variant is read as a `%mod` or `%pho`
    /// tier. The match is exhaustive, so a new variant has to say here
    /// whether it is one.
    #[must_use]
    pub fn phonology_source<S: PhonSource>(&self) -> Option<SourceTier<'_, S>> {
        let (tier, body): (PhoTierType, Result<&PhoTier, Location>) = match self {
            Self::Mod(body) => (PhoTierType::Mod, Ok(body)),
            Self::UnparsedMod(raw) => (PhoTierType::Mod, Err(raw.location())),
            Self::Pho(body) => (PhoTierType::Pho, Ok(body)),
            Self::UnparsedPho(raw) => (PhoTierType::Pho, Err(raw.location())),
            Self::Mor(_)
            | Self::UnparsedMor(_)
            | Self::UnparsedGra(_)
            | Self::UnparsedSin(_)
            | Self::UnparsedWor(_)
            | Self::UnparsedPhoaln(_)
            | Self::UnparsedModsyl(_)
            | Self::UnparsedPhosyl(_)
            | Self::UnparsedPhoint(_)
            | Self::UnreadableText(_)
            | Self::Gra(_)
            | Self::Sin(_)
            | Self::Act(_)
            | Self::Cod(_)
            | Self::Add(_)
            | Self::Com(_)
            | Self::Exp(_)
            | Self::Gpx(_)
            | Self::Int(_)
            | Self::Sit(_)
            | Self::Spa(_)
            | Self::Alt(_)
            | Self::Coh(_)
            | Self::Def(_)
            | Self::Eng(_)
            | Self::Err(_)
            | Self::Fac(_)
            | Self::Flo(_)
            | Self::Modsyl(_)
            | Self::Phosyl(_)
            | Self::Phoaln(_)
            | Self::Phoint(_)
            | Self::Gls(_)
            | Self::Ort(_)
            | Self::Par(_)
            | Self::Tim(_)
            | Self::Wor(_)
            | Self::UserDefined(_)
            | Self::Unsupported(_) => return None,
        };
        // The tag is chosen here and nowhere else: the variant's identity
        // has to be the one `S` names.
        (tier == S::TIER).then_some(SourceTier(match body {
            Ok(body) => SourceTierState::Parsed(PhonologyTierRef {
                body,
                source: PhantomData,
            }),
            Err(location) => SourceTierState::Unparsed(location),
        }))
    }
}
