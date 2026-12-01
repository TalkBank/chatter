//! Mapping from the typed CST terminator supertype to `model::Terminator`.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Terminators>
//! - <https://talkbank.org/0info/manuals/CHAT.html#BreakForCoding>
//! - <https://talkbank.org/0info/manuals/CHAT.html#BrokenQuestion_Terminator>
//! - <https://talkbank.org/0info/manuals/CHAT.html#QuotedNewLine_Terminator>

use crate::generated_views::{AsRawNode, Family, Generated, TerminatorChoice};
use crate::model::Terminator;

/// Lower the exhaustive grammar supertype, carrying its concrete source span.
pub(crate) fn terminator_from_choice<'tree, F: Family<'tree, Generated>>(
    choice: &TerminatorChoice<'tree, F>,
) -> Terminator {
    macro_rules! lower {
        ($($variant:ident),+ $(,)?) => {
            match choice {
                $(TerminatorChoice::$variant(node) => Terminator::$variant {
                    location: span_of(node.raw_node()).into(),
                },)+
            }
        };
    }
    lower!(
        Period,
        Question,
        Exclamation,
        TrailingOff,
        Interruption,
        SelfInterruption,
        InterruptedQuestion,
        BrokenQuestion,
        QuotedNewLine,
        QuotedPeriodSimple,
        SelfInterruptedQuestion,
        TrailingOffQuestion,
        BreakForCoding,
    )
}

pub(crate) use crate::parser::node_span::span_of;
