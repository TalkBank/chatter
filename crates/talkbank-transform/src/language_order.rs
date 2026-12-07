//! Set a file's `@Languages` to the order a person decided, and change
//! nothing else.
//!
//! # What a header-only reorder means
//!
//! In CHAT the first `@Languages` code is the language of every utterance
//! without a `[- code]` precode, and a bare `@s` (or `<...> [@s]`) switches
//! between the first two codes. Reordering the header therefore changes
//! what the file claims without changing a byte of its utterances: every
//! unmarked utterance is now claimed to be in the new first language, and a
//! bare `@s` can resolve to another language. That is the question
//! `chatter-languages --format orders` assesses ("the wrongness of words if
//! the header were flipped"), and this is the edit a person makes once they
//! have decided: the header line, and only the header line.
//!
//! So unlike `primary_language` it removes no precode (one naming the new
//! primary is now redundant, W780, and is counted for
//! `drop-redundant-precodes`, which removes only those a detector
//! confirmed), and it touches no `@ID` line or explicit `@s:code` marker.
//!
//! # The decision, bound to bytes
//!
//! Decisions travel as `order_decision` JSON lines
//! ([`OrderDecision`]), each bound to the BLAKE3 digest of the bytes that
//! were assessed, like the reading decisions of
//! [`crate::language_tagging`]. [`OrderDecisions::read`] keys them by
//! digest and refuses two different decisions for the same bytes;
//! [`crate::source_edit::SourceBoundEdit::bind_order`] is the only way to
//! pair a fresh draft with its decision ([`Decided`]), and
//! [`reorder_languages`] is the only edit of one.
//!
//! ```mermaid
//! flowchart TD
//!     D["order_decision lines"] -->|"OrderDecisions::read: keyed by digest, conflicts refused"| K["OrderDecisions"]
//!     S["Fresh source-bound draft"] -->|"bind_order: digest of the bytes"| E["Decided draft"]
//!     K --> E
//!     S -.->|"no decision for these bytes"| U["Undecided: file refused"]
//!     E -->|"reorder_languages"| P{"Permutation::of"}
//!     P -.->|"not the declared codes"| R["refused, unchanged"]
//!     P -->|"same order"| A["AlreadyInOrder"]
//!     P -->|"a bare @s would mean nothing (E248)"| R
//!     P -->|"replace_language_declaration"| O["Reordered: header line only"]
//! ```
//!
//! # Refused, not repaired
//!
//! A decided order that is not exactly the declared codes in another order
//! is refused: a code added, dropped or repeated would be a relabel, not a
//! reorder. An order under which a word marked by a bare `@s` would resolve
//! to no language (its utterance is in a code that is now third or later,
//! E248) is refused too: the word would lose its language, which only a
//! person writing `@s:code` can settle. A redundant precode (W780) is not a
//! refusal: the precode still names its utterance's language.

use std::collections::HashMap;
use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use talkbank_model::ChatFileEdit;
use talkbank_model::model::{
    ChatFile, DeclaredLanguages, DeclaredLanguagesRef, LanguageCode, LanguageDeclarationError,
    NonEmptyVec, ShortcutImpact,
};

use crate::language_tagging::Reason;
use crate::language_vetting::{EvidenceRecord, SourceDigest, VettingReadError, read_by_digest};
use crate::source_edit::{Decided, Editing, SourceBoundEdit};

/// One person's decision about one transcript's `@Languages` order: the
/// `order_decision` evidence record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderDecision {
    /// The transcript's path, for a person; never a lookup key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The digest of the bytes that were assessed.
    pub source: SourceDigest,
    /// The decided order: the declared codes, each in its new place.
    pub order: NonEmptyVec<LanguageCode>,
    /// Why, in the decider's words.
    pub reason: Reason,
}

/// What was decided for one file, without where the decision was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecidedOrder {
    order: NonEmptyVec<LanguageCode>,
    reason: Reason,
}

impl DecidedOrder {
    /// The decided order.
    #[must_use]
    pub const fn order(&self) -> &NonEmptyVec<LanguageCode> {
        &self.order
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> &Reason {
        &self.reason
    }
}

/// The order decisions of an evidence file, by the digest of the bytes each
/// was made on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderDecisions(HashMap<SourceDigest, DecidedOrder>);

impl OrderDecisions {
    /// The record type, for messages.
    pub const FORMAT: &'static str = "order_decision";

    /// Read every line of `text`, keeping the `order_decision` records.
    ///
    /// # Errors
    /// The first line that is not an evidence record (a blank reason or an
    /// empty order among them), a second, different decision for the same
    /// bytes, or a text with no `order_decision` record at all.
    pub fn read(text: &str) -> Result<Self, VettingReadError> {
        read_by_digest(text, Self::FORMAT, |record, _| {
            Ok(match record {
                EvidenceRecord::OrderDecision(OrderDecision {
                    file: _,
                    source,
                    order,
                    reason,
                }) => Some((source, DecidedOrder { order, reason })),
                EvidenceRecord::Precodes(_)
                | EvidenceRecord::Unmarked(_)
                | EvidenceRecord::Orders(_)
                | EvidenceRecord::Shortcuts(_)
                | EvidenceRecord::ReadDecisions(_)
                | EvidenceRecord::WordDecisions(_)
                | EvidenceRecord::File(_)
                | EvidenceRecord::Summary(_) => None,
            })
        })
        .map(Self)
    }

    /// The decision made on the bytes `source`, if any.
    #[must_use]
    pub fn of(&self, source: &str) -> Option<&DecidedOrder> {
        self.0.get(&SourceDigest::of(source))
    }
}

/// The evidence file holds no decision for these exact bytes: never
/// decided, or changed since.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("no order decision for these bytes (never decided, or changed since)")]
pub struct Undecided;

/// Proof that a decided order holds exactly the declared codes, each as
/// often as declared, possibly in another order. The only source of the
/// declaration [`reorder_languages`] writes.
struct Permutation<'d>(DeclaredLanguagesRef<'d>);

impl<'d> Permutation<'d> {
    /// `decided` as a reordering of `declared`.
    fn of(
        declared: DeclaredLanguagesRef<'_>,
        decided: &'d NonEmptyVec<LanguageCode>,
    ) -> Result<Self, ReorderRefusal> {
        // A multiset comparison: each declared code counts up, each decided
        // code down, and a permutation leaves every count at zero.
        let mut balance: HashMap<&LanguageCode, isize> = HashMap::new();
        for code in declared.iter() {
            *balance.entry(code).or_default() += 1;
        }
        for code in decided.iter() {
            *balance.entry(code).or_default() -= 1;
        }
        match balance.values().all(|count| *count == 0) {
            true => Ok(Self(DeclaredLanguagesRef::from_non_empty(decided))),
            false => Err(ReorderRefusal::NotAPermutation {
                declared: declared.to_owned(),
                decided: decided.clone(),
            }),
        }
    }
}

/// What a decided order did to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReorderOutcome {
    /// The header already lists the codes in the decided order.
    AlreadyInOrder,
    /// The header now lists them in the decided order.
    Reordered(ReorderStats),
}

/// What a reorder changed in what the file claims, counted with the model's
/// own resolver before and after; its bytes changed only on the
/// `@Languages` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderStats {
    /// The order the file had.
    pub before: DeclaredLanguages,
    /// The decision applied.
    pub decided: DecidedOrder,
    /// Utterances now claimed to be in another language: those without a
    /// precode, when the first code changed.
    pub utterances_relabelled: usize,
    /// `[- code]` precodes that now name the first language (W780), kept.
    pub precodes_now_redundant: usize,
    /// Words marked by a bare `@s` or inside a `<...> [@s]` span that now
    /// resolve to a different language.
    pub shortcut_words_reinterpreted: usize,
}

/// Why a decided order was not applied. Nothing is written.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReorderRefusal {
    /// The file has no single usable `@Languages` declaration.
    #[error(transparent)]
    Declaration(#[from] LanguageDeclarationError),
    /// The decided order is not the declared codes reordered.
    #[error(
        "the decided order {} is not a reordering of the declared {}",
        listed(decided.iter()),
        listed(declared.iter())
    )]
    NotAPermutation {
        /// The codes as declared.
        declared: DeclaredLanguages,
        /// The codes as decided.
        decided: NonEmptyVec<LanguageCode>,
    },
    /// Under the decided order this many words marked by a bare `@s` would
    /// resolve to no language (E248).
    #[error(
        "under the decided order {words} word(s) marked by a bare @s would resolve to no \
         language (E248): their utterance's language is not among the first two; mark them \
         @s:code first"
    )]
    LeavesShortcutsUnresolved {
        /// How many.
        words: NonZeroUsize,
    },
}

/// Codes as a person reads them in `@Languages`: `spa, cat, eng`.
pub fn listed<'a>(codes: impl Iterator<Item = &'a LanguageCode>) -> String {
    codes
        .map(LanguageCode::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Write the decided order as the file's `@Languages`, and nothing else.
///
/// Every refusal is decided before the one mutation and changes nothing.
///
/// # Errors
/// [`ReorderRefusal::Declaration`] when the file has no usable declaration,
/// [`ReorderRefusal::NotAPermutation`] when the decided codes are not the
/// declared ones, [`ReorderRefusal::LeavesShortcutsUnresolved`] when a word
/// marked by a bare `@s` would lose its language.
pub fn reorder_languages<'source, Origin>(
    edit: SourceBoundEdit<'source, Origin, Decided<'_>>,
) -> Result<(SourceBoundEdit<'source, Origin, Editing>, ReorderOutcome), ReorderRefusal> {
    let (mut draft, decided) = edit.into_decided();
    let outcome = apply_order(draft.model_mut(), decided)?;
    Ok((draft, outcome))
}

fn apply_order(
    model: &mut ChatFileEdit,
    decided: &DecidedOrder,
) -> Result<ReorderOutcome, ReorderRefusal> {
    let chat_file = model.document_mut();
    let before = chat_file.language_declaration()?;
    let Permutation(after) = Permutation::of(before, &decided.order)?;
    if before.iter().eq(after.iter()) {
        return Ok(ReorderOutcome::AlreadyInOrder);
    }
    // Resolved before the edit, while the file still reads under `before`.
    let effect = Effect::of(chat_file, before, after)?;
    let before = before.to_owned();
    chat_file.replace_language_declaration(after)?;
    Ok(ReorderOutcome::Reordered(ReorderStats {
        before,
        decided: decided.clone(),
        utterances_relabelled: effect.utterances_relabelled,
        precodes_now_redundant: effect.precodes_now_redundant,
        shortcut_words_reinterpreted: effect.shortcut_words_reinterpreted,
    }))
}

/// What reading the file under `after` instead of `before` changes, per
/// utterance, by the model's own resolver.
struct Effect {
    utterances_relabelled: usize,
    precodes_now_redundant: usize,
    shortcut_words_reinterpreted: usize,
}

impl Effect {
    fn of(
        chat_file: &ChatFile,
        before: DeclaredLanguagesRef<'_>,
        after: DeclaredLanguagesRef<'_>,
    ) -> Result<Self, ReorderRefusal> {
        let mut effect = Self {
            utterances_relabelled: 0,
            precodes_now_redundant: 0,
            shortcut_words_reinterpreted: 0,
        };
        let mut lost = 0;
        for utterance in chat_file.utterances() {
            let impact = utterance.compare_language_declarations(before, after);
            effect.utterances_relabelled += usize::from(impact.baseline_changed());
            effect.precodes_now_redundant += usize::from(impact.precode_repeats_primary());
            match impact.shortcuts() {
                ShortcutImpact::Unchanged => {}
                ShortcutImpact::Reinterpreted(words) => {
                    effect.shortcut_words_reinterpreted += words.get();
                }
                ShortcutImpact::Lost(words) => lost += words.get(),
            }
        }
        match NonZeroUsize::new(lost) {
            Some(words) => Err(ReorderRefusal::LeavesShortcutsUnresolved { words }),
            None => Ok(effect),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, parse, render};

    // Test state language-order-embedded-bytes: authored CHAT bytes embedded in the test are
    // parsed by the native Tree-sitter parser into an owned editable model; nothing touches disk
    // or the network.

    // Test concurrency language-order-owned-models: every test parses its own copy of immutable
    // embedded bytes and owns the resulting model and decisions, so no state is shared.

    /// Spanish, Catalan and English declared; untagged lines English. A
    /// `[- cat]` utterance holds a bare `@s` (Catalan is second, so it
    /// switches to Spanish) and a `[- eng]` precode switches away from the
    /// Spanish in force.
    const SOURCE: &str = "@UTF8\n@Begin\n@Languages:\tspa, cat, eng\n\
        @Participants:\tCHI Target_Child\n@ID:\tspa|test|CHI|||||Target_Child|||\n\
        *CHI:\tI want the ball .\n*CHI:\t[- cat] el gos és petit@s .\n\
        *CHI:\t[- eng] look at the dog .\n@End\n";

    /// Admit an order using the decision format consumed by the command.
    fn decision(source: &str, order: &[&str]) -> DecidedOrder {
        let record = serde_json::json!({
            "type": "order_decision",
            "source": SourceDigest::of(source).to_string(),
            "order": order,
            "reason": "the untagged lines are English",
        });
        let decisions = OrderDecisions::read(&record.to_string()).expect("a decision");
        decisions.of(source).expect("decided bytes").clone()
    }

    /// Guards: the same order is an unchanged success; an order that drops, adds or repeats a
    ///   code is refused; an order that puts the `[- cat]` utterance's
    ///   language third, so its bare `@s` would mean nothing (E248), is refused with the word
    ///   count; a refusal leaves the model unchanged.
    /// Kind: policy
    /// Not a type: whether an order is a permutation of a particular header, and which words a
    ///   particular order leaves unresolved, are decided against the file's own declaration
    ///   and content at run time; the decision is admitted without the file.
    /// State: [language-order-embedded-bytes]
    /// Concurrency: [language-order-owned-models]
    #[test]
    fn only_a_reordering_that_keeps_every_shortcut_resolved_is_applied() {
        let mut file = parse(SOURCE);
        let original = decision(SOURCE, &["spa", "cat", "eng"]);
        assert_eq!(
            apply_order(&mut file, &original),
            Ok(ReorderOutcome::AlreadyInOrder)
        );
        for order in [
            &["eng", "spa"][..],
            &["eng", "cat", "spa", "deu"],
            &["eng", "eng", "spa"],
        ] {
            let outcome = apply_order(&mut file, &decision(SOURCE, order));
            assert!(
                matches!(&outcome, Err(ReorderRefusal::NotAPermutation { .. })),
                "{order:?}: {outcome:?}"
            );
        }
        assert_eq!(
            apply_order(&mut file, &decision(SOURCE, &["spa", "eng", "cat"])),
            Err(ReorderRefusal::LeavesShortcutsUnresolved {
                words: NonZeroUsize::MIN
            })
        );
        assert_eq!(render(&file), SOURCE);
    }

    /// Guards: order decisions are read by their record type alongside other records (which
    ///   are passed over), keyed by the digest of the bytes; a blank reason or an empty order is
    ///   not a record, two different decisions for one digest are refused, and a file with
    ///   none is refused naming the record type.
    /// Kind: wire
    /// Not a type: decisions cross a process boundary as JSON lines written by a person; their
    ///   shape is admitted where they are read.
    /// State: none
    /// Concurrency: none
    #[test]
    fn order_decisions_are_read_by_digest() {
        let digest = SourceDigest::of(SOURCE);
        let decision = |order: &str, reason: &str| {
            format!(
                "{{\"type\":\"order_decision\",\"file\":\"a.cha\",\"source\":\"{digest}\",\
                 \"order\":{order},\"reason\":\"{reason}\"}}"
            )
        };
        let text = format!(
            "{}\n{{\"type\":\"summary\",\"total_files\":1}}\n{}\n",
            decision("[\"eng\",\"cat\",\"spa\"]", "English"),
            decision("[\"eng\",\"cat\",\"spa\"]", "English"),
        );
        let decisions = OrderDecisions::read(&text).expect("decisions");
        let decided = decisions.of(SOURCE).expect("decided bytes");
        assert_eq!(
            decided.order().iter().collect::<Vec<_>>(),
            [&code("eng"), &code("cat"), &code("spa")]
        );
        assert_eq!(decided.reason().to_string(), "English");
        assert!(decisions.of("other bytes").is_none());
        for refused in [
            decision("[\"eng\",\"cat\",\"spa\"]", " "),
            decision("[]", "English"),
        ] {
            assert!(matches!(
                OrderDecisions::read(&refused),
                Err(VettingReadError::Record { line: 1, .. })
            ));
        }
        let conflicting = format!(
            "{}\n{}\n",
            decision("[\"eng\",\"cat\",\"spa\"]", "English"),
            decision("[\"cat\",\"eng\",\"spa\"]", "English"),
        );
        assert!(matches!(
            OrderDecisions::read(&conflicting),
            Err(VettingReadError::Conflict { line: 2, .. })
        ));
        assert!(matches!(
            OrderDecisions::read("{\"type\":\"summary\",\"total_files\":2}\n"),
            Err(VettingReadError::NoVettings {
                format: "order_decision"
            })
        ));
    }
}
