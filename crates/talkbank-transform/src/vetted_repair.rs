//! One engine for every repair that acts on per-utterance evidence.
//!
//! Dropping a vetted redundant precode ([`crate::redundant_precode`]) and
//! tagging an utterance a reader decided on ([`crate::language_tagging`]) are
//! the same walk: bind the evidence to the exact bytes, take the declaration,
//! visit each utterance with its main-tier line, look up the item at that
//! line, decide, and write through the language writer. That walk is here,
//! once; a repair supplies only its per-utterance decision, as three steps of
//! a [`VettedRepair`]:
//!
//! ```mermaid
//! flowchart TD
//!     U["utterance, its MainTierLine"] --> S{"scope"}
//!     S -->|"Outside: not this repair's"| O["item at the line, if any, stays unmatched"]
//!     S -->|"Passed: this repair's, nothing to do"| P["item at the line taken, nothing reported"]
//!     S -->|"Judged(J)"| J{"judge(J, item at the line)"}
//!     J -->|"Leave(left)"| L["left, reported with its reason"]
//!     J -->|"Untouched: no item, nothing to say"| N["not reported"]
//!     J -->|"Apply(licence)"| A["apply(licence): the writer, consuming it"]
//!     O --> M["after the walk: items no utterance took are reported unmatched"]
//! ```
//!
//! Because the lookup is the [`ItemsByLine`] read once with the evidence,
//! two different items for one utterance were refused there, and every item
//! no utterance takes is reported, for every repair alike. Each repair's
//! licence carries the role proof its writer takes, so no writer can
//! disagree with the decision and nothing re-checks what it did.

use std::collections::BTreeSet;

use talkbank_model::model::{DeclaredLanguagesRef, LanguageDeclarationError, Utterance};

use crate::language_vetting::{ItemsByLine, MainTierLine, VettedEdit, VettedItem};

/// Whether an utterance is a repair's to judge.
pub enum Scope<J> {
    /// Not this repair's utterance: an item at its line was meant for
    /// another utterance, and is reported as unmatched.
    Outside,
    /// This repair's utterance, with nothing to decide (a switching precode
    /// for the redundant-precode repair): its item is taken, nothing is
    /// reported.
    Passed,
    /// This repair's utterance, to be judged with what the scope found.
    Judged(J),
}

/// What a repair decided for one utterance it judged.
pub enum Judgement<Licence, Left> {
    /// Change it, with the licence its writer takes.
    Apply(Licence),
    /// Leave it, with the reason reported.
    Leave(Left),
    /// Nothing recorded for it and nothing to report: for a repair that
    /// acts only where evidence names something (a word), an utterance
    /// with no item is not an utterance left.
    Untouched,
}

/// One repair driven by per-utterance evidence.
pub trait VettedRepair {
    /// The evidence item it reads, one per utterance.
    type Item: VettedItem;
    /// What [`Self::scope`] found in an utterance it judges.
    type Judged<'d>;
    /// Permission to change one utterance, made only by [`Self::judge`].
    type Licence<'d>;
    /// What one change did, for the report.
    type Changed;
    /// Why an utterance was left, for the report.
    type Left;

    /// Whether `utterance` is this repair's, under `declaration`.
    fn scope<'d>(
        &self,
        utterance: &Utterance,
        declaration: DeclaredLanguagesRef<'d>,
    ) -> Scope<Self::Judged<'d>>;

    /// Decide an utterance in scope from what the scope found and the item
    /// recorded at its line.
    fn judge<'d>(
        &self,
        judged: Self::Judged<'d>,
        item: Option<&Self::Item>,
    ) -> Judgement<Self::Licence<'d>, Self::Left>;

    /// Change the utterance the licence was made for, consuming it. The
    /// licence carries whatever of the declaration its writer needs.
    fn apply(&self, licence: Self::Licence<'_>, utterance: &mut Utterance) -> Self::Changed;
}

/// A reported utterance: its line and what happened to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot<T> {
    /// Its main-tier line.
    pub line: MainTierLine,
    /// What happened.
    pub what: T,
}

/// What one repair did to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairOutcome<Changed, Left> {
    /// The utterances changed, in file order.
    pub changed: Vec<Spot<Changed>>,
    /// The utterances judged and left, in file order.
    pub left: Vec<Spot<Left>>,
    /// Lines with an item that no utterance in scope took, in line order:
    /// evidence not applied.
    pub unmatched: Vec<MainTierLine>,
}

/// Run `repair` over the bound file.
///
/// One walk: each utterance is decided and, if licensed, changed in place,
/// so no decision can be paired with the wrong utterance.
///
/// # Errors
/// The file has no single usable `@Languages` declaration; nothing has been
/// changed.
pub fn run_vetted_repair<R: VettedRepair>(
    repair: &R,
    edit: VettedEdit<'_, R::Item>,
) -> Result<RepairOutcome<R::Changed, R::Left>, LanguageDeclarationError> {
    let (model, lines, items) = edit.into_parts();
    // Owned, so the declaration can be read while utterances are edited.
    let declaration = model.document().language_declaration()?.to_owned();
    let declaration = declaration.as_ref();
    let mut outcome = RepairOutcome {
        changed: Vec::new(),
        left: Vec::new(),
        unmatched: Vec::new(),
    };
    let mut taken = BTreeSet::new();
    // `lines` was made from this document before any edit, one per
    // utterance in the same order.
    for (line, utterance) in lines.iter().zip(model.document_mut().utterances_mut()) {
        let judged = match repair.scope(utterance, declaration) {
            Scope::Outside => continue,
            Scope::Passed => {
                taken.insert(line);
                continue;
            }
            Scope::Judged(judged) => judged,
        };
        taken.insert(line);
        match repair.judge(judged, items.get(line)) {
            Judgement::Leave(what) => outcome.left.push(Spot { line, what }),
            Judgement::Untouched => {}
            Judgement::Apply(licence) => outcome.changed.push(Spot {
                line,
                // `edit_tiers` is reached only here, so an utterance left
                // alone keeps its edit metadata.
                what: repair.apply(licence, utterance),
            }),
        }
    }
    outcome.unmatched = unmatched(items, &taken);
    Ok(outcome)
}

/// The keyed lines no utterance took, in line order.
fn unmatched<T>(items: &ItemsByLine<T>, taken: &BTreeSet<MainTierLine>) -> Vec<MainTierLine> {
    items.lines().filter(|line| !taken.contains(line)).collect()
}
