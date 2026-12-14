//! Retrace leaf-kind collection orchestration.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use super::types::{LeafKind, RetraceCheck};
use crate::model::{BracketedItem, ContentStructure, LeafContent, MainTier};

/// Collect leaf classifications and retrace checkpoints from one main tier.
///
/// The returned `LeafKind` stream represents serialized content order; retrace
/// checks store the leaf index each retrace marker follows.
pub fn collect_retrace_checks(main_tier: &MainTier) -> (Vec<LeafKind>, Vec<RetraceCheck>) {
    let mut leaf_kinds = Vec::new();
    let mut retrace_checks = Vec::new();

    for item in &main_tier.content.content {
        collect(item.structure(), &mut leaf_kinds, &mut retrace_checks);
    }

    if !main_tier.content.ending.is_unterminated() {
        leaf_kinds.push(LeafKind::Terminator);
    }

    (leaf_kinds, retrace_checks)
}

/// Collect leaf kinds and retrace checkpoints from one classified item.
///
/// ONE function for both content enums. There were two, one per enum, and the
/// second's docstring said "Behavior mirrors utterance-level collection so
/// nested content and top-level content share identical retrace semantics",
/// which is a comment doing a type's job: sixteen leaf arms in two files that
/// had to agree, bound by nothing but that sentence.
///
/// `ContentStructure` is the parameter, so there is nothing left to mirror,
/// and the spoken/notation split it reads is the model's own.
fn collect(
    structure: ContentStructure<'_>,
    leaf_kinds: &mut Vec<LeafKind>,
    retrace_checks: &mut Vec<RetraceCheck>,
) {
    match structure {
        ContentStructure::Word(_) => leaf_kinds.push(LeafKind::RealContent),
        ContentStructure::Leaf(leaf) => leaf_kinds.push(match leaf.content {
            // An unreadable stretch may hold material; it is not proof of none.
            LeafContent::Pause
            | LeafContent::Spoken
            | LeafContent::Interposed(_)
            | LeafContent::Unreadable(_) => LeafKind::RealContent,
            LeafContent::Freecode(_)
            | LeafContent::InternalBullet(_)
            | LeafContent::Notation
            | LeafContent::OverlapPoint(_)
            | LeafContent::UnderlineBegin(_)
            | LeafContent::UnderlineEnd(_) => LeafKind::NonRealContent,
        }),
        ContentStructure::Group(group) => {
            collect_enclosed(
                group.content().content.as_slice(),
                leaf_kinds,
                retrace_checks,
            );
        }
        ContentStructure::Retrace(retrace) => {
            collect_enclosed(retrace.inner().content.items(), leaf_kinds, retrace_checks);
            retrace_checks.push(RetraceCheck {
                // The marker's own bytes when recorded; otherwise the whole
                // retrace as the wrapper locates it (annotations included),
                // a wider but true location, or unlocated, which suppresses
                // the label. Never an invented offset.
                marker_location: retrace.inner().marker_location.or(retrace.location()),
                after_leaf_index: leaf_kinds.len(),
            });
        }
    }
}

/// Depth-first over enclosed content, preserving transcript order so leaf
/// indices stay compatible with retrace rendering and validation.
fn collect_enclosed(
    content: &[BracketedItem],
    leaf_kinds: &mut Vec<LeafKind>,
    retrace_checks: &mut Vec<RetraceCheck>,
) {
    for item in content {
        collect(item.structure(), leaf_kinds, retrace_checks);
    }
}
