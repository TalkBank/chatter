//! Which standard tier each generated dependent-tier node type is.
//!
//! The grammar gives every standard tier its own node type. The shared model
//! names tiers with `StandardDependentTierKind`, and everything that follows
//! from a tier's identity (its alignment domain, the wording of an unreadable
//! body, the variant a text tier is stored as) is asked of that kind. This
//! table is the one place the backend says which node type is which kind;
//! every other site reads [`StandardTierNode::TIER`] from the node it holds,
//! so no site can pair a node with another tier's kind.

use crate::generated_views::{
    ActDependentTierNode, AddDependentTierNode, AltDependentTierNode, CodDependentTierNode,
    CohDependentTierNode, ComDependentTierNode, DefDependentTierNode, EngDependentTierNode,
    ErrDependentTierNode, ExpDependentTierNode, FacDependentTierNode, FloDependentTierNode,
    GlsDependentTierNode, GpxDependentTierNode, GraDependentTierNode, IntDependentTierNode,
    ModDependentTierNode, ModsylDependentTierNode, MorDependentTierNode, OrtDependentTierNode,
    ParDependentTierNode, PhoDependentTierNode, PhoalnDependentTierNode, PhointDependentTierNode,
    PhosylDependentTierNode, SinDependentTierNode, SitDependentTierNode, SourceBound,
    SpaDependentTierNode, TimDependentTierNode, WorDependentTierNode,
};
use crate::parser::typed_cst::BoundKind;
use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
use talkbank_model::generated::phon_tier_labels::PhonTierKind;

/// A generated node type that is one standard tier.
///
/// The custom `%x` tier and the grammar's unsupported catch-all are not
/// standard tiers and do not implement this.
pub(crate) trait StandardTierNode {
    /// The standard tier this node type is.
    const TIER: StandardDependentTierKind;
}

/// The tier a source-bound node is, read from its type.
pub(crate) fn standard_tier_of<'tree, T>(_: SourceBound<'tree, '_, T>) -> StandardDependentTierKind
where
    T: StandardTierNode + BoundKind<'tree>,
{
    T::TIER
}

/// One row per node type: the whole table.
macro_rules! standard_tier_nodes {
    ($( $node:ident => $kind:expr; )+) => {
        $(
            impl StandardTierNode for $node<'_> {
                const TIER: StandardDependentTierKind = $kind;
            }
        )+
    };
}

standard_tier_nodes! {
    MorDependentTierNode => StandardDependentTierKind::Mor;
    GraDependentTierNode => StandardDependentTierKind::Gra;
    PhoDependentTierNode => StandardDependentTierKind::Pho;
    ModDependentTierNode => StandardDependentTierKind::Mod;
    SinDependentTierNode => StandardDependentTierKind::Sin;
    WorDependentTierNode => StandardDependentTierKind::Wor;
    ActDependentTierNode => StandardDependentTierKind::Act;
    AddDependentTierNode => StandardDependentTierKind::Add;
    CodDependentTierNode => StandardDependentTierKind::Cod;
    ComDependentTierNode => StandardDependentTierKind::Com;
    ExpDependentTierNode => StandardDependentTierKind::Exp;
    GpxDependentTierNode => StandardDependentTierKind::Gpx;
    IntDependentTierNode => StandardDependentTierKind::Int;
    SitDependentTierNode => StandardDependentTierKind::Sit;
    SpaDependentTierNode => StandardDependentTierKind::Spa;
    AltDependentTierNode => StandardDependentTierKind::Alt;
    CohDependentTierNode => StandardDependentTierKind::Coh;
    DefDependentTierNode => StandardDependentTierKind::Def;
    EngDependentTierNode => StandardDependentTierKind::Eng;
    ErrDependentTierNode => StandardDependentTierKind::Err;
    FacDependentTierNode => StandardDependentTierKind::Fac;
    FloDependentTierNode => StandardDependentTierKind::Flo;
    GlsDependentTierNode => StandardDependentTierKind::Gls;
    OrtDependentTierNode => StandardDependentTierKind::Ort;
    ParDependentTierNode => StandardDependentTierKind::Par;
    TimDependentTierNode => StandardDependentTierKind::Tim;
    ModsylDependentTierNode => StandardDependentTierKind::Phon(PhonTierKind::Modsyl);
    PhosylDependentTierNode => StandardDependentTierKind::Phon(PhonTierKind::Phosyl);
    PhoalnDependentTierNode => StandardDependentTierKind::Phon(PhonTierKind::Phoaln);
    PhointDependentTierNode => StandardDependentTierKind::Phon(PhonTierKind::Phoint);
}

#[cfg(test)]
mod tests {
    use super::{BoundKind, StandardTierNode};
    use crate::generated_views::*;
    use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;

    /// Each row names the tier whose label the grammar's rule name carries
    /// (`<label>_dependent_tier`), and the rows cover the model's whole
    /// standard population. This is the independent check of the table: the
    /// rule names are the grammar's, the keys the model's.
    /// Guards: Every standard tier registry entry matches its generated node name.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. The generated wrapper registry and CHAT
    ///   tier spelling table are independent artifacts whose thirty correspondences need
    ///   observation.
    /// State: none
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn every_standard_tier_has_the_node_its_rule_name_carries() {
        fn row<'tree, T: StandardTierNode + BoundKind<'tree>>()
        -> (&'static str, StandardDependentTierKind) {
            (T::KIND.name, T::TIER)
        }
        let rows = [
            row::<MorDependentTierNode<'_>>(),
            row::<GraDependentTierNode<'_>>(),
            row::<PhoDependentTierNode<'_>>(),
            row::<ModDependentTierNode<'_>>(),
            row::<SinDependentTierNode<'_>>(),
            row::<WorDependentTierNode<'_>>(),
            row::<ActDependentTierNode<'_>>(),
            row::<AddDependentTierNode<'_>>(),
            row::<CodDependentTierNode<'_>>(),
            row::<ComDependentTierNode<'_>>(),
            row::<ExpDependentTierNode<'_>>(),
            row::<GpxDependentTierNode<'_>>(),
            row::<IntDependentTierNode<'_>>(),
            row::<SitDependentTierNode<'_>>(),
            row::<SpaDependentTierNode<'_>>(),
            row::<AltDependentTierNode<'_>>(),
            row::<CohDependentTierNode<'_>>(),
            row::<DefDependentTierNode<'_>>(),
            row::<EngDependentTierNode<'_>>(),
            row::<ErrDependentTierNode<'_>>(),
            row::<FacDependentTierNode<'_>>(),
            row::<FloDependentTierNode<'_>>(),
            row::<GlsDependentTierNode<'_>>(),
            row::<OrtDependentTierNode<'_>>(),
            row::<ParDependentTierNode<'_>>(),
            row::<TimDependentTierNode<'_>>(),
            row::<ModsylDependentTierNode<'_>>(),
            row::<PhosylDependentTierNode<'_>>(),
            row::<PhoalnDependentTierNode<'_>>(),
            row::<PhointDependentTierNode<'_>>(),
        ];
        for (rule, tier) in rows {
            assert_eq!(rule, format!("{}_dependent_tier", tier.key()));
        }
        for kind in StandardDependentTierKind::ALL {
            assert!(
                rows.iter().any(|(_, tier)| tier == kind),
                "no node type for {kind:?}"
            );
        }
    }
}
