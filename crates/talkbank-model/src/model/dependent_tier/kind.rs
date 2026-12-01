//! Tier-kind and span helpers for `DependentTier`.
//!
//! These helpers provide stable identifiers used by duplicate detection,
//! indexing, and diagnostics without exposing enum-internal pattern matching
//! at call sites.
//! The `kind` accessor normalizes user-defined labels so `%xfoo` tiers do not
//! collide with standard names.
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::DependentTier;
use crate::generated::dependent_tier_labels::StandardDependentTierKind;
use crate::generated::phon_tier_labels::PhonTierKind;

/// Borrowed identity of a dependent-tier slot, independent of parse success.
///
/// Constructed only from a tier's canonical label. Parsed and recovery payloads
/// share a key; distinct custom labels remain distinct. This is an identity for
/// replacement and indexing, not a certificate that the payload is valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DependentTierKey<'a>(&'a str);

/// Does a tier payload declare nothing: absent, or whitespace only?
///
/// ONE predicate, asked by every arm of [`DependentTier::declares_nothing`]
/// whose payload is an optional string.
fn declares_nothing_text(content: Option<&str>) -> bool {
    content.is_none_or(|text| text.trim().is_empty())
}

impl DependentTier {
    /// Structured text payload and its enclosing diagnostic location.
    pub(crate) const fn bullet_content(&self) -> Option<(&super::BulletContent, crate::Location)> {
        match self {
            Self::Act(tier) => Some((&tier.content, tier.location)),
            Self::Cod(tier) => Some((tier.content(), tier.location)),
            Self::Add(tier) => Some((&tier.content, tier.location)),
            Self::Com(tier) => Some((&tier.content, tier.location)),
            Self::Exp(tier) => Some((&tier.content, tier.location)),
            Self::Gpx(tier) => Some((&tier.content, tier.location)),
            Self::Int(tier) => Some((&tier.content, tier.location)),
            Self::Sit(tier) => Some((&tier.content, tier.location)),
            Self::Spa(tier) => Some((&tier.content, tier.location)),
            Self::UnparsedMor(_)
            | Self::UnparsedGra(_)
            | Self::UnparsedPho(_)
            | Self::UnparsedMod(_)
            | Self::UnparsedSin(_)
            | Self::UnparsedWor(_)
            | Self::UnparsedPhoaln(_)
            | Self::UnparsedModsyl(_)
            | Self::UnparsedPhosyl(_)
            | Self::UnreadableText(_)
            | Self::UnparsedPhoint(_)
            | Self::Mor(_)
            | Self::Gra(_)
            | Self::Pho(_)
            | Self::Mod(_)
            | Self::Sin(_)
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
            | Self::Unsupported(_) => None,
        }
    }

    /// Whether this tier is a line its parser could not read: a structured
    /// tier retained as raw source, or an unreadable-text marker. A document
    /// holding one is not error-free.
    ///
    /// A refused Phon companion is not one: its line parsed as CHAT, and the
    /// Phon section grammar's refusal is a validation finding (the parser
    /// reports nothing for it), so an error-free parse may hold one. It
    /// keeps its whole line and is written back unchanged.
    pub(crate) const fn is_parse_recovery(&self) -> bool {
        use super::unparsed::UnparsedRecovery;
        match self.unparsed_recovery() {
            Some(UnparsedRecovery::Aligned(..) | UnparsedRecovery::UnreadableText) => true,
            Some(UnparsedRecovery::PhonCompanion(_)) | None => false,
        }
    }

    /// One exhaustive owner for raw recovery and the alignment trust it withdraws.
    pub(crate) const fn unparsed_recovery(&self) -> Option<super::unparsed::UnparsedRecovery<'_>> {
        use super::unparsed::UnparsedRecovery;
        match self {
            // An unreadable text tier keeps no line: its one E316 was
            // reported when it was judged, and a text tier has no alignment
            // domain to withdraw, but it is still recovery.
            Self::UnreadableText(_) => Some(UnparsedRecovery::UnreadableText),
            // A structured tier's retained line names its alignment domain
            // by its label type, so no arm can name another tier's.
            Self::UnparsedMor(raw) => Some(raw.recovery()),
            Self::UnparsedGra(raw) => Some(raw.recovery()),
            Self::UnparsedPho(raw) => Some(raw.recovery()),
            Self::UnparsedMod(raw) => Some(raw.recovery()),
            Self::UnparsedSin(raw) => Some(raw.recovery()),
            Self::UnparsedWor(raw) => Some(raw.recovery()),
            // A refused companion's health domain is read from the relation
            // its payload type carries, so no arm can name another tier's.
            Self::UnparsedPhoaln(refused) => Some(refused.recovery()),
            Self::UnparsedModsyl(refused) => Some(refused.recovery()),
            Self::UnparsedPhosyl(refused) => Some(refused.recovery()),
            Self::UnparsedPhoint(refused) => Some(refused.recovery()),
            Self::Mor(_)
            | Self::Gra(_)
            | Self::Pho(_)
            | Self::Mod(_)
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
            | Self::Unsupported(_) => None,
        }
    }

    /// Does this tier line declare NO content?
    ///
    /// `true` means the file contains a tier line with nothing after the colon:
    /// `%eng:` or `%xfoo:` with an empty or whitespace-only payload. That is
    /// what E756 judges, and the rule was never `%x`-specific.
    ///
    /// `false` covers contentful tiers, structured tiers whose emptiness is
    /// diagnosed earlier, and unsupported labels where E605 suppresses E756.
    /// Recognized free-text tiers can report emptiness; structured tiers parse
    /// their payload into typed items, so a tier with no payload fails earlier
    /// and more specifically than "you declared nothing".
    ///
    /// The match is exhaustive with no catch-all, so a tier variant added to
    /// [`DependentTier`] stops compiling here until someone decides which of
    /// the two answers it gives. It deliberately does not return a location:
    /// [`Self::location`] already owns the variant-to-location mapping, and a second
    /// copy of it here would be a list nothing keeps in step with the first.
    #[must_use]
    pub fn declares_nothing(&self) -> bool {
        match self {
            // The ten text-payload tiers. `TextTier::content` is an `Option`
            // precisely so this question can be asked; before it was, a parser
            // meeting `%eng:` had to invent a payload.
            Self::Alt(t)
            | Self::Coh(t)
            | Self::Def(t)
            | Self::Eng(t)
            | Self::Err(t)
            | Self::Fac(t)
            | Self::Flo(t)
            | Self::Gls(t)
            | Self::Ort(t)
            | Self::Par(t) => declares_nothing_text(t.content.as_deref()),

            // User-defined `%x*` tiers already modelled it this way, and were
            // the only ones E756 was wired to until 2026-08-15.
            Self::UserDefined(tier) => declares_nothing_text(tier.content.as_deref()),

            // The nine bullet-payload tiers. Each asks its OWN `is_empty`
            // rather than reaching through to `content`, so this arm routes and
            // the type decides; `define_text_tier!` generates seven of these
            // and `ActTier` / `CodTier` hand-write the same method.
            Self::Add(t) => t.is_empty(),
            Self::Com(t) => t.is_empty(),
            Self::Exp(t) => t.is_empty(),
            Self::Gpx(t) => t.is_empty(),
            Self::Int(t) => t.is_empty(),
            Self::Sit(t) => t.is_empty(),
            Self::Spa(t) => t.is_empty(),
            Self::Act(t) => t.is_empty(),
            Self::Cod(t) => t.is_empty(),

            // These have free-text grammar bodies exactly as every tier above
            // does, so E756's rule reaches them too. Each says "empty" with
            // a state of its own: `TimTier` has an `Empty` variant (its two
            // content variants both hold a `NonEmptyString`, so emptiness
            // is a state, not a field), and the Phon tiers hold their body
            // as `PhonTierBody`, whose `Empty` state is this answer.
            Self::Tim(t) => declares_nothing_text(t.declared_content()),
            Self::Modsyl(t) => t.is_empty(),
            Self::Phosyl(t) => t.is_empty(),
            Self::Phoaln(t) => t.is_empty(),
            Self::Phoint(t) => t.is_empty(),

            // Structured tiers: the grammar body is not free text
            // (`mor_contents`, `gra_contents`, `pho_groups`, `sin_groups`,
            // `wor_tier_body`), so a tier with no payload fails earlier and
            // more specifically than "you declared nothing".
            Self::Mor(_)
            | Self::Gra(_)
            | Self::Pho(_)
            | Self::Mod(_)
            | Self::Sin(_)
            | Self::Wor(_)
            | Self::UnparsedMor(_)
            | Self::UnparsedGra(_)
            | Self::UnparsedPho(_)
            | Self::UnparsedMod(_)
            | Self::UnparsedSin(_)
            | Self::UnparsedWor(_)
            | Self::UnparsedPhoaln(_)
            | Self::UnparsedModsyl(_)
            | Self::UnparsedPhosyl(_)
            | Self::UnreadableText(_)
            | Self::UnparsedPhoint(_)
            | Self::Unsupported(_) => false,
            // NOT a structured tier: `Unsupported` holds the same
            // `Option<RecoveryText>` payload as `UserDefined` above, and its
            // body IS free text. It answers `false` for a different reason,
            // which is why it gets its own arm: E605 already rejects the tier
            // for having a name chatter does not know, and reporting E756 as
            // well would be a second code about the same unusable line.
        }
    }

    /// The same tier with its enclosing span re-expressed through `project`.
    ///
    /// For fragment owners that parse a tier inside a wrapper they built and
    /// then clamp its span to the caller's input before moving it into the
    /// caller's coordinates. Payload and child locations are moved by
    /// [`SpanShift`](crate::SpanShift). An unlocated tier stays unlocated by
    /// construction: there is no span to project, and so no way to attach a
    /// location to a tier built without one.
    #[must_use]
    pub fn map_location(self, project: impl FnOnce(crate::Span) -> crate::Span) -> Self {
        match self {
            Self::UnreadableText(t) => Self::UnreadableText(t.map_location(project)),
            Self::Mor(mut t) => {
                t.location = t.location.map(project);
                Self::Mor(t)
            }
            Self::UnparsedMor(t) => Self::UnparsedMor(t.map_location(project)),
            Self::UnparsedGra(t) => Self::UnparsedGra(t.map_location(project)),
            Self::UnparsedPho(t) => Self::UnparsedPho(t.map_location(project)),
            Self::UnparsedMod(t) => Self::UnparsedMod(t.map_location(project)),
            Self::UnparsedSin(t) => Self::UnparsedSin(t.map_location(project)),
            Self::UnparsedWor(t) => Self::UnparsedWor(t.map_location(project)),
            Self::UnparsedPhoaln(t) => Self::UnparsedPhoaln(t.map_location(project)),
            Self::UnparsedModsyl(t) => Self::UnparsedModsyl(t.map_location(project)),
            Self::UnparsedPhosyl(t) => Self::UnparsedPhosyl(t.map_location(project)),
            Self::UnparsedPhoint(t) => Self::UnparsedPhoint(t.map_location(project)),
            Self::Gra(mut t) => {
                t.location = t.location.map(project);
                Self::Gra(t)
            }
            Self::Pho(mut t) => {
                t.location = t.location.map(project);
                Self::Pho(t)
            }
            Self::Mod(mut t) => {
                t.location = t.location.map(project);
                Self::Mod(t)
            }
            Self::Sin(mut t) => {
                t.location = t.location.map(project);
                Self::Sin(t)
            }
            Self::Act(mut t) => {
                t.location = t.location.map(project);
                Self::Act(t)
            }
            Self::Cod(mut t) => {
                t.location = t.location.map(project);
                Self::Cod(t)
            }
            Self::Add(mut t) => {
                t.location = t.location.map(project);
                Self::Add(t)
            }
            Self::Com(mut t) => {
                t.location = t.location.map(project);
                Self::Com(t)
            }
            Self::Exp(mut t) => {
                t.location = t.location.map(project);
                Self::Exp(t)
            }
            Self::Gpx(mut t) => {
                t.location = t.location.map(project);
                Self::Gpx(t)
            }
            Self::Int(mut t) => {
                t.location = t.location.map(project);
                Self::Int(t)
            }
            Self::Sit(mut t) => {
                t.location = t.location.map(project);
                Self::Sit(t)
            }
            Self::Spa(mut t) => {
                t.location = t.location.map(project);
                Self::Spa(t)
            }
            Self::Alt(mut t) => {
                t.location = t.location.map(project);
                Self::Alt(t)
            }
            Self::Coh(mut t) => {
                t.location = t.location.map(project);
                Self::Coh(t)
            }
            Self::Def(mut t) => {
                t.location = t.location.map(project);
                Self::Def(t)
            }
            Self::Eng(mut t) => {
                t.location = t.location.map(project);
                Self::Eng(t)
            }
            Self::Err(mut t) => {
                t.location = t.location.map(project);
                Self::Err(t)
            }
            Self::Fac(mut t) => {
                t.location = t.location.map(project);
                Self::Fac(t)
            }
            Self::Flo(mut t) => {
                t.location = t.location.map(project);
                Self::Flo(t)
            }
            Self::Modsyl(mut t) => {
                t.location = t.location.map(project);
                Self::Modsyl(t)
            }
            Self::Phosyl(mut t) => {
                t.location = t.location.map(project);
                Self::Phosyl(t)
            }
            Self::Phoaln(mut t) => {
                t.location = t.location.map(project);
                Self::Phoaln(t)
            }
            Self::Phoint(mut t) => {
                t.location = t.location.map(project);
                Self::Phoint(t)
            }
            Self::Gls(mut t) => {
                t.location = t.location.map(project);
                Self::Gls(t)
            }
            Self::Ort(mut t) => {
                t.location = t.location.map(project);
                Self::Ort(t)
            }
            Self::Par(mut t) => {
                t.location = t.location.map(project);
                Self::Par(t)
            }
            Self::Wor(mut t) => {
                t.location = t.location.map(project);
                Self::Wor(t)
            }
            Self::UserDefined(mut t) => {
                t.location = t.location.map(project);
                Self::UserDefined(t)
            }
            Self::Unsupported(mut t) => {
                t.location = t.location.map(project);
                Self::Unsupported(t)
            }
            Self::Tim(t) => Self::Tim(t.map_location(project)),
        }
    }

    /// The location of a tier line that declares NO content.
    ///
    /// The two halves of the question are deliberately separate:
    /// [`Self::declares_nothing`] holds the exhaustive per-variant decision,
    /// and [`Self::location`] holds the per-variant location. Composing them here means
    /// there is exactly one of each to keep correct.
    #[must_use]
    pub fn empty_content_location(&self) -> Option<crate::Location> {
        self.declares_nothing().then(|| self.location())
    }

    /// Identity shared by parsed and recovery payloads of the same tier slot.
    #[must_use]
    pub fn key(&self) -> DependentTierKey<'_> {
        DependentTierKey(self.kind())
    }

    /// Returns the canonical dependent-tier identifier used in CHAT tags.
    ///
    /// For standard tiers this is the lowercase suffix (`"mor"`, `"gra"`, ...).
    /// For user-defined tiers this returns the stored custom label (including
    /// the leading `x`), preserving `%x*` namespace semantics. Callers should
    /// prefer this helper over ad-hoc pattern matching when building maps or
    /// duplicate-detection keys.
    #[must_use]
    pub fn kind(&self) -> &str {
        match self {
            Self::UnreadableText(t) => t.label(),
            Self::Mor(_) | Self::UnparsedMor(_) => StandardDependentTierKind::Mor.key(),
            Self::Gra(_) | Self::UnparsedGra(_) => StandardDependentTierKind::Gra.key(),
            Self::Pho(_) | Self::UnparsedPho(_) => StandardDependentTierKind::Pho.key(),
            Self::Mod(_) | Self::UnparsedMod(_) => StandardDependentTierKind::Mod.key(),
            Self::Sin(_) | Self::UnparsedSin(_) => StandardDependentTierKind::Sin.key(),
            Self::Act(_) => StandardDependentTierKind::Act.key(),
            Self::Cod(_) => StandardDependentTierKind::Cod.key(),
            Self::Add(_) => StandardDependentTierKind::Add.key(),
            Self::Com(_) => StandardDependentTierKind::Com.key(),
            Self::Exp(_) => StandardDependentTierKind::Exp.key(),
            Self::Gpx(_) => StandardDependentTierKind::Gpx.key(),
            Self::Int(_) => StandardDependentTierKind::Int.key(),
            Self::Sit(_) => StandardDependentTierKind::Sit.key(),
            Self::Spa(_) => StandardDependentTierKind::Spa.key(),
            Self::Alt(_) => StandardDependentTierKind::Alt.key(),
            Self::Coh(_) => StandardDependentTierKind::Coh.key(),
            Self::Def(_) => StandardDependentTierKind::Def.key(),
            Self::Eng(_) => StandardDependentTierKind::Eng.key(),
            Self::Err(_) => StandardDependentTierKind::Err.key(),
            Self::Fac(_) => StandardDependentTierKind::Fac.key(),
            Self::Flo(_) => StandardDependentTierKind::Flo.key(),
            // Read from the value: each tier's type names its relation.
            Self::Modsyl(t) => t.kind().key(),
            Self::Phosyl(t) => t.kind().key(),
            Self::UnparsedModsyl(t) => t.kind().key(),
            Self::UnparsedPhosyl(t) => t.kind().key(),
            Self::Phoaln(_) | Self::UnparsedPhoaln(_) => PhonTierKind::Phoaln.key(),
            Self::Phoint(_) | Self::UnparsedPhoint(_) => PhonTierKind::Phoint.key(),
            Self::Gls(_) => StandardDependentTierKind::Gls.key(),
            Self::Ort(_) => StandardDependentTierKind::Ort.key(),
            Self::Par(_) => StandardDependentTierKind::Par.key(),
            Self::Tim(_) => StandardDependentTierKind::Tim.key(),
            Self::Wor(_) | Self::UnparsedWor(_) => StandardDependentTierKind::Wor.key(),
            // User-defined tiers: label already includes 'x' prefix
            // e.g., %xmor stores label="xmor" to avoid collision with %mor
            Self::UserDefined(tier) => &tier.label,
            // Unsupported tiers: label is the raw tier name (e.g., "foo" for %foo)
            Self::Unsupported(tier) => &tier.label,
        }
    }

    /// Returns enclosing source metadata without affecting semantic equality
    /// or serialization. All variants expose it through this owner.
    #[must_use]
    pub fn location(&self) -> crate::Location {
        match self {
            Self::UnreadableText(t) => t.location(),
            Self::Mor(t) => t.location,
            Self::UnparsedMor(t) => t.location(),
            Self::UnparsedGra(t) => t.location(),
            Self::UnparsedPho(t) => t.location(),
            Self::UnparsedMod(t) => t.location(),
            Self::UnparsedSin(t) => t.location(),
            Self::UnparsedWor(t) => t.location(),
            Self::UnparsedModsyl(t) => t.location(),
            Self::UnparsedPhosyl(t) => t.location(),
            Self::UnparsedPhoaln(t) => t.location(),
            Self::UnparsedPhoint(t) => t.location(),
            Self::Gra(t) => t.location,
            Self::Pho(t) | Self::Mod(t) => t.location,
            Self::Sin(t) => t.location,
            Self::Act(t) => t.location,
            Self::Cod(t) => t.location,
            Self::Add(t) => t.location,
            Self::Com(t) => t.location,
            Self::Exp(t) => t.location,
            Self::Gpx(t) => t.location,
            Self::Int(t) => t.location,
            Self::Sit(t) => t.location,
            Self::Spa(t) => t.location,
            Self::Alt(t)
            | Self::Coh(t)
            | Self::Def(t)
            | Self::Eng(t)
            | Self::Err(t)
            | Self::Fac(t)
            | Self::Flo(t)
            | Self::Gls(t)
            | Self::Ort(t)
            | Self::Par(t) => t.location,
            Self::Modsyl(t) => t.location,
            Self::Phosyl(t) => t.location,
            Self::Phoaln(t) => t.location,
            Self::Phoint(t) => t.location,
            Self::Tim(t) => t.location(),
            Self::Wor(t) => t.location,
            Self::UserDefined(t) => t.location,
            Self::Unsupported(t) => t.location,
        }
    }
}
