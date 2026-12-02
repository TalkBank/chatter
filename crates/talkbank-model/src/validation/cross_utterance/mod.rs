//! Cross-utterance validation for quotation patterns and completion linkers
//!
//! This module validates relationships between utterances that require looking
//! at sequences of utterances, particularly:
//! - Quotation patterns (Pattern A: +"/. and Pattern B: +". )
//! - Completion linkers (+, and ++)
//!
//! ## These checks are OPT-IN, not disabled
//!
//! The quotation and completion checks in this module run only when
//! `RuleSelection::with_strict_linkers` is set, which the CLI spells
//! `--strict-linkers`. They are implemented, they fire, and they are
//! demonstrated by spec examples that declare `rules = 'strict_linkers'`.
//!
//! This section said "**DISABLED** (2025-12-28)" until 2026-09-08, and that
//! sentence had propagated: eight codes were marked `not_implemented` in the
//! registry, eight tests in this module's own suite were `#[ignore]`d with
//! "E34x validation disabled" as the reason, and one of those tests had been
//! narrowed to assert half of what its name promised. None of it was true.
//! The rules were made opt-in, which is a different fact, and the word
//! "disabled" was never corrected.
//!
//! ### Why they are off by default
//!
//! The rationale below is real and is why the default is what it is. Legacy
//! CHAT tooling never checked these cross-utterance patterns; they were
//! written fresh here to enforce strict conventions for quoted passages and
//! completion sequences, and real corpora show the strict sequential patterns
//! do not match natural conversational flow:
//!
//! - Quotation follows (`+"/. `) requires the next same-speaker utterance to
//!   carry a `+"` linker. Intervening turns by other speakers leave that
//!   relationship intact.
//! - Quotation precedes (`+".`) requires an earlier same-speaker utterance
//!   with a `+"` linker that no `+".` has yet attributed, and fails when
//!   there is none. The speaker's own speech in between does not sever it.
//! - The self-completion linker (`+,`) requires a preceding same-speaker
//!   utterance ending `+/.`, and fails when speakers resume without an
//!   interruption marker.
//!
//! Three relationships these checks once enforced were ruled legal on
//! 2026-12-02 and are not checked: a bare quoted line (`+"`) with no
//! attribution, an aside between a quotation and its `+".`, and an
//! other-completion (`++`) after a turn that did not trail off.
//!
//! The open question is what these should BE: warnings rather than errors,
//! context-sensitive by corpus type, relaxed in their sequential matching, or
//! dropped. Until it is answered they are available on request, which is
//! strictly more than nothing and honest about the default.
//!
//! ### Which codes the option turns on
//!
//! Deliberately not listed here. Four hand-written lists of them existed and
//! three were wrong at once: this section named `E349/E350`, which are not
//! codes at all, and named E352 for a function that emits E351 and E352; the
//! `RuleSelection` field doc and the CLI's own `--strict-linkers` help both
//! said "E351-E355", omitting E341, E344 and E346. What cannot drift is
//! DERIVED from each code's registry entry: `chatter checks list`
//! prints such a code as `[Opt-in]` rather than `[Active]`, the generated
//! error index marks its row, and its own generated page names the flag.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#QuotationFollows_Linker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#QuotedNewLine_Terminator>
//! - <https://talkbank.org/0info/manuals/CHAT.html#OtherCompletion_Linker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#SelfCompletion_Linker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

mod file_utterances;
use file_utterances::FileUtterances;
mod overlaps;
mod scoped_markers;
mod strict_linkers;

use crate::ErrorSink;

/// Validates cross-utterance constraints using a caller-provided error sink.
///
/// This function centralizes the full rule dispatch order, including feature-
/// gated quotation checks and always-on scoped-marker balancing. The ordering
/// is intentionally deterministic so diagnostics remain stable across runs.
pub fn check_cross_utterance_patterns(
    file: &crate::model::ChatFile,
    context: &crate::validation::ValidationContext,
    errors: &impl ErrorSink,
) {
    let utterances = &FileUtterances::of(file);
    if context.shared().rules().strict_linkers_enabled() {
        strict_linkers::check(utterances, errors);
    }

    // Validate scoped markers that can span across utterances
    scoped_markers::check_scope_balance(utterances, errors);

    // E347, W347 and E348: one diagnostic per unresolved overlap opening
    // and per stray overlap end, all read from the file's overlap relation.
    overlaps::check_overlaps(file, errors);
}
