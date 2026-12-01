//! Source-specific overlap claims layered on already validated reference models.
#![allow(clippy::expect_used, clippy::panic)]

use std::path::Path;

use talkbank_model::model::ChatFile;
use talkbank_model::model::overlaps::{BottomStatus, FileOverlaps, PairingEvidence, TopStatus};

use super::Roundtripped;

pub(super) enum OverlapClaim {
    IndexedSiblings,
    TimedOnsets,
    Empty,
}

impl OverlapClaim {
    pub(super) fn for_fixture(path: &Path) -> Option<Self> {
        if path.ends_with("ca/overlap-siblings.cha") {
            Some(Self::IndexedSiblings)
        } else if path.ends_with("ca/overlap-onsets.cha") {
            Some(Self::TimedOnsets)
        } else if path.ends_with("core/basic-conversation.cha") {
            Some(Self::Empty)
        } else {
            None
        }
    }

    pub(super) fn check(self, tree: &Roundtripped<'_>, native: &Roundtripped<'_>, source: &str) {
        match self {
            Self::IndexedSiblings => {
                assert!(
                    tree.original.diagnostics().is_empty(),
                    "{:?}",
                    tree.original.diagnostics()
                );
                assert!(
                    native.original.diagnostics().is_empty(),
                    "{:?}",
                    native.original.diagnostics()
                );
                assert_eq!(tree.chat, source);
                assert_eq!(native.chat, source);
                let relation = FileOverlaps::of(tree.original.document());
                assert_eq!(relation, FileOverlaps::of(native.original.document()));
                check_indexed_siblings(&relation);
            }
            Self::TimedOnsets => check_utterance_timing(tree.original.document()),
            Self::Empty => assert!(FileOverlaps::of(tree.original.document()).is_empty()),
        }
    }
}

fn check_indexed_siblings(relation: &FileOverlaps) {
    // Independent source-order expectations: (utterance of each bottom, the
    // utterance of the top it answers), all by index.
    let answered: Vec<_> = relation
        .bottoms()
        .iter()
        .map(|bottom| match bottom.status() {
            BottomStatus::Settled {
                top,
                evidence: PairingEvidence::Indexed(_),
            } => {
                let turns = (
                    bottom.opening().facts().utterance().raw(),
                    relation.top(*top).opening().facts().utterance().raw(),
                );
                (turns, *top)
            }
            other @ (BottomStatus::Settled { .. }
            | BottomStatus::Proposed { .. }
            | BottomStatus::Unresolved(_)) => {
                panic!("every sibling bottom is indexed and settled: {other:?}")
            }
        })
        .collect();
    assert!(
        answered.iter().map(|(turns, _)| *turns).eq([
            (1, 0),
            (1, 0),
            (2, 0),
            (4, 3),
            (6, 5),
            (6, 5)
        ]),
        "sibling turn assignments: {answered:?}",
    );
    assert!(
        answered
            .iter()
            .take(2)
            .map(|(_, id)| *id)
            .eq(relation.top_ids().take(2)),
        "same-turn siblings answered in source order",
    );
    assert!(
        relation
            .tops()
            .iter()
            .all(|top| matches!(top.status(), TopStatus::Settled(_)))
    );
    assert!(relation.stray_ends().is_empty());
    let timed = relation
        .tops()
        .iter()
        .filter(|top| top.opening().facts().utterance_timing().is_some())
        .count();
    assert_eq!(timed, 3, "three tops sit on timed utterances");
}

fn check_utterance_timing(file: &ChatFile) {
    let overlaps = FileOverlaps::of(file);
    let utterances: Vec<_> = file.utterances().collect();
    let mut timed = 0;
    for top in overlaps.tops() {
        let facts = top.opening().facts();
        let utterance = utterances[facts.utterance().raw()];
        assert_eq!(facts.utterance_location(), utterance.main.location);
        assert_eq!(facts.speaker(), &utterance.main.speaker);
        let bullet = utterance
            .main
            .content
            .bullet
            .as_ref()
            .and_then(talkbank_model::BulletState::as_parsed)
            .map(|bullet| bullet.timing);
        assert_eq!(facts.utterance_timing(), bullet);
        timed += usize::from(bullet.is_some());
    }
    assert!(
        timed > 0,
        "onsets retain actual timing from their utterances"
    );
}
