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

use crate::language_vetting::{
    ItemsByLine, MainTierLine, UnlocatedUtterance, UtteranceAtLine, VettedItem, utterances_at_lines,
};
use crate::source_edit::{Editing, SourceBoundEdit, Vetted};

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
///
/// Scope and judgement may inspect the draft but must have no external
/// effects. Only apply runs after all targets have passed source admission.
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

/// The edited draft and the report from applying its admitted repair.
pub struct CompletedVettedRepair<'source, Origin, R: VettedRepair> {
    draft: SourceBoundEdit<'source, Origin, Editing>,
    outcome: RepairOutcome<R::Changed, R::Left>,
}

impl<'source, Origin, R: VettedRepair> CompletedVettedRepair<'source, Origin, R> {
    /// Take the draft for publication and the outcome for reporting.
    pub fn into_parts(
        self,
    ) -> (
        SourceBoundEdit<'source, Origin, Editing>,
        RepairOutcome<R::Changed, R::Left>,
    ) {
        (self.draft, self.outcome)
    }
}

/// A vetted repair refused the draft before applying any changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VettedRepairRefusal {
    /// An utterance has no source line.
    #[error(transparent)]
    Unlocated(#[from] UnlocatedUtterance),
    /// The file has no usable language declaration.
    #[error(transparent)]
    Declaration(#[from] LanguageDeclarationError),
}

struct LicensedUtterance<'edit, L> {
    target: UtteranceAtLine<&'edit mut Utterance>,
    licence: L,
}

/// A complete source walk has admitted every location. The plan holds
/// only the mutable targets needed for licensed changes.
struct PreparedRepairs<'edit, 'declaration, R: VettedRepair> {
    pending: Vec<LicensedUtterance<'edit, R::Licence<'declaration>>>,
    left: Vec<Spot<R::Left>>,
    unmatched: Vec<MainTierLine>,
}

impl<R: VettedRepair> PreparedRepairs<'_, '_, R> {
    fn apply(self, repair: &R) -> RepairOutcome<R::Changed, R::Left> {
        let changed = self
            .pending
            .into_iter()
            .map(|LicensedUtterance { target, licence }| Spot {
                line: target.line(),
                what: repair.apply(licence, target.into_utterance()),
            })
            .collect();
        RepairOutcome {
            changed,
            left: self.left,
            unmatched: self.unmatched,
        }
    }
}

/// Run `repair` over the bound file.
///
/// One walk locates and judges each utterance. A licence stays with its
/// exclusive target, and all locations must pass before any edit is applied.
///
/// # Errors
/// An utterance has no source location, or the file lacks a usable
/// `@Languages` declaration. Neither refusal changes the draft.
pub fn run_vetted_repair<'source, Origin, R: VettedRepair>(
    repair: &R,
    edit: SourceBoundEdit<'source, Origin, Vetted<'_, R::Item>>,
) -> Result<CompletedVettedRepair<'source, Origin, R>, VettedRepairRefusal> {
    let (mut draft, items) = edit.into_vetted();
    let outcome = apply_vetted(repair, &mut draft, items)?;
    Ok(CompletedVettedRepair { draft, outcome })
}

fn apply_vetted<Origin, R: VettedRepair>(
    repair: &R,
    draft: &mut SourceBoundEdit<'_, Origin, Editing>,
    items: &ItemsByLine<R::Item>,
) -> Result<RepairOutcome<R::Changed, R::Left>, VettedRepairRefusal> {
    let (source, model) = draft.source_and_model_mut();
    // Owned, so the declaration can be read while utterances are edited.
    let declaration = model
        .document()
        .language_declaration()
        .map(|d| d.to_owned());
    let mut targets = utterances_at_lines(model.document_mut().utterances_mut(), source);
    let declaration = match declaration {
        Ok(declaration) => declaration,
        Err(error) => {
            // Keep the parser defect's precedence over a declaration refusal.
            targets.try_for_each(|target| target.map(drop))?;
            return Err(error.into());
        }
    };
    Ok(prepare_repairs(repair, targets, declaration.as_ref(), items)?.apply(repair))
}

fn prepare_repairs<'edit, 'declaration, R: VettedRepair>(
    repair: &R,
    targets: impl Iterator<Item = Result<UtteranceAtLine<&'edit mut Utterance>, UnlocatedUtterance>>,
    declaration: DeclaredLanguagesRef<'declaration>,
    items: &ItemsByLine<R::Item>,
) -> Result<PreparedRepairs<'edit, 'declaration, R>, UnlocatedUtterance> {
    let mut pending = Vec::new();
    let mut left = Vec::new();
    let mut taken = BTreeSet::new();
    for target in targets {
        let target = target?;
        let line = target.line();
        let Some(item) = items.get(line) else {
            match repair.unevidenced() {
                Unevidenced::Left(reason) => {
                    match repair.scope(target.borrow_utterance(), declaration) {
                        Scope::Judged(judged) => left.push(Spot {
                            line,
                            what: reason(judged),
                        }),
                        Scope::Outside | Scope::Passed => {}
                    }
                }
                Unevidenced::NotLookedAt => {}
            }
            continue;
        };
        let judged = match repair.scope(target.borrow_utterance(), declaration) {
            Scope::Outside => continue,
            Scope::Passed => {
                taken.insert(line);
                continue;
            }
            Scope::Judged(judged) => judged,
        };
        taken.insert(line);
        match repair.judge(judged, item) {
            Judgement::Leave(what) => left.push(Spot { line, what }),
            Judgement::Apply(licence) => pending.push(LicensedUtterance { target, licence }),
        }
    }
    Ok(PreparedRepairs {
        pending,
        left,
        unmatched: items.lines().filter(|line| !taken.contains(line)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redundant_precode::{DropRedundantPrecodes, VettedPrecode};
    use crate::test_support::{REDUNDANT_PRECODE_SOURCE as SOURCE, render, repair_input};

    /// Guards: A late unlocated utterance prevents an earlier licensed edit
    /// from changing the source.
    /// Kind: boundary
    /// Not a type: A parsed model can reach the repair boundary with location
    /// metadata missing. The location-only fault of the last utterance tests
    /// the refusal after a proposal has already been made for the first one.
    /// State: Native parsing of authored CHAT, local edit and line-keyed evidence.
    /// Concurrency: All state belongs to this test.
    #[test]
    fn late_missing_location_prevents_earlier_licensed_repair() {
        let items = [r#"{"line":6,"code":"spa","evidence":"confirmed"}"#.to_owned()];
        let (draft, evidence) = repair_input::<VettedPrecode>(SOURCE, &items);
        let bound = draft.bind(&evidence).expect("the source has evidence");
        let (mut draft, items) = bound.into_vetted();
        draft
            .model_mut()
            .utterances_mut()
            .next_back()
            .expect("authored last utterance")
            .edit_tiers()
            .main
            .location = talkbank_model::Location::Unlocated;
        assert!(matches!(
            apply_vetted(&DropRedundantPrecodes, &mut draft, items),
            Err(VettedRepairRefusal::Unlocated(_))
        ));
        assert_eq!(render(draft.model_mut()), SOURCE);
    }
}
