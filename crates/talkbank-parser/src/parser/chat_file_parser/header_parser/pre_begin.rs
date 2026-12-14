//! Parsing for headers permitted before `@Begin`, over the generated typed
//! traversal.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#PID_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Font_Header>

use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, FreeTextNode, PreBeginHeaderChoice};
use crate::model::{Header, TextKind};
use crate::parser::typed_cst::Classified;
use tree_sitter::TreeCursor;

use talkbank_model::{ParseOutcome, Span};

use super::dispatch::content_header;
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{ContentSlot, HeaderSite};

/// Parse and append one pre-`@Begin` header line.
///
/// The document's pre-begin repeat is typed as the four-way
/// `PreBeginHeaderChoice` (`@PID`, `@Window`, `@Color words`, `@Font`),
/// and this matches it exhaustively; until 2026-09-09 the lowering handed
/// over the raw node and this matched `node.kind()` with a catch-all
/// reporting "unknown pre-begin header type", which the choice makes
/// unreachable. All four share one shape,
/// `seq(prefix, header_sep, optional(free_text), newline)`, and one reader,
/// the text-header reader every other text header uses.
pub fn handle_pre_begin_header<'tree>(
    header: Classified<'tree, '_, PreBeginHeaderChoice<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
    append: impl FnOnce(Span, Header),
) {
    let line = header.slice();
    let span = span_of(line.raw_node());
    let header = match parse_pre_begin_header(header.kind(), errors, cursor) {
        Ok(ParseOutcome::Parsed(header)) => header,
        // A source-admission fault, already reported by the reader. (An
        // unparsable body is not a rejection: it is kept as an unknown
        // header with its text.)
        Ok(ParseOutcome::Rejected) => return,
        Err(failure) => {
            crate::parser::typed_cst::report_cst_failure(line.raw_node(), failure, errors);
            return;
        }
    };
    append(span, header);
}

/// Decode the generated pre-begin choice for either document or fragment APIs.
/// Both consumers share this exhaustive dispatch; neither keeps a kind subset.
pub(crate) fn parse_pre_begin_header<'tree>(
    choice: PreBeginHeaderChoice<'tree, crate::generated_views::Bound<'_>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<Header>, crate::parser::typed_cst::CstFailure> {
    // One pre-`@Begin` text header: admit its envelope, then the shared text
    // reader over its `free_text` slot.
    macro_rules! text_header {
        ($typed:expr, $node:ident, $view:ident, $missing:literal, $kind:expr) => {{
            let typed = $typed;
            let view = crate::generated_views::$view::SourceView::of(typed, cursor)
                .map_err(crate::CstFailure::from)?;
            let site = HeaderSite::from_walk(view.walk());
            content_header::<FreeTextNode>(
                &site,
                view.body().part2(),
                &ContentSlot {
                    missing: $missing,
                    suggested_fix: None,
                },
                errors,
                $kind,
                cursor,
            )
        }};
    }
    Ok(match choice {
        PreBeginHeaderChoice::PidHeader(pid) => {
            text_header!(
                pid,
                PidHeaderNode,
                pid_header,
                "Missing PID value in @PID header",
                TextKind::Pid
            )
        }
        PreBeginHeaderChoice::WindowHeader(window) => text_header!(
            window,
            WindowHeaderNode,
            window_header,
            "Missing or invalid @Window geometry",
            TextKind::Window
        ),
        PreBeginHeaderChoice::ColorWordsHeader(color_words) => text_header!(
            color_words,
            ColorWordsHeaderNode,
            color_words_header,
            "Missing or invalid @Color words content",
            TextKind::ColorWords
        ),
        PreBeginHeaderChoice::FontHeader(font) => {
            text_header!(
                font,
                FontHeaderNode,
                font_header,
                "Missing or invalid @Font content",
                TextKind::Font
            )
        }
    })
}
