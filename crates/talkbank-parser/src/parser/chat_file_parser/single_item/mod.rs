//! Single item lowering
//!
//! The input-relative lowerings behind the Tree-sitter backend's utterance,
//! main-tier and word fragment entry points
//! ([`talkbank_model::ChatParser::parse_utterance`] and the rest). Each
//! reports every diagnostic into the sink it is handed, on success as on
//! failure, and returns a value whenever it produced one: whether that value
//! reaches the caller is decided once, by the fragment admission
//! (`talkbank_model::FragmentFindings`) around the backend lowering. These
//! are crate-private, so no route reaches them that skips that admission.
//!
//! Word and main-tier input use their dedicated grammar roots. Utterance
//! extraction also accepts a whole document; fragment input carries explicit
//! synthetic context through the typed SingleUtterance result.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>

pub(crate) mod helpers;
mod parse_main_tier;
mod parse_utterance;
mod parse_word;
#[cfg(test)]
mod tests;

use super::TreeSitterParser;
use crate::model::{MainTier, Word};
use talkbank_model::{ErrorSink, FragmentFindings, ParseOutcome, SingleUtterance};

impl TreeSitterParser {
    /// Lower one utterance (main tier plus any attached dependent tiers),
    /// in input coordinates, with the semantics of its document.
    ///
    /// The input may be a bare utterance or a complete CHAT document; a
    /// fragment is wrapped in a minimal synthetic document first, so this is
    /// explicitly synthetic on fragment input. `findings` is the fragment
    /// admission this lowering runs inside; `errors` is the sink that places
    /// diagnostics in the caller's coordinates and reports into it.
    pub(crate) fn lower_utterance_input<'admission, S: ErrorSink>(
        &self,
        input: &str,
        findings: &'admission FragmentFindings<'_, S>,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<SingleUtterance<'admission>> {
        parse_utterance::lower_utterance(self, input, findings, errors)
    }

    /// Lower one main tier line (speaker code, content, terminator), in
    /// input coordinates. The multi-root grammar parses it directly; no
    /// wrapper prefix needs removing.
    pub(crate) fn lower_main_tier_input(
        &self,
        input: &str,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<MainTier> {
        parse_main_tier::lower_main_tier(self, input, errors)
    }

    /// Lower one CHAT word token through the multi-root grammar, in input
    /// coordinates. Inline form markers attached to the word are preserved.
    pub(crate) fn lower_word_input(
        &self,
        input: &str,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Word> {
        parse_word::lower_word(self, input, errors)
    }
}
