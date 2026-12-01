//! What re2c reports for a main-tier line its grammar refused.
//!
//! A refused line is one of three things, decided once from the line and
//! its place in the file, and each has one diagnostic:
//!
//! - the input's last line, with no `@End` observed before it, which is
//!   E321 ([`talkbank_model::UnreadableLastLine`], the rule both parsers
//!   share): refused whole, whether the grammar refused it or kept an
//!   unreadable stretch of it;
//! - a line whose head is not `*`, a speaker and the separator, which is
//!   unreadable (E316) as a whole;
//! - a line whose `*SPK:` head reads, refused somewhere in its content,
//!   whose content is unreadable (E316).
//!
//! Both E316s go through the model's one constructor,
//! [`talkbank_model::UnreadableStretch::diagnostic`], the diagnostic
//! Tree-sitter gives the ERROR stretch of the same line.

use super::Boundary;
use crate::parser::located::NonEmptyRegion;
use crate::parser::whitespace::is_whitespace_token;
use crate::source_text::SourceSlice;
use crate::token::Token;
use talkbank_model::ErrorSink;

/// A main-tier line the grammar refused, by what is reported for it.
pub(super) enum RefusedMainTier<'source> {
    /// The input's last line, with no `@End` observed (E321).
    TerminalLine(talkbank_model::UnreadableLastLine),
    /// The line does not open with `*`, a speaker and the separator; this
    /// is the line without its ending.
    UnreadableHead(SourceSlice<'source>),
    /// The head reads; this is the content after it, from its first
    /// written item to its last, without the line ending.
    Content(SourceSlice<'source>),
}

impl<'source> RefusedMainTier<'source> {
    /// Decide what the refused `region` is, given which side of an `@End`
    /// it was read on (`boundary`).
    ///
    /// # Errors
    /// When the content's lexer spans do not admit a slice of the region's
    /// own source, a fault in this parser that the caller reports.
    pub(super) fn classify(
        region: &NonEmptyRegion<'_, 'source>,
        boundary: Boundary,
    ) -> Result<Self, crate::source_text::InvalidSourceRange> {
        if let Some(last) = last_line(region, boundary) {
            return Ok(Self::TerminalLine(last));
        }
        let mut located = region.located();
        let head_reads = matches!(
            (located.next(), located.next(), located.next()),
            (
                Some((Token::Star(_), _)),
                Some((Token::Speaker(_), _)),
                Some((Token::TierSep(_), _))
            )
        );
        match (head_reads, written_extent(located.filter(written))) {
            (true, Some(content)) => region.source_text().slice(content).map(Self::Content),
            // A head that does not read, or one with nothing after it (which
            // the grammar accepts, so the refusal was the head's): the whole
            // line is unreadable. A region opens with its `*`, so it always
            // has written text; its whole slice stands in only if not.
            (true, None) | (false, _) => match written_extent(region.located().filter(written)) {
                Some(line) => region.source_text().slice(line).map(Self::UnreadableHead),
                None => Ok(Self::UnreadableHead(region.source_slice())),
            },
        }
    }

    /// Report the refusal's one diagnostic.
    pub(super) fn report(self, errors: &impl ErrorSink) {
        match self {
            Self::TerminalLine(line) => errors.report(line.diagnostic()),
            Self::UnreadableHead(stretch) | Self::Content(stretch) => {
                // The slice is never empty: it runs from a written token.
                if let Some(stretch) =
                    talkbank_model::UnreadableStretch::new(stretch.span(), stretch.text())
                {
                    errors.report(stretch.diagnostic());
                }
            }
        }
    }
}

/// Whether a located token is written text: not the grammar's whitespace
/// ([`is_whitespace_token`]) and not the line ending.
fn written((token, _): &(&Token<'_>, crate::lexer::LexerSpan)) -> bool {
    !(is_whitespace_token(token) || matches!(token, Token::Newline(_)))
}

/// The bytes from the first of `written` tokens to the last, if any.
fn written_extent<'t>(
    mut written: impl Iterator<Item = (&'t Token<'t>, crate::lexer::LexerSpan)>,
) -> Option<std::ops::Range<usize>> {
    let (_, first) = written.next()?;
    let end = written.last().map_or(first.end, |(_, span)| span.end);
    Some(first.start..end)
}

/// What reading a main-tier line came to.
pub(super) enum MainTierRead<'source> {
    /// The grammar read the line, at once or after leaving out one or more
    /// refused stretches, each already reported (so the tier is tainted).
    Read(Box<crate::ast::MainTier<'source>>),
    /// The line is not read; [`RefusedMainTier::report`] says why.
    Refused(RefusedMainTier<'source>),
}

/// Read a main-tier line from `tokens`, the tokens `prepare_main_tier` left.
///
/// The grammar recovers every unreadable stretch of the content inside the
/// one parse (it becomes an `Unreadable` item, reported when the body is
/// checked), so a line it still refuses is refused outside its content:
/// [`RefusedMainTier::classify`] says how.
///
/// # Errors
/// When the content's lexer spans do not admit a slice of the source, a
/// fault in this parser that the caller reports.
pub(super) fn read_main_tier<'source>(
    region: &NonEmptyRegion<'_, 'source>,
    tokens: &[Token<'source>],
    boundary: Boundary,
) -> Result<MainTierRead<'source>, crate::source_text::InvalidSourceRange> {
    use chumsky::Parser as _;
    // Each recovered refusal is an `Unreadable` item in the output, so the
    // refusals themselves are not needed here.
    let (tier, _recovered) = crate::parser::main_tier::main_tier_parser(region.source_text())
        .parse(tokens)
        .into_output_errors();
    match tier {
        // E321's rule: the last line of an input with no `@End`, not wholly
        // read, is refused as a line, not kept with its stretches.
        // Lastness is asked only of a tier holding an unreadable stretch,
        // so a readable tier never scans the rest of the input.
        Some(tier) if holds_unreadable(&tier.tier_body.contents) => {
            match last_line(region, boundary) {
                Some(last) => Ok(MainTierRead::Refused(RefusedMainTier::TerminalLine(last))),
                None => Ok(MainTierRead::Read(Box::new(tier))),
            }
        }
        Some(tier) => Ok(MainTierRead::Read(Box::new(tier))),
        None => RefusedMainTier::classify(region, boundary).map(MainTierRead::Refused),
    }
}

/// The E321 line `region` is, when no `@End` was observed before it
/// (`boundary`) and it is the input's last line, which the model's one
/// constructor decides from the whole source.
fn last_line(
    region: &NonEmptyRegion<'_, '_>,
    boundary: Boundary,
) -> Option<talkbank_model::UnreadableLastLine> {
    match boundary {
        Boundary::BeforeEnd => talkbank_model::UnreadableLastLine::of_input(
            region.source_text().whole_slice().text(),
            region.extent().start(),
        ),
        Boundary::AfterEnd => None,
    }
}

/// Whether `items`, at any depth, hold an unreadable stretch.
fn holds_unreadable(items: &[crate::ast::ContentItem<'_>]) -> bool {
    fn visit(item: crate::ast::ContentRef<'_, '_>) -> bool {
        matches!(
            item,
            crate::ast::ContentRef::Item(crate::ast::ContentItem::Unreadable(_))
        ) || item.children().any(visit)
    }
    items
        .iter()
        .any(|item| visit(crate::ast::ContentRef::Item(item)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What reading `line` (as if after an `@End`, so never E321's line) keeps as
    /// unreadable: the source of each stretch whose diagnostic was reported,
    /// each checked to be the model constructor's diagnostic for that
    /// stretch.
    fn unreadable_stretches(line: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let lexed = crate::parser::LexedSource::new(line, crate::lexer::COND_INITIAL)?;
        let region = lexed.whole_region().ok_or("a main tier line is a region")?;
        let findings = talkbank_model::ErrorCollector::new();
        let input = super::super::main_recovery::prepare_main_tier(&region, &findings);
        match read_main_tier(&region, &input, Boundary::AfterEnd)? {
            MainTierRead::Read(tier) => super::super::body_recovery::report_body_recovery(
                &tier.tier_body.contents,
                &region,
                &findings,
            ),
            MainTierRead::Refused(_) => return Err(format!("{line:?} was not read").into()),
        }
        findings
            .into_vec()
            .into_iter()
            .map(|reported| {
                let span = reported.location.span().ok_or("a located stretch")?;
                let text = line.get(span.to_range()).ok_or("a stretch of the line")?;
                let expected = talkbank_model::UnreadableContent::new(span, text)
                    .ok_or("a stretch is never empty")?
                    .diagnostic();
                assert_eq!(reported, expected, "{line:?}");
                Ok(text.to_owned())
            })
            .collect()
    }

    /// Guards: re2c keeps each unreadable stretch of a main tier as one item, found inside the
    ///   grammar in one parse: the item at the refusal, at its own bracket nesting, with the
    ///   annotations after it; an unclosed bracket without the terminator; each stretch reported
    ///   once. `<b@> [/]` was reported twice by the reparsing resegmenter this replaced.
    /// Kind: contract
    /// Not a type: which tokens make one stretch depends on the bracket nesting of the runtime
    ///   token stream, and where the grammar refuses is decided by the grammar at run time; the
    ///   item type and its diagnostic constructor fix only what is kept and how it is reported.
    /// State: none, each case lexes a literal line.
    /// Concurrency: none.
    #[test]
    fn each_unreadable_stretch_is_one_item_reported_once() -> Result<(), Box<dyn std::error::Error>>
    {
        for (line, kept) in [
            // Inside a bracket the item is the stretch, and the bracket closes.
            ("*CHI:\t<a b@ c> [/] d .\n", vec!["b@"]),
            ("*CHI:\t<b@> [/] x .\n", vec!["b@"]),
            ("*CHI:\t\u{201c}b@\u{201d} x .\n", vec!["b@"]),
            ("*CHI:\t\u{2039}b@\u{203a} x .\n", vec!["b@"]),
            // The annotations after the item go with it.
            ("*CHI:\tdog@j [/] cat .\n", vec!["dog@j [/]"]),
            // Never closed: the terminator is kept.
            ("*CHI:\thello <a b .\n", vec!["<a b"]),
            // Two unreadable items, one stretch each.
            ("*CHI:\tone two@ three@ four .\n", vec!["two@", "three@"]),
        ] {
            assert_eq!(unreadable_stretches(line)?, kept, "{line:?}");
        }
        Ok(())
    }
}
