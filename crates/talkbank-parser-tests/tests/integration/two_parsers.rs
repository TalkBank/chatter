//! Both parser backends asked the same question: is this text valid CHAT?
//!
//! Shared by the tests that hold the two backends to an oracle or to each
//! other (the mark and ending matrix, the item differential), so the parse
//! and validation options are stated once.

use talkbank_model::ParseValidateOptions;
use talkbank_model::model::TranscriptName;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_transform::parse_and_validate_named;

/// What the two backends said about one text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Verdict {
    BothAccept,
    BothFlag,
    /// The false acceptance a lenient main grammar risks.
    MainAcceptsRe2cFlags,
    Re2cAcceptsMainFlags,
}

impl Verdict {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::BothAccept => "both-accept",
            Self::BothFlag => "both-flag",
            Self::MainAcceptsRe2cFlags => "main-accepts-re2c-flags",
            Self::Re2cAcceptsMainFlags => "re2c-accepts-main-flags",
        }
    }
}

/// The two backends, loaded once.
pub(crate) struct TwoParsers {
    pub(crate) tree_sitter: TreeSitterParser,
    re2c: Re2cParser,
}

impl TwoParsers {
    pub(crate) fn new() -> Self {
        Self {
            tree_sitter: TreeSitterParser::new().expect("the linked grammar loads"),
            re2c: Re2cParser::new(),
        }
    }

    /// Parse and validate `text` with both backends, with no transcript
    /// name (so the rules about a file's name never run).
    pub(crate) fn verdict(&self, text: &str) -> Verdict {
        match (accepts(&self.tree_sitter, text), accepts(&self.re2c, text)) {
            (true, true) => Verdict::BothAccept,
            (false, false) => Verdict::BothFlag,
            (true, false) => Verdict::MainAcceptsRe2cFlags,
            (false, true) => Verdict::Re2cAcceptsMainFlags,
        }
    }
}

/// Whether one backend accepts `text` as valid CHAT (parse and validate).
fn accepts(parser: &impl talkbank_model::ChatParser, text: &str) -> bool {
    parse_and_validate_named(
        parser,
        text,
        ParseValidateOptions::default().with_validation(),
        TranscriptName::Anonymous,
    )
    .is_ok()
}
