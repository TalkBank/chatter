//! Closed-vocabulary validation for `%gra` relation labels.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>
//! - <https://universaldependencies.org/u/dep/>
//!
//! # What is checked, and what deliberately is not
//!
//! A `%gra` relation label is `HEAD` or `HEAD-SUBTYPE`. Universal
//! Dependencies fixes the HEAD set at 37 universal relations and
//! deliberately defines SUBTYPES as language-specific and open-ended.
//! So the head is the only part of a label that can be checked against a
//! closed vocabulary, and subtypes are never checked. Checking a whole
//! label against a closed list is the over-strict implementation that
//! would reject the 113 legitimate subtyped labels the corpora use.
//!
//! # Why this rule exists
//!
//! Nothing validated relation labels before, in chatter or in CLAN CHECK,
//! so a corrupted label rode silently into every downstream analysis. The
//! motivating case was a real one: `13|3|PUNCTT`, a hand-edit typo for
//! `PUNCT` that both validators passed.
//!
//! # Grounding
//!
//! Full-corpus survey of the TalkBank corpora, 2026-07-26: 106,158 files,
//! 70,802 of them carrying a `%gra` tier, 138,565,864 relation instances,
//! 150 distinct labels, 40 distinct heads. All 37 universal heads are attested. Exactly three
//! heads fall outside the set: `IOB` (146 instances, a truncation of
//! `IOBJ`), `PAD` (5), `PUNCTT` (1). No legacy TalkBank label (`SUBJ`,
//! `JCT`, `COORD`, `INCROOT`) survives anywhere in the corpora, which is
//! what licenses treating the universal set as closed rather than as a
//! recommendation.

use crate::model::{GraTier, GrammaticalRelation};
use crate::{ErrorCode, ErrorSink, ParseError};

/// Separates a Universal Dependencies head from its language-specific subtype.
///
/// Functional data rather than prose punctuation: this is the ASCII hyphen a
/// CHAT `%gra` label literally contains, so it is written as an escape.
const SUBTYPE_SEPARATOR: char = '\u{2D}';

/// The 37 Universal Dependencies universal relations, upper-cased.
///
/// Upper case is the case TalkBank `%gra` tiers are transcribed in;
/// membership is tested case-insensitively anyway, so a lower-case corpus
/// would be accepted rather than flagged wholesale.
///
/// Source: <https://universaldependencies.org/u/dep/>. Ordered as UD's own
/// table orders them (core arguments, non-core dependents, nominal
/// dependents, then coordination and the special relations) so the list can
/// be diffed against that page by eye.
const UNIVERSAL_RELATIONS: [&str; 37] = [
    // Core arguments
    "NSUBJ",
    "OBJ",
    "IOBJ",
    "CSUBJ",
    "CCOMP",
    "XCOMP",
    // Non-core dependents
    "OBL",
    "VOCATIVE",
    "EXPL",
    "DISLOCATED",
    "ADVCL",
    "ADVMOD",
    "DISCOURSE",
    "AUX",
    "COP",
    "MARK",
    // Nominal dependents
    "NMOD",
    "APPOS",
    "NUMMOD",
    "ACL",
    "AMOD",
    "DET",
    "CLF",
    "CASE",
    // Coordination, multiword expressions, headless, loose, special, other
    "CONJ",
    "CC",
    "FIXED",
    "FLAT",
    "COMPOUND",
    "LIST",
    "PARATAXIS",
    "ORPHAN",
    "GOESWITH",
    "REPARANDUM",
    "PUNCT",
    "ROOT",
    "DEP",
];

// The array type fixes cardinality. Constant evaluation also proves uniqueness,
// so every executable uses a complete set without repeating this check at runtime.
const _: () = {
    let mut left = 0;
    while left < UNIVERSAL_RELATIONS.len() {
        let name = UNIVERSAL_RELATIONS[left].as_bytes();
        assert!(!name.is_empty(), "empty universal relation");
        let mut byte = 0;
        while byte < name.len() {
            assert!(
                name[byte].is_ascii_uppercase(),
                "universal relation must be uppercase ASCII"
            );
            byte += 1;
        }
        let mut right = left + 1;
        while right < UNIVERSAL_RELATIONS.len() {
            let a = UNIVERSAL_RELATIONS[left].as_bytes();
            let b = UNIVERSAL_RELATIONS[right].as_bytes();
            let mut byte = 0;
            while byte < a.len() && byte < b.len() && a[byte] == b[byte] {
                byte += 1;
            }
            assert!(
                byte != a.len() || byte != b.len(),
                "duplicate universal relation"
            );
            right += 1;
        }
        left += 1;
    }
};

/// Split a relation label into its head and optional subtype.
///
/// The split is at the FIRST separator only. A subtype may itself contain the
/// separator, and splitting at every occurrence then checking each part is
/// precisely the over-strict reading this rule must avoid.
fn split_label(label: &str) -> (&str, Option<&str>) {
    match label.split_once(SUBTYPE_SEPARATOR) {
        Some((head, subtype)) => (head, Some(subtype)),
        None => (label, None),
    }
}

/// Whether `label` names the root: its head is `ROOT`, or the retired
/// `INCROOT`, in any case and with any subtype. The coordinated splice uses it
/// to refuse a root label for a span root that attaches under a host word.
pub(crate) fn is_root_label(label: &str) -> bool {
    let (head, _subtype) = split_label(label);
    ["ROOT", "INCROOT"]
        .iter()
        .any(|root| root.eq_ignore_ascii_case(head))
}

/// Whether a head names one of the 37 UD universal relations.
fn head_is_universal(head: &str) -> bool {
    UNIVERSAL_RELATIONS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(head))
}

/// Report `E761` for every `%gra` relation whose head is not a UD universal.
///
/// Runs per relation rather than stopping at the first offender: a tier
/// produced by a broken tagger can carry several distinct bad labels, and
/// each one is a separate thing to fix in the data.
///
/// Deliberately independent of `%gra` structural validation
/// (`validate_gra_structure`) and of `%mor`-to-`%gra` alignment. A label's
/// legality does not depend on the tier's tree shape or on its cardinality
/// agreeing with `%mor`, so this check is not suppressed when those fail;
/// suppressing it would hide the label defect behind an unrelated one.
pub(super) fn check_gra_relation_vocabulary(tier: &GraTier, errors: &impl ErrorSink) {
    // No taint check, and the paragraph above is why. One used to stand here,
    // reasoning that "a parse-tainted `%gra` tier may hold recovery output
    // rather than authored labels". It does not: a `%gra` relation the model
    // cannot hold is REJECTED and dropped, never defaulted, so every relation
    // that survives carries the label the author typed and is evidence about
    // the source text.
    //
    // It cost real diagnostics in two shapes, both reproduced in review on
    // 2026-09-08. One rejected relation silenced every label error on the
    // relations beside it. And on the Tree-sitter backend the `%gra` bit was
    // then also set for damage in any text or custom tier, so a malformed
    // `%xfoo` line silenced the label errors of a `%gra` tier that parsed
    // perfectly, which is exactly the "hide the label defect behind an
    // unrelated one" this function's own doc forbids. (Since 0.35.0 tier
    // damage taints only that tier's own domain, on both backends.)

    for relation in tier.relations() {
        report_if_not_universal(relation, tier.location, errors);
    }
}

/// Emit the diagnostic for one relation, when its head is unknown.
fn report_if_not_universal(
    relation: &GrammaticalRelation,
    location: crate::Location,
    errors: &impl ErrorSink,
) {
    let label = relation.relation().as_str();
    let (head, subtype) = split_label(label);
    if head_is_universal(head) {
        return;
    }

    // Name the head separately from the label only when they differ, so the
    // message for a bare label does not repeat itself.
    let what = match subtype {
        Some(_) => format!("\"{label}\" (head \"{head}\")"),
        None => format!("\"{label}\""),
    };

    // The location covers the whole tier, so the message carries the relation's
    // own triple. A tier can hold dozens of relations and a corpus editor
    // fixing these by hand needs to know WHICH one, not just that one of them
    // is wrong.
    let triple = relation.to_string();

    errors.report(
        ParseError::at_location(
            ErrorCode::GraRelationHeadNotUniversal,
            location,
            format!(
                "%gra relation {triple}: {what} is not a Universal Dependencies \
                 relation, \"{head}\" is not one of the 37 universal relations"
            ),
        )
        .with_suggestion(
            "Use a UD universal relation as the head, optionally followed by a \
             language-specific subtype (for example NMOD-POSS). Common typos: \
             IOB for IOBJ, PUNCTT for PUNCT.",
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `HEAD-SUBTYPE` splits into its two documented parts.
    /// Guards: A hyphen separates the universal head from its subtype.
    /// Kind: policy
    /// Not a type: The fixed vocabulary proves its own cardinality and uniqueness at compilation
    ///   while dynamic labels remain raw input. NMOD-POSS must split into its authored head and
    ///   unrestricted subtype.
    /// State: none
    /// Concurrency: none
    #[test]
    fn split_label_separates_head_from_subtype() {
        assert_eq!(split_label("NMOD-POSS"), ("NMOD", Some("POSS")));
    }

    /// A label with no separator is all head, and carries no subtype.
    /// Guards: A bare ROOT label retains no subtype.
    /// Kind: policy
    /// Not a type: The fixed vocabulary proves its own cardinality and uniqueness at compilation
    ///   while dynamic labels remain raw input. A dynamic string without the separator must
    ///   preserve its complete head.
    /// State: none
    /// Concurrency: none
    #[test]
    fn split_label_leaves_a_bare_head_without_a_subtype() {
        assert_eq!(split_label("ROOT"), ("ROOT", None));
    }

    /// A multi-part subtype stays whole: the split is at the first separator.
    /// Guards: Additional hyphens remain inside the open subtype.
    /// Kind: policy
    /// Not a type: The fixed vocabulary proves its own cardinality and uniqueness at compilation
    ///   while dynamic labels remain raw input. ACL-RELCL-EXTRA must preserve RELCL-EXTRA as one
    ///   unrestricted suffix.
    /// State: none
    /// Concurrency: none
    #[test]
    fn split_label_splits_only_at_the_first_separator() {
        assert_eq!(split_label("ACL-RELCL-EXTRA"), ("ACL", Some("RELCL-EXTRA")));
    }

    /// Membership is case-insensitive, so a lower-case corpus is accepted.
    /// Guards: Universal relation membership accepts both letter cases.
    /// Kind: policy
    /// Not a type: The fixed vocabulary proves its own cardinality and uniqueness at compilation
    ///   while dynamic labels remain raw input. Lowercase nsubj and uppercase NSUBJ must select the
    ///   same vocabulary entry.
    /// State: none
    /// Concurrency: none
    #[test]
    fn head_membership_ignores_case() {
        assert!(head_is_universal("nsubj"));
        assert!(head_is_universal("NSUBJ"));
    }

    /// The three heads the corpora actually get wrong are all rejected.
    /// Guards: The observed IOB PAD and PUNCTT misspellings are refused.
    /// Kind: policy
    /// Not a type: The fixed vocabulary proves its own cardinality and uniqueness at compilation
    ///   while dynamic labels remain raw input. Dynamic malformed heads must fail membership even
    ///   though their strings are representable.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_attested_defective_heads_are_not_universal() {
        assert!(!head_is_universal("IOB"));
        assert!(!head_is_universal("PAD"));
        assert!(!head_is_universal("PUNCTT"));
    }

    /// Retired TalkBank labels are rejected: they occur nowhere in the corpora.
    /// Guards: Retired relation heads remain outside the universal vocabulary.
    /// Kind: policy
    /// Not a type: The fixed vocabulary proves its own cardinality and uniqueness at compilation
    ///   while dynamic labels remain raw input. Six obsolete label spellings must fail the same
    ///   current membership admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn retired_talkbank_labels_are_not_universal() {
        for retired in ["SUBJ", "JCT", "COORD", "INCROOT", "POBJ", "MOD"] {
            assert!(
                !head_is_universal(retired),
                "{retired} is a retired label and must not pass"
            );
        }
    }
}
