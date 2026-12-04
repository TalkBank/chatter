//! One engine for every repair that acts on per-utterance evidence.
//!
//! Dropping a vetted redundant precode ([`crate::redundant_precode`]) and
//! tagging an utterance a reader decided on ([`crate::language_tagging`]) are
//! the same walk: bind the evidence to the exact bytes, take the declaration,
//! visit each utterance with its main-tier line, look up the item at that
//! line, decide, and write through the language writer. That walk is here,
//! once; a repair supplies only its per-utterance decision, as four steps of
//! a [`VettedRepair`]:
//!
//! ```mermaid
//! flowchart TD
//!     U["utterance, its MainTierLine"] --> I{"item at the line?"}
//!     I -->|"none"| E{"unevidenced: the repair's own policy"}
//!     E -->|"Left: scope; if Judged, left with the policy's reason"| L
//!     E -->|"NotLookedAt"| N["not walked, not reported"]
//!     I -->|"item"| S{"scope"}
//!     S -->|"Outside: not this repair's"| O["item stays unmatched"]
//!     S -->|"Passed: this repair's, nothing to do"| P["item taken, nothing reported"]
//!     S -->|"Judged(J)"| J{"judge(J, item)"}
//!     J -->|"Leave(left)"| L["left, reported with its reason"]
//!     J -->|"Apply(licence)"| A["apply(licence): the writer, consuming it"]
//!     O --> M["after the walk: items no utterance took are reported unmatched"]
//! ```
//!
//! The item is looked up once, by the engine, so no repair sees a missing
//! item: an utterance without one goes to the repair's
//! [`VettedRepair::unevidenced`] policy, which every repair states (one in
//! scope is reported left, unvetted or unread; or, for a repair that acts
//! only where evidence names something, it is not looked at at all), and
//! the judge always has an item. Because the lookup is the [`ItemsByLine`] read once
//! with the evidence, two different items for one utterance were refused
//! there, and every item no utterance takes is reported, for every repair
//! alike. Each repair's licence carries the role proof its writer takes, so
//! no writer can disagree with the decision and nothing re-checks what it
//! did.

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
}

/// What the engine does with an utterance that has no evidence item at its
/// line: each repair's own policy ([`VettedRepair::unevidenced`]).
pub enum Unevidenced<R: VettedRepair + ?Sized> {
    /// Scope it; one this repair judges is reported left, with the reason
    /// this makes from what the scope found (not vetted, not read).
    Left(for<'d, 'u> fn(R::Judged<'d, 'u>) -> R::Left),
    /// Do not look at it: a repair that acts only where evidence names
    /// something reports nothing about an utterance without any.
    NotLookedAt,
}

/// One repair driven by per-utterance evidence.
pub trait VettedRepair {
    /// The evidence item it reads, one per utterance.
    type Item: VettedItem;
    /// What [`Self::scope`] found in an utterance it judges: it may borrow
    /// the declaration (`'d`) and the utterance (`'u`). The licence borrows
    /// only the declaration, so the utterance is free to be changed once the
    /// judge has decided.
    type Judged<'d, 'u>;
    /// Permission to change one utterance, made only by [`Self::judge`].
    type Licence<'d>;
    /// What one change did, for the report.
    type Changed;
    /// Why an utterance was left, for the report.
    type Left;

    /// Whether `utterance`, which has an item at its line, is this
    /// repair's, under `declaration`.
    fn scope<'d, 'u>(
        &self,
        utterance: &'u Utterance,
        declaration: DeclaredLanguagesRef<'d>,
    ) -> Scope<Self::Judged<'d, 'u>>;

    /// What the engine does with an utterance that has no item at its
    /// line. Every repair states it, so no step re-checks a missing item.
    fn unevidenced(&self) -> Unevidenced<Self>;

    /// Decide an utterance in scope from what the scope found and the item
    /// recorded at its line.
    fn judge<'d, 'u>(
        &self,
        judged: Self::Judged<'d, 'u>,
        item: &Self::Item,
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
        let Some(item) = items.get(line) else {
            match repair.unevidenced() {
                Unevidenced::Left(reason) => match repair.scope(utterance, declaration) {
                    Scope::Judged(judged) => outcome.left.push(Spot {
                        line,
                        what: reason(judged),
                    }),
                    Scope::Outside | Scope::Passed => {}
                },
                Unevidenced::NotLookedAt => {}
            }
            continue;
        };
        let judged = match repair.scope(utterance, declaration) {
            Scope::Outside => continue,
            Scope::Passed => {
                taken.insert(line);
                continue;
            }
            Scope::Judged(judged) => judged,
        };
        taken.insert(line);
        match repair.judge(judged, item) {
            Judgement::Leave(what) => outcome.left.push(Spot { line, what }),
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
