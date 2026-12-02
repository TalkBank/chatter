#![deny(clippy::wildcard_enum_match_arm)]

//! Convenience accessors over `Utterance` dependent tiers.
//!
//! Accessors return the first matching tier of each type. This matches common
//! CHAT expectations (one instance per tier kind) while preserving full tier
//! order in `Utterance::dependent_tiers` for tooling that needs every entry.
//!
//! Three definitions own "the first tier", and every accessor is one of them:
//!
//! - `%mod` and `%pho` go through [`Utterance::phonology_source`]: the first
//!   tier of the kind, parsed or retained as text. A parsed duplicate after
//!   an unparsed first tier is not the tier (it is E401), so `mod_tier()`
//!   and the Phon companion admission cannot name different tiers.
//! - The four Phon companion tiers go through [`Utterance::phon_companion`]:
//!   the first tier of the kind, parsed or refused. A parsed duplicate
//!   after a refused first tier is not the tier either, so `modsyl_tier()`
//!   and the recorded `%modsyl` outcome cannot name different tiers.
//! - Every other accessor is a row of the table below
//!   (`first_tier_accessors!`): the first tier of one named variant. A
//!   variant with no row simply has no accessor here; that is not a wrong
//!   value, so nothing classifies the variants that lack one.
//!
//! Related CHAT sections:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::alignment::helpers::{MorAlignableWordCount, PositionalDomain, count_tier_positions};
use crate::alignment::{ModItemIndex, PhoItemIndex};
use crate::model::dependent_tier::{
    ActTier, AddTier, CodTier, ComTier, DependentTier, ExpTier, GpxTier, GraTier, IntTier,
    ModSource, ModsylRelation, MorTier, PhoSource, PhoTier, PhoalnRelation, PhoalnTier,
    PhointRelation, PhointTier, PhonCompanion, PhonRelation, PhonSource, PhonologyTierRef,
    PhosylRelation, SinTier, SitTier, SourceTier, SpaTier, SylTier, WorTier,
};
use crate::model::{Bullet, BulletState, MediaTiming, PhoItem, UtteranceContent};

/// The interval an utterance is timed by, together with which bullet supplied
/// it: the terminal slot, which has priority, or else the first internal
/// bullet.
///
/// [`Utterance::selected_media_bullet`] makes the borrowed form,
/// [`SelectedMediaBullet`]; [`SelectedMedia::map`] turns it into the owned
/// [`SelectedMediaTiming`] that speaker timing findings carry. The role is
/// kept because it decides which timelines the interval joins: every
/// selection joins its speaker's timeline, and only a terminal selection
/// joins the document-order timeline.
///
/// On the wire the role is the `bullet` tag beside the selected value's own
/// fields, for example `{"bullet":"terminal","start_ms":0,"end_ms":1200}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, schemars::JsonSchema)]
#[serde(tag = "bullet", rename_all = "snake_case")]
pub enum SelectedMedia<T> {
    /// The bullet in the occupied terminal slot, after the terminator.
    Terminal(T),
    /// The first internal bullet, in an utterance with no terminal slot.
    Internal(T),
}

/// A parsed bullet selected under the utterance's terminal priority,
/// borrowed from the utterance.
pub type SelectedMediaBullet<'a> = SelectedMedia<&'a Bullet>;

/// The selected bullet's interval, owned, with the role that supplied it.
pub type SelectedMediaTiming = SelectedMedia<MediaTiming>;

impl<T> SelectedMedia<T> {
    /// The selected value, whichever bullet supplied it.
    pub fn into_inner(self) -> T {
        match self {
            Self::Terminal(value) | Self::Internal(value) => value,
        }
    }

    /// Transform the selected value, keeping the role that supplied it.
    pub fn map<U>(self, transform: impl FnOnce(T) -> U) -> SelectedMedia<U> {
        match self {
            Self::Terminal(value) => SelectedMedia::Terminal(transform(value)),
            Self::Internal(value) => SelectedMedia::Internal(transform(value)),
        }
    }
}

impl SelectedMediaBullet<'_> {
    /// The selected bullet's interval, owned, with the role that supplied it.
    #[must_use]
    pub fn timing(self) -> SelectedMediaTiming {
        self.map(|bullet| bullet.timing)
    }
}

/// One bullet position as the selection rule sees it: a bullet whose timing
/// was read, or one whose source was there but could not be read as timing.
///
/// The second case matters to the rule: an occupied terminal slot that could
/// not be read selects nothing and never lets an internal bullet stand in for
/// it, and an unreadable first internal bullet is not skipped in favour of a
/// later one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BulletSlot<T> {
    /// The bullet's timing was read.
    Parsed(T),
    /// Bullet source was present but could not be read as timing.
    Rejected,
}

impl<'a> BulletSlot<&'a Bullet> {
    /// The slot a parsed or rejected bullet occupies in an utterance.
    const fn of(state: &'a BulletState) -> Self {
        match state.as_parsed() {
            Some(bullet) => Self::Parsed(bullet),
            None => Self::Rejected,
        }
    }
}

/// The selection rule for the bullet an utterance is timed by, the only copy
/// of it: the terminal slot when it is occupied, otherwise the first internal
/// bullet; the chosen slot must have been read, or nothing is selected.
///
/// `terminal` is the terminal slot (`None` when the utterance has none) and
/// `internal` the internal bullets in source order.
/// [`Utterance::selected_media_bullet`] calls this with the utterance's own
/// bullets; a caller holding only timings it read itself calls it with
/// [`MediaTiming`] values and gets a [`SelectedMediaTiming`].
///
/// ```
/// use talkbank_model::{BulletSlot, MediaTiming, SelectedMedia, select_media_bullet};
///
/// let internal = [MediaTiming::new(0, 900), MediaTiming::new(900, 1_800)];
/// let parsed = internal.map(BulletSlot::Parsed);
/// assert_eq!(
///     select_media_bullet(None, parsed),
///     Some(SelectedMedia::Internal(MediaTiming::new(0, 900)))
/// );
/// // An occupied terminal slot has priority, and when it could not be read
/// // nothing stands in for it.
/// assert_eq!(select_media_bullet(Some(BulletSlot::Rejected), parsed), None);
/// ```
pub fn select_media_bullet<T>(
    terminal: Option<BulletSlot<T>>,
    internal: impl IntoIterator<Item = BulletSlot<T>>,
) -> Option<SelectedMedia<T>> {
    match terminal {
        Some(BulletSlot::Parsed(bullet)) => Some(SelectedMedia::Terminal(bullet)),
        Some(BulletSlot::Rejected) => None,
        None => match internal.into_iter().next() {
            Some(BulletSlot::Parsed(bullet)) => Some(SelectedMedia::Internal(bullet)),
            Some(BulletSlot::Rejected) | None => None,
        },
    }
}

use super::Utterance;

/// Generate the "first tier of this variant" accessors from one table.
///
/// A row is `name: Variant(binding) => projection, Type, "doc";` and
/// generates `pub fn name(&self) -> Option<&Type>`: the projection of the
/// first dependent tier that is that variant. A structured tier projects to
/// itself; a free-text tier projects to its text.
///
/// Each accessor asks a yes-or-no question about one variant. It is not a
/// classification of the variants, so there is no list of the variants
/// without an accessor to keep.
macro_rules! first_tier_accessors {
    ($( $name:ident: $variant:ident($tier:ident) => $read:expr, $payload:ty, $doc:literal; )+) => {
        impl Utterance {
            $(
                #[doc = $doc]
                pub fn $name(&self) -> Option<&$payload> {
                    self.dependent_tiers.iter().find_map(|entry| {
                        if let DependentTier::$variant($tier) = &entry.tier {
                            Some($read)
                        } else {
                            None
                        }
                    })
                }
            )+
        }
    };
}

// `%mod` and `%pho`, parsed or not, are read through
// `Utterance::phonology_source`, which owns "the source tier". The four Phon
// companions, parsed or refused, are read through `Utterance::phon_companion`,
// which owns "the companion tier". Recovery variants and open-ended tiers
// (custom and unsupported labels) have no first-tier accessor.
first_tier_accessors! {
    mor_tier: Mor(tier) => tier, MorTier,
        "Return the first parsed `%mor` tier. Unparsed recovery is not morphology.";
    gra_tier: Gra(tier) => tier, GraTier, "Return the first `%gra` tier, if present.";
    wor_tier: Wor(tier) => tier, WorTier, "Return the first `%wor` tier, if present.";
    sin_tier: Sin(tier) => tier, SinTier, "Return the first `%sin` tier, if present.";
    act: Act(tier) => tier, ActTier, "Return the first `%act` tier, if present.";
    cod: Cod(tier) => tier, CodTier, "Return the first `%cod` tier, if present.";
    com: Com(tier) => tier, ComTier, "Return the first `%com` tier, if present.";
    exp: Exp(tier) => tier, ExpTier, "Return the first `%exp` tier, if present.";
    add: Add(tier) => tier, AddTier, "Return the first `%add` tier, if present.";
    spa: Spa(tier) => tier, SpaTier, "Return the first `%spa` tier, if present.";
    sit: Sit(tier) => tier, SitTier, "Return the first `%sit` tier, if present.";
    gpx: Gpx(tier) => tier, GpxTier, "Return the first `%gpx` tier, if present.";
    int: Int(tier) => tier, IntTier, "Return the first `%int` tier, if present.";
    ort: Ort(tier) => tier.as_str(), str, "Return the first `%ort` tier payload, if present.";
    eng: Eng(tier) => tier.as_str(), str, "Return the first `%eng` tier payload, if present.";
    gls: Gls(tier) => tier.as_str(), str, "Return the first `%gls` tier payload, if present.";
    alt: Alt(tier) => tier.as_str(), str, "Return the first `%alt` tier payload, if present.";
    coh: Coh(tier) => tier.as_str(), str, "Return the first `%coh` tier payload, if present.";
    def: Def(tier) => tier.as_str(), str, "Return the first `%def` tier payload, if present.";
    err: Err(tier) => tier.as_str(), str, "Return the first `%err` tier payload, if present.";
    fac: Fac(tier) => tier.as_str(), str, "Return the first `%fac` tier payload, if present.";
    flo: Flo(tier) => tier.as_str(), str, "Return the first `%flo` tier payload, if present.";
    par: Par(tier) => tier.as_str(), str, "Return the first `%par` tier payload, if present.";
    tim: Tim(tier) => tier.as_str(), str, "Return the first `%tim` tier payload, if present.";
}

impl Utterance {
    /// The utterance's `%mod` or `%pho` tier (`S` says which): the FIRST
    /// tier of the kind, parsed or retained as unparsed text.
    ///
    /// This is the one definition of "the source tier". A later duplicate
    /// never replaces the first, whichever of them parsed: a duplicate is a
    /// separate defect (E401). The parsed-tier accessors, the main-tier
    /// alignments and the Phon companion admission all read it.
    #[must_use]
    pub fn phonology_source<S: PhonSource>(&self) -> Option<SourceTier<'_, S>> {
        self.dependent_tiers
            .iter()
            .find_map(|entry| entry.tier.phonology_source::<S>())
    }

    /// The utterance's `%mod` or `%pho` tier when it parsed into items,
    /// typed by which it is. `None` when the utterance has no such tier or
    /// its first tier of the kind is retained as text.
    #[must_use]
    pub fn phonology_tier<S: PhonSource>(&self) -> Option<PhonologyTierRef<'_, S>> {
        self.phonology_source::<S>()?.parsed()
    }

    /// Return the `%pho` tier, if the utterance's `%pho` tier parsed.
    pub fn pho_tier(&self) -> Option<&PhoTier> {
        self.phonology_tier::<PhoSource>()
            .map(PhonologyTierRef::body)
    }

    /// Return the `%mod` tier, if the utterance's `%mod` tier parsed.
    ///
    /// `%mod` uses the same body type as `%pho`; prefer
    /// [`Self::phonology_tier`] where the difference matters.
    pub fn mod_tier(&self) -> Option<&PhoTier> {
        self.phonology_tier::<ModSource>()
            .map(PhonologyTierRef::body)
    }

    /// The `%mod` item at a position in the `%mod` index space, such as an
    /// alignment or a Phon binding hands out. `None` when there is no parsed
    /// `%mod` tier or the position is past its end.
    #[must_use]
    pub fn mod_item(&self, index: ModItemIndex) -> Option<&PhoItem> {
        self.phonology_tier::<ModSource>()?.item(index)
    }

    /// The `%pho` item at a position in the `%pho` index space. `None` when
    /// there is no parsed `%pho` tier or the position is past its end.
    #[must_use]
    pub fn pho_item(&self, index: PhoItemIndex) -> Option<&PhoItem> {
        self.phonology_tier::<PhoSource>()?.item(index)
    }

    /// The utterance's companion tier of the relation `K` (`%modsyl`,
    /// `%phosyl`, `%phoaln` or `%phoint`): the FIRST tier of the kind,
    /// parsed or refused.
    ///
    /// This is the one definition of "the companion tier", shaped like
    /// [`Self::phonology_source`]. A later duplicate never replaces the
    /// first, whichever of them parsed: a duplicate is a separate defect
    /// (E401). The parsed-tier accessors below, the alignment units, the
    /// recorded Phon outcomes and the language server all read it, so the
    /// tier an outcome was decided by is the tier every reader is shown.
    #[must_use]
    pub fn phon_companion<K: PhonRelation>(&self) -> Option<PhonCompanion<'_, K>> {
        self.dependent_tiers
            .iter()
            .find_map(|entry| entry.tier.phon_companion::<K>())
    }

    /// Return the `%modsyl` tier, if the utterance's `%modsyl` tier parsed.
    /// `None` when there is no such tier or the first one is a refused
    /// line.
    #[must_use]
    pub fn modsyl_tier(&self) -> Option<&SylTier<ModsylRelation>> {
        self.phon_companion::<ModsylRelation>()?.parsed()
    }

    /// Return the `%phosyl` tier, if the utterance's `%phosyl` tier parsed.
    /// `None` when there is no such tier or the first one is a refused
    /// line.
    #[must_use]
    pub fn phosyl_tier(&self) -> Option<&SylTier<PhosylRelation>> {
        self.phon_companion::<PhosylRelation>()?.parsed()
    }

    /// Return the `%phoaln` tier, if the utterance's `%phoaln` tier parsed.
    /// `None` when there is no such tier or the first one is a refused
    /// line.
    #[must_use]
    pub fn phoaln_tier(&self) -> Option<&PhoalnTier> {
        self.phon_companion::<PhoalnRelation>()?.parsed()
    }

    /// Return the `%phoint` tier, if the utterance's `%phoint` tier parsed.
    /// `None` when there is no such tier or the first one is a refused
    /// line.
    #[must_use]
    pub fn phoint_tier(&self) -> Option<&PhointTier> {
        self.phon_companion::<PhointRelation>()?.parsed()
    }

    /// Return the record's media bullet (the `*SPK:` line bullet), if any.
    ///
    /// Returns usable timing from the occupied terminal slot, or from the first
    /// internal bullet only when no terminal slot exists. A rejected occupied
    /// slot returns no numeric timing and never promotes another bullet. Inspect
    /// `main.content.bullet` to distinguish absence from rejected source.
    pub fn media_bullet(&self) -> Option<&Bullet> {
        self.selected_media_bullet()
            .map(SelectedMediaBullet::into_inner)
    }

    /// Return the record's media bullet with the role that supplied it.
    ///
    /// The same selection as [`media_bullet`](Self::media_bullet), and the
    /// one speaker timing uses: the occupied terminal slot's bullet when it
    /// parsed ([`SelectedMedia::Terminal`]); the first internal bullet, when
    /// it parsed, only if there is no terminal slot
    /// ([`SelectedMedia::Internal`]); otherwise `None`. A rejected occupied
    /// slot never promotes an internal bullet.
    #[must_use]
    pub fn selected_media_bullet(&self) -> Option<SelectedMediaBullet<'_>> {
        let content = &self.main.content;
        select_media_bullet(
            content.bullet.as_ref().map(BulletSlot::of),
            content
                .content
                .iter()
                .filter_map(UtteranceContent::as_internal_bullet)
                .map(BulletSlot::of),
        )
    }

    // ---------------------------------------------------------------------
    // Alignable-word counts: the canonical N for each dependent-tier domain.
    //
    // These methods are the **single source of truth** for how many items
    // a dependent tier is expected to contain, given the main tier as
    // ground truth. They delegate to `count_tier_positions`, which applies
    // the rules in `alignment/helpers/rules.rs` (fillers/nonwords/fragments
    // excluded from %mor; tag-marker separators `,`/`„`/`‡` included in
    // %mor; retrace groups skipped for %mor but kept for %pho/%sin/%wor;
    // replaced-word replacements align in %mor, originals align in %pho/%sin/%wor).
    //
    // Every pipeline that validates "dependent tier count matches main tier
    // content", morphotag injection, utseg application, %wor/%mor/%gra
    // cross-tier validators, LSP hover features, should call these
    // methods. A second copy of the walk can drift from the CHAT manual
    // policy and from this one without failing to compile: a copy that
    // omits the tag-marker separators, for example, counts one item too few
    // for every comma, and a tier injected to that count loses a `cm|cm`.
    // ---------------------------------------------------------------------

    /// Return the number of items the `%mor` tier must contain to be
    /// aligned 1-to-1 with this utterance's main-tier content.
    ///
    /// Counts: regular words + replacement words + tag-marker separators
    /// (`,` as `cm|cm`, `„` as `end|end`, `‡` as `beg|beg`).
    /// Excludes: fillers (`&-hmm`), nonwords (`&~ach`), phonological
    /// fragments (`&+le`), untranscribed (`xxx`, `yyy`, `www`), omissions,
    /// retrace content, utterance terminators, pauses, events, annotations.
    ///
    /// This is the authoritative definition of `N` used by the
    /// morphotag invariant check. The typed
    /// [`MorAlignableWordCount`] return prevents accidental confusion
    /// with `MorItemCount` (which measures the `%mor` tier size, not
    /// the main-tier alignable slot count).
    #[must_use]
    pub fn mor_alignable_word_count(&self) -> MorAlignableWordCount {
        MorAlignableWordCount::new(count_tier_positions(
            &self.main.content.content,
            PositionalDomain::Mor,
        ))
    }
}
