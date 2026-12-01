//! Reading a `%mor` body: the one reader, for good bodies and bad.
//!
//! A body is split into runs at the grammar's whitespace, and each run's
//! role is decided from its token kinds alone, before anything is reported:
//! an item (a word and its clitics), an item with a terminator glued to it,
//! a terminator, or an unreadable run. Then each run is read once:
//!
//! - an item through the item grammar ([`dependent_tiers::mor_item_parser`]),
//!   which admits every word through the model and reports a refused one
//!   (a feature it cannot read, E702; a lexer and model disagreement, E342);
//! - an unreadable run as the model's one unlexed-item E702
//!   ([`talkbank_model::unlexed_mor_item`]), the constructor Tree-sitter's
//!   recovery classifier also calls, so one fault has one code on both;
//! - the terminator as the tier's terminator.
//!
//! A body whose items all read but that ends without a terminator is the
//! model's one E305 for an unterminated `%mor` body
//! ([`talkbank_model::unterminated_mor_body`]), the diagnostic Tree-sitter
//! gives it. The body's own E316 is reported for the rest of its structure:
//! a terminator glued to an item, or anything after the terminator. A
//! rejected body is therefore always explained, by an item, by the
//! structure, or by both, and nothing is read twice.
//!
//! ```mermaid
//! flowchart TD
//!     body[%mor body tokens] --> runs[split into runs at whitespace]
//!     runs --> shape{run shape, by token kind}
//!     shape -- item --> item[item grammar: word refusals reported]
//!     shape -- unreadable --> e702[E702 at the run]
//!     shape -- terminator --> term[the tier's terminator]
//!     item --> structure{items, then one terminator, last?}
//!     e702 --> structure
//!     term --> structure
//!     structure -- yes, every item read --> tier[MorTier]
//!     structure -- yes, an item refused --> rejected[Rejected]
//!     structure -- no terminator, every item read --> e305[E305] --> rejected
//!     structure -- otherwise --> e316[body E316] --> rejected
//! ```

use chumsky::Parser as _;
use chumsky::prelude::end;

use super::LocatedTokens;
use super::classify::MainTierMark;
use super::dependent_tiers;
use crate::token::Token;
use talkbank_model::{ErrorSink, Mor, ParseOutcome, Terminator};

/// What reading a `%mor` body gave.
pub(crate) enum MorBody {
    /// The tier, every item read.
    Parsed(talkbank_model::MorTier),
    /// Refused, and every fault is reported: an item was refused or
    /// unreadable, and the body's structure is sound.
    Rejected,
    /// Refused because it ends without a terminator, every item read: the
    /// body from its first item to its last, where the caller reports the
    /// model's [`talkbank_model::unterminated_mor_body`] (E305).
    Unterminated(talkbank_model::Span),
    /// Refused for the rest of the body's structure (a terminator glued to
    /// an item, anything after it, a line ending inside it, no terminator
    /// beside an unreadable item, or no item at all). Every item's fault is
    /// reported; the body's own E316 is the caller's to report, in its
    /// wording and at its place (the tier's line, or a fragment's input).
    UnreadableBody,
}

/// Read a `%mor` body into its tier, reporting every item's fault.
///
/// `tokens` is the body (after the tier's separator, with at most a line
/// ending after it) and `location` the tier's extent.
pub(crate) fn read_mor_body(
    tokens: &LocatedTokens<'_, '_>,
    location: talkbank_model::Location,
    errors: &impl ErrorSink,
) -> MorBody {
    // A line ending may close the body; one anywhere else is out of place.
    let structure = match tokens.tokens().split_last() {
        Some((_, before)) if before.iter().any(is_line_ending) => Structure::Misplaced,
        Some(_) | None => Structure::Open,
    };
    // The body's extent (first run to last) is carried through the one walk
    // for the E305 an unterminated body is reported with.
    let (structure, items, extent) = tokens.runs(is_separator).fold(
        (structure, ParseOutcome::parsed(Vec::new()), None),
        |(structure, items, extent), (run, span)| {
            let extent = Some(extent.map_or(span, |first: talkbank_model::Span| {
                talkbank_model::Span::new(first.start(), span.end())
            }));
            let (structure, items) = match RunShape::of(run) {
                RunShape::Item { item } => (
                    structure.after_item(),
                    with_item(items, read_item(item, tokens, span, errors)),
                ),
                RunShape::ItemGluedToTerminator { item } => (
                    Structure::Misplaced,
                    with_item(items, read_item(item, tokens, span, errors)),
                ),
                RunShape::Unreadable => {
                    report_unreadable_run(tokens, span, errors);
                    (structure.after_item(), ParseOutcome::rejected())
                }
                RunShape::Terminator { token } => (
                    structure.after_terminator(token, tokens, span, errors),
                    items,
                ),
            };
            (structure, items, extent)
        },
    );
    match (structure, items, extent) {
        (Structure::Terminated(terminator), ParseOutcome::Parsed(items), _) => MorBody::Parsed(
            talkbank_model::MorTier::new_mor(location, items, terminator),
        ),
        (Structure::Terminated(_), ParseOutcome::Rejected, _) => MorBody::Rejected,
        (Structure::Open, ParseOutcome::Parsed(_), Some(body)) => MorBody::Unterminated(body),
        (Structure::Open, ParseOutcome::Parsed(_) | ParseOutcome::Rejected, None)
        | (Structure::Open, ParseOutcome::Rejected, Some(_))
        | (Structure::Misplaced, _, _) => MorBody::UnreadableBody,
    }
}

/// The items read so far, once `item` has been read: a refused item
/// rejects the tier, and every later item is still read, so each refusal is
/// reported.
fn with_item(items: ParseOutcome<Vec<Mor>>, item: ParseOutcome<Mor>) -> ParseOutcome<Vec<Mor>> {
    items.zip(item).map(|(mut items, item)| {
        items.push(item);
        items
    })
}

/// The structure a body's runs have shown so far: a well-formed body is
/// items, then one terminator, last.
enum Structure {
    /// No terminator yet.
    Open,
    /// The terminator, with nothing out of place.
    Terminated(Terminator),
    /// A line ending inside the body, a terminator glued to an item, or a
    /// run after the terminator.
    Misplaced,
}

impl Structure {
    /// The structure once an item (readable or not) has followed.
    fn after_item(self) -> Self {
        match self {
            Self::Open => Self::Open,
            Self::Terminated(_) | Self::Misplaced => Self::Misplaced,
        }
    }

    /// The structure once the terminator `token` at `span` has followed.
    fn after_terminator(
        self,
        token: &Token<'_>,
        tokens: &LocatedTokens<'_, '_>,
        span: talkbank_model::Span,
        errors: &impl ErrorSink,
    ) -> Self {
        match self {
            Self::Open => match crate::convert::token_to_terminator(token, tokens.source_text()) {
                Some(terminator) => Self::Terminated(terminator),
                // The token was classified a terminator, so only a token
                // lexed from other text is refused: this backend's defect.
                None => {
                    errors.report(talkbank_model::ParseError::at_span(
                        talkbank_model::ErrorCode::InternalError,
                        span,
                        "re2c %mor terminator token is not a slice of its source",
                    ));
                    Self::Misplaced
                }
            },
            Self::Terminated(_) | Self::Misplaced => Self::Misplaced,
        }
    }
}

/// What a run of a `%mor` body is, decided from its token kinds alone, so
/// nothing is reported before the run's role is certain.
enum RunShape<'run, 'source> {
    /// A word and its clitics, `MorWord (MorTilde MorWord)*`: an item the
    /// item grammar reads whole.
    Item {
        /// The item's tokens.
        item: &'run [Token<'source>],
    },
    /// An item with a terminator glued to its end (`n|dog.`): the item is
    /// read, and the glued terminator is a fault of the body's structure.
    ItemGluedToTerminator {
        /// The item's tokens, without the terminator.
        item: &'run [Token<'source>],
    },
    /// A terminator on its own.
    Terminator {
        /// The terminator's token.
        token: &'run Token<'source>,
    },
    /// Anything else: tokens that do not form an item (a lexer error token
    /// among them, or a clitic joiner with no word after it).
    Unreadable,
}

impl<'run, 'source> RunShape<'run, 'source> {
    /// The shape of `run`, a nonempty stretch with no separator in it.
    fn of(run: &'run [Token<'source>]) -> Self {
        let is_terminator = |token: &Token<'_>| {
            matches!(MainTierMark::of(token), Some(MainTierMark::Terminator(_)))
        };
        match run {
            [token] if is_terminator(token) => Self::Terminator { token },
            [item @ .., last] if is_terminator(last) && is_item(item) => {
                Self::ItemGluedToTerminator { item }
            }
            item if is_item(item) => Self::Item { item },
            _ => Self::Unreadable,
        }
    }
}

/// Whether `tokens` are exactly a word and its clitics:
/// `MorWord (MorTilde MorWord)*`.
#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "every token other than a word or a clitic joiner ends an item's shape"
)]
fn is_item(tokens: &[Token<'_>]) -> bool {
    // A word first, then joiner and word pairs. An odd tail is a joiner with
    // no word after it (`pron|it~`), whose last chunk matches no pair.
    let [Token::MorWord { .. }, clitics @ ..] = tokens else {
        return false;
    };
    clitics
        .chunks(2)
        .all(|pair| matches!(pair, [Token::MorTilde(_), Token::MorWord { .. }]))
}

/// Whether `token` ends the line.
#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "a line ending is one token; every other token is not"
)]
const fn is_line_ending(token: &Token<'_>) -> bool {
    matches!(token, Token::Newline(_))
}

/// Whether `token` separates the runs of a `%mor` body: the grammar's
/// whitespace (the one set in `whitespace.rs`) or the line's ending, which
/// [`read_mor_body`] admits only at the end. Any other character, a no-break
/// space or a stray tab included, is the lexer's error token and stays
/// inside its run, so an item reads as the writer typed it.
fn is_separator(token: &Token<'_>) -> bool {
    super::whitespace::is_whitespace_token(token) || is_line_ending(token)
}

/// Read one item-shaped run through the tier's item grammar.
fn read_item(
    item: &[Token<'_>],
    tokens: &LocatedTokens<'_, '_>,
    span: talkbank_model::Span,
    errors: &impl ErrorSink,
) -> ParseOutcome<Mor> {
    let parsed = dependent_tiers::mor_item_parser(tokens.source_text(), errors)
        .then_ignore(end())
        .parse(item)
        .into_result();
    match parsed {
        Ok(item) => item,
        // The run's shape was checked by token kind, which is all the item
        // grammar reads, so it fails only if the lexer handed over a slice
        // of other text: this backend's defect, never the transcript's.
        Err(_) => {
            errors.report(talkbank_model::ParseError::at_span(
                talkbank_model::ErrorCode::InternalError,
                span,
                "re2c %mor item of a checked shape was not read by the item grammar",
            ));
            ParseOutcome::rejected()
        }
    }
}

/// Report the unreadable run at `span` as the model's one unlexed-item E702,
/// quoting its bytes, which the run's tokens were lexed from. A span outside
/// the source would be this backend's defect, reported as such.
fn report_unreadable_run(
    tokens: &LocatedTokens<'_, '_>,
    span: talkbank_model::Span,
    errors: &impl ErrorSink,
) {
    match tokens.source_text().slice(span.to_range()) {
        Ok(text) => errors.report(talkbank_model::unlexed_mor_item(span, text.text())),
        Err(fault) => errors.report(talkbank_model::ParseError::at_span(
            talkbank_model::ErrorCode::InternalError,
            span,
            format!("re2c %mor run outside its source: {fault}"),
        )),
    }
}
