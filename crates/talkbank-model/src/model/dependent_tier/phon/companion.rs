//! A Phon companion tier of an utterance, typed by its relation.
//!
//! The counterpart of `source_tier.rs` for the four companion tiers. A
//! companion is held by one of two [`DependentTier`](super::super::DependentTier)
//! variants: the parsed tier, or the recovery variant that keeps a refused
//! line. [`PhonCompanion`] is a borrow of either, with the relation as its
//! type parameter, so everything read from it (the tier's body, its sources,
//! its diagnostic codes, the slot its outcome is recorded in) follows from
//! the type.
//!
//! It also owns the one definition of "the companion tier" of an utterance:
//! `Utterance::phon_companion` takes the FIRST tier of the kind, parsed or
//! refused. The convenience accessors (`Utterance::modsyl_tier` and the
//! rest), the alignment units, the Phon admission's recorded outcomes and
//! the language server all read that one definition, so they cannot name
//! different tiers.

use std::fmt;

use super::identity::PhonRelation;
use super::refused::RefusedPhonTier;
use super::{
    PhoalnTier, PhointGroup, PhointTier, PhonTierBody, SylTier, SylWordText, WordAlignment,
};
use crate::Location;

mod sealed {
    /// The three parsed companion tier types are a closed set owned here.
    pub trait Sealed {}
}

/// A parsed Phon companion tier, as far as its relation needs to know it:
/// what its body holds, and where it is.
///
/// Sealed: [`SylTier`], [`PhoalnTier`] and [`PhointTier`] are the only
/// implementations.
pub trait PhonCompanionTier: sealed::Sealed + Sized {
    /// One word or group of the body.
    type Item;

    /// Build the tier from its location and its body.
    fn from_body(location: Location, body: PhonTierBody<Self::Item>) -> Self;

    /// What the tier declares.
    fn body(&self) -> &PhonTierBody<Self::Item>;

    /// Where the tier is.
    fn location(&self) -> Location;
}

impl<R: super::SyllabifiedRelation> sealed::Sealed for SylTier<R> {}
impl sealed::Sealed for PhoalnTier {}
impl sealed::Sealed for PhointTier {}

impl<R: super::SyllabifiedRelation> PhonCompanionTier for SylTier<R> {
    type Item = SylWordText;

    fn from_body(location: Location, body: PhonTierBody<SylWordText>) -> Self {
        Self::new(location, body)
    }

    fn body(&self) -> &PhonTierBody<SylWordText> {
        &self.words
    }

    fn location(&self) -> Location {
        self.location
    }
}

impl PhonCompanionTier for PhoalnTier {
    type Item = WordAlignment;

    fn from_body(location: Location, body: PhonTierBody<WordAlignment>) -> Self {
        Self::new(location, body)
    }

    fn body(&self) -> &PhonTierBody<WordAlignment> {
        &self.words
    }

    fn location(&self) -> Location {
        self.location
    }
}

impl PhonCompanionTier for PhointTier {
    type Item = PhointGroup;

    fn from_body(location: Location, body: PhonTierBody<PhointGroup>) -> Self {
        Self::new(location, body)
    }

    fn body(&self) -> &PhonTierBody<PhointGroup> {
        &self.groups
    }

    fn location(&self) -> Location {
        self.location
    }
}

/// A companion tier of the relation `K` as an utterance holds it: parsed by
/// its section grammar, or refused and retained as its source line. Either
/// way the tier is present.
///
/// There is no public constructor: a value comes from
/// `DependentTier::phon_companion_role`, the one reading of a tier variant
/// as a companion, or from `Utterance::phon_companion`.
pub struct PhonCompanion<'a, K: PhonRelation>(Result<&'a K::Tier, &'a RefusedPhonTier<K>>);

// Manual impls: the companion is a reference, copyable whatever `K` is.
impl<K: PhonRelation> Clone for PhonCompanion<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: PhonRelation> Copy for PhonCompanion<'_, K> {}

impl<K: PhonRelation> fmt::Debug for PhonCompanion<'_, K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match self.0 {
            Ok(_) => "parsed",
            Err(_) => "refused",
        };
        formatter
            .debug_struct("PhonCompanion")
            .field("kind", &K::KIND)
            .field("state", &state)
            .finish()
    }
}

impl<'a, K: PhonRelation> PhonCompanion<'a, K> {
    /// A tier its section grammar parsed.
    pub(super) const fn of_parsed(tier: &'a K::Tier) -> Self {
        Self(Ok(tier))
    }

    /// A line retained as source, with the reason it was refused.
    pub(super) const fn of_refused(refused: &'a RefusedPhonTier<K>) -> Self {
        Self(Err(refused))
    }

    /// The parsed tier, or the refused line.
    pub const fn read(self) -> Result<&'a K::Tier, &'a RefusedPhonTier<K>> {
        self.0
    }

    /// The tier, when its section grammar parsed it. `None` for a refused
    /// line.
    #[must_use]
    pub fn parsed(self) -> Option<&'a K::Tier> {
        self.0.ok()
    }

    /// The refused line, when the tier did not parse.
    #[must_use]
    pub fn refused(self) -> Option<&'a RefusedPhonTier<K>> {
        self.0.err()
    }

    /// Where the tier is, parsed or not.
    #[must_use]
    pub fn location(self) -> Location {
        match self.0 {
            Ok(tier) => tier.location(),
            Err(refused) => refused.location(),
        }
    }
}

impl super::super::DependentTier {
    /// This tier as the companion tier of the relation `K`, parsed or
    /// refused. `None` for every other tier, the other companions included.
    #[must_use]
    pub fn phon_companion<K: PhonRelation>(&self) -> Option<PhonCompanion<'_, K>> {
        K::select(self.phon_companion_role())
    }
}
