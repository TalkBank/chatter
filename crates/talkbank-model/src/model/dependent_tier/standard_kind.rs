//! What a dependent-tier label names, and everything that follows from the
//! name alone.
//!
//! Both parser backends meet a dependent tier as a label and a body. Which
//! tier the label names, which grammar reads the body, which alignment
//! domain the tier's damage belongs to and how an unreadable body is worded
//! all follow from the name, so they are stated here, once. A backend that
//! answered one of them itself could disagree with the other about the same
//! line.
//!
//! Who asks what, today. The re2c backend, whose lexer has one rule for
//! every text-backed label, asks all of it: the classification, the body
//! family and both text lowerings. The Tree-sitter backend's grammar already
//! gives each tier a node type, so it states once which node type is which
//! kind and asks for the alignment domain, the unreadable-body wording and
//! the plain-text lowering; its bullet-text tiers are built by per-tier
//! parsers whose payload types (`ComTier`, `ActTier`, ...) each fit one
//! variant only, so the compiler already ties those.
//!
//! The closed set of standard names is [`StandardDependentTierKind`],
//! generated from the label registries. This file adds what the generator
//! does not know: the classification of an observed label
//! ([`DependentTierLabelKind::of`]), the body family of each standard tier
//! ([`StandardDependentTierKind::body`]) and the lowering of the two
//! families whose members share one payload shape ([`PlainTextTierKind`],
//! [`BulletTextTierKind`]).
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::{
    ActTier, AddTier, BulletContent, CodTier, ComTier, DependentTier, ExpTier, GpxTier, IntTier,
    PhoTierType, SitTier, SpaTier, TextTier, UserDefinedDependentTierLabel,
};
use crate::generated::dependent_tier_labels::StandardDependentTierKind;
use crate::generated::phon_tier_labels::PhonTierKind;
use crate::model::ParseHealthTier;

/// What a complete dependent-tier label (the text between `%` and `:`)
/// names.
///
/// The three cases are disjoint by construction: no standard label begins
/// with `x` (the label generator refuses one), and a custom label must.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependentTierLabelKind {
    /// One of the standard tiers, structured or textual.
    Standard(StandardDependentTierKind),
    /// A user-defined `%x...` tier. Its content is never interpreted,
    /// whatever standard name follows the `x`.
    UserDefined(UserDefinedDependentTierLabel),
    /// Any other label: kept as an unsupported tier and reported as such.
    Unsupported,
}

impl DependentTierLabelKind {
    /// Classify a label exactly as written, without its percent sign or
    /// separator.
    ///
    /// The match is exact and case-sensitive: `%Mor` is not `%mor`. This is
    /// the one place a label's text decides a tier's identity.
    #[must_use]
    pub fn of(label: &str) -> Self {
        if let Some(kind) = StandardDependentTierKind::from_label(label) {
            return Self::Standard(kind);
        }
        match UserDefinedDependentTierLabel::new(label) {
            Ok(label) => Self::UserDefined(label),
            Err(_) => Self::Unsupported,
        }
    }
}

/// The grammar that reads a standard tier's body, and so the lowering that
/// builds its model value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardTierBody {
    /// `%mor`: morphological items.
    Mor,
    /// `%gra`: grammatical relations.
    Gra,
    /// `%pho` or `%mod`: phonology words and groups.
    Phonology(PhoTierType),
    /// `%sin`: sign and gesture items.
    Sin,
    /// `%wor`: timed words.
    Wor,
    /// Text that may hold media bullets and pictures.
    BulletText(BulletTextTierKind),
    /// Plain text.
    PlainText(PlainTextTierKind),
    /// `%tim`: a time or time range.
    Tim,
    /// A Phon companion tier, lowered by [`PhonTierKind::lower`].
    Phon(PhonTierKind),
}

impl StandardDependentTierKind {
    /// The standard tier a label names, when it names one exactly.
    ///
    /// Read from the generated population, so a label added to the registry
    /// is recognized here with no second list.
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|kind| kind.key() == label)
    }

    /// The body family of this tier. Exhaustive: a standard tier added to
    /// the registry does not compile until its body is stated here.
    #[must_use]
    pub const fn body(self) -> StandardTierBody {
        use BulletTextTierKind as Bullet;
        use PlainTextTierKind as Plain;
        use StandardTierBody as Body;
        match self {
            Self::Mor => Body::Mor,
            Self::Gra => Body::Gra,
            Self::Pho => Body::Phonology(PhoTierType::Pho),
            Self::Mod => Body::Phonology(PhoTierType::Mod),
            Self::Sin => Body::Sin,
            Self::Wor => Body::Wor,
            Self::Act => Body::BulletText(Bullet::Act),
            Self::Add => Body::BulletText(Bullet::Add),
            Self::Cod => Body::BulletText(Bullet::Cod),
            Self::Com => Body::BulletText(Bullet::Com),
            Self::Exp => Body::BulletText(Bullet::Exp),
            Self::Gpx => Body::BulletText(Bullet::Gpx),
            Self::Int => Body::BulletText(Bullet::Int),
            Self::Sit => Body::BulletText(Bullet::Sit),
            Self::Spa => Body::BulletText(Bullet::Spa),
            Self::Alt => Body::PlainText(Plain::Alt),
            Self::Coh => Body::PlainText(Plain::Coh),
            Self::Def => Body::PlainText(Plain::Def),
            Self::Eng => Body::PlainText(Plain::Eng),
            Self::Err => Body::PlainText(Plain::Err),
            Self::Fac => Body::PlainText(Plain::Fac),
            Self::Flo => Body::PlainText(Plain::Flo),
            Self::Gls => Body::PlainText(Plain::Gls),
            Self::Ort => Body::PlainText(Plain::Ort),
            Self::Par => Body::PlainText(Plain::Par),
            Self::Tim => Body::Tim,
            Self::Phon(kind) => Body::Phon(kind),
        }
    }

    /// The alignment domain this tier's own parse damage belongs to, or
    /// `None` for a tier no cross-tier relationship reads.
    ///
    /// A damaged tier withholds trust only from the relationships that read
    /// it: a damaged `%com` says nothing about whether `%mor` lines up with
    /// the main tier, so it has no domain and taints none. User-defined and
    /// unsupported tiers are not standard tiers and have no domain either.
    #[must_use]
    pub const fn health_tier(self) -> Option<ParseHealthTier> {
        match self.body() {
            StandardTierBody::Mor => Some(ParseHealthTier::Mor),
            StandardTierBody::Gra => Some(ParseHealthTier::Gra),
            StandardTierBody::Phonology(tier) => Some(tier.health_tier()),
            StandardTierBody::Sin => Some(ParseHealthTier::Sin),
            StandardTierBody::Wor => Some(ParseHealthTier::Wor),
            StandardTierBody::Phon(kind) => Some(kind.health_tier()),
            StandardTierBody::BulletText(_)
            | StandardTierBody::PlainText(_)
            | StandardTierBody::Tim => None,
        }
    }

    /// The message a parser gives when it keeps this tier's line as source
    /// because the body cannot be read with the tier's grammar.
    ///
    /// One wording for both backends, naming the tier by its prefix alone
    /// (`%gra`, never `%gra:` with its separator), so the same line reads
    /// the same way through either parser.
    #[must_use]
    pub fn unreadable_body_message(self) -> String {
        format!("failed to parse %{} tier content", self.key())
    }
}

/// The standard tiers whose body is plain text, held as a [`TextTier`].
///
/// All ten carry the same payload type, so nothing but this table ties a
/// tier's name to its model variant; both backends lower through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlainTextTierKind {
    /// `%alt`.
    Alt,
    /// `%coh`.
    Coh,
    /// `%def`.
    Def,
    /// `%eng`.
    Eng,
    /// `%err`.
    Err,
    /// `%fac`.
    Fac,
    /// `%flo`.
    Flo,
    /// `%gls`.
    Gls,
    /// `%ort`.
    Ort,
    /// `%par`.
    Par,
}

impl PlainTextTierKind {
    /// Place a text payload under this tier's variant. The payload already
    /// says whether the tier declared anything ([`TextTier::empty`]).
    #[must_use]
    pub const fn lower(self, text: TextTier) -> DependentTier {
        match self {
            Self::Alt => DependentTier::Alt(text),
            Self::Coh => DependentTier::Coh(text),
            Self::Def => DependentTier::Def(text),
            Self::Eng => DependentTier::Eng(text),
            Self::Err => DependentTier::Err(text),
            Self::Fac => DependentTier::Fac(text),
            Self::Flo => DependentTier::Flo(text),
            Self::Gls => DependentTier::Gls(text),
            Self::Ort => DependentTier::Ort(text),
            Self::Par => DependentTier::Par(text),
        }
    }
}

/// The standard tiers whose body is text with media bullets and pictures,
/// held as [`BulletContent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BulletTextTierKind {
    /// `%act`.
    Act,
    /// `%add`.
    Add,
    /// `%cod`.
    Cod,
    /// `%com`.
    Com,
    /// `%exp`.
    Exp,
    /// `%gpx`.
    Gpx,
    /// `%int`.
    Int,
    /// `%sit`.
    Sit,
    /// `%spa`.
    Spa,
}

impl BulletTextTierKind {
    /// Build this tier from admitted bullet content, without repeating its
    /// lexical checks.
    #[must_use]
    pub fn lower(self, location: crate::Location, content: BulletContent) -> DependentTier {
        match self {
            Self::Act => DependentTier::Act(ActTier::new(location, content)),
            Self::Add => DependentTier::Add(AddTier::new(location, content)),
            Self::Cod => DependentTier::Cod(CodTier::new(location, content)),
            Self::Com => DependentTier::Com(ComTier::new(location, content)),
            Self::Exp => DependentTier::Exp(ExpTier::new(location, content)),
            Self::Gpx => DependentTier::Gpx(GpxTier::new(location, content)),
            Self::Int => DependentTier::Int(IntTier::new(location, content)),
            Self::Sit => DependentTier::Sit(SitTier::new(location, content)),
            Self::Spa => DependentTier::Spa(SpaTier::new(location, content)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Location, RecoveryText};

    /// Every standard tier is found by its own key and by nothing else, and
    /// a label's case and its `x` prefix are part of its identity.
    /// Guards: Standard label admission requires exact case and no custom prefix.
    /// Kind: boundary
    /// Not a type: Closed generated tier kinds own exact labels body families and optional
    ///   alignment domains. Every generated label and its x-prefixed form must retain distinct
    ///   interpretation before lowering.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_label_names_a_standard_tier_only_exactly() {
        for kind in StandardDependentTierKind::ALL {
            assert_eq!(
                DependentTierLabelKind::of(kind.key()),
                DependentTierLabelKind::Standard(*kind)
            );
            // The `x` form is a user-defined tier, never the standard one.
            let custom = format!("x{}", kind.key());
            assert!(matches!(
                DependentTierLabelKind::of(&custom),
                DependentTierLabelKind::UserDefined(label) if label.as_str() == custom
            ));
        }
        for unsupported in ["Mor", "MOR", "foo", "mor2", "x", "x1"] {
            assert_eq!(
                DependentTierLabelKind::of(unsupported),
                DependentTierLabelKind::Unsupported,
                "{unsupported}"
            );
        }
    }

    /// Each lowering places its payload under the variant the tier's own
    /// key names; the model's `kind()` is the independent reading.
    /// Guards: Text lowering selects the enclosing variant identified by its generated kind.
    /// Kind: contract
    /// Not a type: Closed generated tier kinds own exact labels body families and optional
    ///   alignment domains. Plain and bullet-aware body constructors must dispatch their runtime
    ///   kinds to matching model variants.
    /// State: none
    /// Concurrency: none
    #[test]
    fn each_text_tier_lowers_to_the_variant_its_label_names()
    -> Result<(), Box<dyn std::error::Error>> {
        for kind in StandardDependentTierKind::ALL {
            let lowered = match kind.body() {
                StandardTierBody::PlainText(plain) => plain.lower(TextTier::new(
                    Location::Unlocated,
                    RecoveryText::new("text").map_err(|error| format!("nonempty: {error:?}"))?,
                )),
                StandardTierBody::BulletText(bullet) => bullet.lower(
                    Location::Unlocated,
                    BulletContent::from_text("text")
                        .map_err(|error| format!("plain text: {error:?}"))?,
                ),
                StandardTierBody::Mor
                | StandardTierBody::Gra
                | StandardTierBody::Phonology(_)
                | StandardTierBody::Sin
                | StandardTierBody::Wor
                | StandardTierBody::Tim
                | StandardTierBody::Phon(_) => continue,
            };
            assert_eq!(lowered.kind(), kind.key());
        }
        Ok(())
    }

    /// Only the tiers a cross-tier relationship reads have a health domain,
    /// and the unreadable-body wording names the tier without a separator.
    /// Guards: Only tiers consumed by alignment map to a parse-health domain.
    /// Kind: policy
    /// Not a type: Closed generated tier kinds own exact labels body families and optional
    ///   alignment domains. Mor Mod Phoaln and unread text kinds must select the correct dependency
    ///   mapping and diagnostic wording.
    /// State: none
    /// Concurrency: none
    #[test]
    fn text_tiers_have_no_alignment_domain() {
        use StandardDependentTierKind as Kind;
        assert_eq!(Kind::Mor.health_tier(), Some(ParseHealthTier::Mor));
        assert_eq!(Kind::Mod.health_tier(), Some(ParseHealthTier::Mod));
        assert_eq!(
            Kind::Phon(PhonTierKind::Phoaln).health_tier(),
            Some(ParseHealthTier::Phoaln)
        );
        for unread in [Kind::Com, Kind::Eng, Kind::Tim, Kind::Act] {
            assert_eq!(unread.health_tier(), None, "{unread:?}");
        }
        assert_eq!(
            Kind::Gra.unreadable_body_message(),
            "failed to parse %gra tier content"
        );
    }
}
