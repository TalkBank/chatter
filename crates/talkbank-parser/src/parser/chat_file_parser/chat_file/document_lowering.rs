//! Lower the generated document and line carriers in source order.
//!
//! The generated fields keep their source through marker emission, regular
//! line lowering and recovery. Source readability is admitted before a
//! recovery handler reads text. A missing anchor remains absent so header
//! validation can report it. Local findings stay on their recovery ranges
//! so the whole-document backstop can suppress duplicate diagnostics.
//!
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::lowering_lines::{HeldLines, LineSink, RecoveryPlace};
use super::plan_decision::{PlanDecision, PlanEntry};
use crate::CstFailure;
use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};
use crate::generated_views::PlacedWalk;
use crate::generated_views::{
    AsRawNode, BeginHeaderNode, BlankLineNode, EndHeaderNode, LineNode, MainTierNode, Placement,
    PreBeginHeaderChoice, Recovery, SourceBound, SourceMember, SourceSlice, UnsupportedLineNode,
    Utf8HeaderNode, UtteranceNode, Verdict, line as line_view,
};
use crate::model::Header;
use crate::node_types::{BLANK_LINE, UNSUPPORTED_LINE};
use crate::parser::ChildCapacity;
use crate::parser::chat_file_parser::header_parser::{handle_pre_begin_header, parse_header_node};
use crate::parser::chat_file_parser::utterance_parser::{
    recover_flattened_main_tier, recover_wrapped_main_tier,
};
use crate::parser::node_span::span_of;
use crate::parser::terminal_main_tier::{
    FlattenedMainTier, refused_last_line, rejected_terminal_main,
};
use crate::parser::tree_parsing::parser_helpers::{analyze_error_node, surface_displaced_node};
use crate::parser::typed_cst::Classified;
use crate::parser::typed_cst::{report_cst_failure, required_view_member};
use talkbank_model::model::UnreadableLine;
use talkbank_model::{DocumentLines, ParseOutcome, Span};

/// Parser-state for the document/line entry point.
///
/// Generated field projections supply source identity to each handler. The
/// accumulated lines belong to the [`LineSink`] during the walk and
/// are handed back via [`Self::lower`].
pub(super) struct DocumentLowering<'a, 'sink, 'l, S: talkbank_model::FunnelSink> {
    /// Diagnostic sink that recovery diagnostics are reported to.
    errors: &'sink S,
    /// File-order `Line` values accumulated during the walk.
    lines: &'l mut dyn LineSink<'a>,
    recovered_end: Option<Span>,
    recovered_end_candidate: Option<Span>,
}

impl<'a, S: talkbank_model::FunnelSink> DocumentLowering<'a, '_, '_, S> {
    /// Consume the producer-bound root and the plan entry. Source text and
    /// child capacity are derived here; callers cannot supply either
    /// independently of its tree. The decided plan comes back with the lines:
    /// an entry needing headers is decided here, once, after the last header
    /// is lowered, and only then are its held utterances lowered.
    pub(super) fn lower<P: PlanDecision>(
        root: crate::parser::document_root::DocumentRoot<'a>,
        errors: &S,
        entry: PlanEntry<'_, P>,
    ) -> (DocumentLines, P::Lowered) {
        match entry {
            PlanEntry::Decided(plan) => P::lower_direct(root, errors, plan),
            PlanEntry::AfterHeaders(select) => {
                let mut held = HeldLines::with_capacity(ChildCapacity::for_node(root.node()));
                DocumentLowering::walk(root, errors, &mut held);
                held.lower(errors, select)
            }
        }
    }

    /// Walk the document once, emitting lines into the selected sink.
    pub(super) fn walk(
        root: crate::parser::document_root::DocumentRoot<'a>,
        errors: &S,
        lines: &mut dyn LineSink<'a>,
    ) {
        let mut lowering = DocumentLowering {
            errors,
            lines,
            recovered_end: None,
            recovered_end_candidate: None,
        };
        let root_node = root.node();
        let source = root.source();
        if let Err(error) = root.for_each_part(|part| match part {
            crate::parser::document_root::DocumentPart::Document(view) => {
                lowering.lower_document(view.walk());
            }
            crate::parser::document_root::DocumentPart::Recovered(view) => {
                lowering.lower_document(view.walk());
            }
            crate::parser::document_root::DocumentPart::Recovery(node) => {
                lowering.handle_bound_top_level_error(node);
            }
        }) {
            crate::parser::typed_cst::report_cst_failure(root_node, source, error, errors);
        }
    }

    /// Consume placed lines and report direct ERROR siblings in source order.
    /// Displaced terminal tokens retain the same source for the EOF policy.
    fn lower_document<O>(&mut self, walk: &PlacedWalk<SourceSlice<'a, 'a>, O>) {
        self.report_duplicate_end_headers(walk.source().source());
        let mut end = None;
        let mut unexpected = Vec::new();
        for &(child, placement) in walk.children() {
            match placement {
                Placement::Placed { .. } if !child.raw_node().is_missing() => {
                    let span = span_of(child.raw_node());
                    if child.typed::<Utf8HeaderNode>().is_some() {
                        self.lines.header(span, Header::Utf8);
                    } else if child.typed::<BeginHeaderNode>().is_some() {
                        self.lines.header(span, Header::Begin);
                    } else if child.typed::<EndHeaderNode>().is_some() {
                        self.lines.header(span, Header::End);
                        end = Some(span);
                    } else if let Some(line) = child.typed::<LineNode>() {
                        self.dispatch_line(line);
                    } else if let Some(header) = Classified::<PreBeginHeaderChoice>::of(child) {
                        handle_pre_begin_header(header, self.errors, |span, model| {
                            self.lines.header(span, model);
                        });
                    } else {
                        report_cst_failure(
                            child.raw_node(),
                            child.source(),
                            CstFailure::DeterministicRuleMismatch {
                                rule: "full_document",
                            },
                            self.errors,
                        );
                    }
                }
                Placement::Listed(Recovery::Error) if end.is_none() => {
                    self.handle_bound_top_level_error(child);
                }
                Placement::Listed(_) => unexpected.push(child),
                Placement::Placed { .. } | Placement::Extra => {}
            }
        }

        let candidate = self.recovered_end_candidate.take();
        if let Some(span) = candidate
            && end.is_none()
        {
            self.recovered_end = Some(span);
            self.lines.header(span, Header::End);
        }
        self.lower_displaced(&unexpected, end);
    }

    fn lower_displaced(&mut self, unexpected: &[SourceSlice<'a, 'a>], end: Option<Span>) {
        let end_absent = end.is_none() && self.recovered_end.is_none();
        for (index, field) in unexpected.iter().copied().enumerate() {
            let span = span_of(field.raw_node());
            let text = field.source().get(span.to_range()).and_then(|text| {
                text.strip_suffix("\r\n")
                    .or_else(|| text.strip_suffix(['\r', '\n']))
                    .or(Some(text))
            });
            if text == Some("@End") && end.is_none() {
                self.recovered_end = Some(span);
                self.lines.header(span, Header::End);
                self.keep_unreadable(field.source(), span.to_range());
                continue;
            }
            if self.recovered_end.is_some() {
                let span = span_of(field.raw_node());
                let text = field
                    .source()
                    .get(span.to_range())
                    .unwrap_or("line after @End");
                self.errors.report(ParseError::new(
                    ErrorCode::UnparsableContent,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(field.source(), span, text),
                    "Content follows the explicit @End boundary".to_string(),
                ));
                self.keep_unreadable(field.source(), span.to_range());
                continue;
            }
            if let Some(flattened) = FlattenedMainTier::admit(unexpected, index) {
                // A flat tier owns the rest of the input.
                let extent = field.raw_node().start_byte()..field.source().len();
                let refused = flattened
                    .refused_last_line(unexpected.iter().skip(index).map(|f| f.raw_node()))
                    .filter(|_| end_absent);
                let lowered = recover_flattened_main_tier(flattened, self.errors, refused);
                self.lower_terminal_main(field, extent, lowered);
                // A recognized flat tier owns the complete remaining suffix.
                break;
            }
            let node = field.raw_node();
            if node.end_byte() == field.source().len()
                && let Some(main) = field.typed::<MainTierNode>()
            {
                let refused =
                    refused_last_line(main.raw_node(), main.source()).filter(|_| end_absent);
                let lowered = recover_wrapped_main_tier(main, self.errors, refused);
                self.lower_terminal_main(field, node.byte_range(), lowered);
                continue;
            }
            if end_absent && let Some(final_line) = rejected_terminal_main(field) {
                self.errors.report(final_line.diagnostic());
                self.keep_unreadable(field.source(), final_line.span().to_range());
                break;
            }
            surface_displaced_node(
                field.language_node(),
                field.source(),
                "full_document",
                self.errors,
            );
        }
    }

    /// Keep `range` of `source` as an unreadable line, when it is a
    /// run of whole lines. Owed: a recovery range that does not open a line
    /// is still only reported.
    fn keep_unreadable(&mut self, source: &str, range: std::ops::Range<usize>) {
        if let Some(line) = UnreadableLine::of_lines(source, range) {
            self.lines.unreadable(line);
        }
    }

    fn report_duplicate_end_headers(&mut self, source: &str) {
        let bytes = source.as_bytes();
        let mut line_start = 0;
        let mut end_count = 0;
        let mut index = 0;
        while index < bytes.len() {
            if bytes[index] == b'\r' || bytes[index] == b'\n' {
                if &bytes[line_start..index] == b"@End" {
                    end_count += 1;
                    if end_count == 2 {
                        let span = Span::new(line_start, index);
                        self.errors.report(ParseError::new(
                            ErrorCode::DuplicateHeader,
                            DiagnosticLocation::new(span),
                            ErrorContext::new(source, span, "@End"),
                            "Duplicate @End header".to_string(),
                        ));
                    }
                }
                if bytes[index] == b'\r' && bytes.get(index + 1) == Some(&b'\n') {
                    index += 2;
                } else {
                    index += 1;
                }
                line_start = index;
            } else {
                index += 1;
            }
        }
        if line_start < bytes.len() && &bytes[line_start..] == b"@End" {
            end_count += 1;
            if end_count == 2 {
                let span = Span::new(line_start, bytes.len());
                self.errors.report(ParseError::new(
                    ErrorCode::DuplicateHeader,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(source, span, "@End"),
                    "Duplicate @End header".to_string(),
                ));
            }
        }
    }

    /// Lower a main tier left at the end of the input, over `extent`; a
    /// refused one is kept as an unreadable line over that extent.
    fn lower_terminal_main(
        &mut self,
        site: SourceSlice<'a, 'a>,
        extent: std::ops::Range<usize>,
        terminal: ParseOutcome<crate::model::Utterance>,
    ) {
        match terminal {
            ParseOutcome::Parsed(utterance) => self.lines.terminal(utterance),
            ParseOutcome::Rejected => self.keep_unreadable(site.source(), extent),
        }
    }

    fn handle_bound_top_level_error(&mut self, bound: crate::generated_views::SourceSlice<'_, '_>) {
        if bound.text().trim_end_matches(['\r', '\n']) == "@End" {
            let span = span_of(bound.raw_node());
            self.recovered_end_candidate = Some(span);
            self.keep_unreadable(bound.source(), span.to_range());
            return;
        }
        match crate::parser::tree_parsing::header::recover_languages_header(bound) {
            Ok(Some(header)) => {
                self.lines.header(span_of(bound.raw_node()), header);
                // The recovered header holds its damage as a recovery state
                // of its own, which admission refuses; no utterance record.
                let _recorded_by_header = analyze_error_node(bound, self.errors);
                return;
            }
            Ok(None) => {}
            Err(error) => {
                crate::parser::typed_cst::report_cst_failure(
                    bound.raw_node(),
                    bound.source(),
                    error,
                    self.errors,
                );
                return;
            }
        }
        let tier = match super::recovered_tier::read(bound) {
            Ok(tier) => tier,
            Err(error) => {
                crate::parser::typed_cst::report_cst_failure(
                    bound.raw_node(),
                    bound.source(),
                    error,
                    self.errors,
                );
                return;
            }
        };
        // Recovery can include syntax beyond the recognized tier. Preserve the
        // conservative alignment taint even when its raw tier was retained.
        // Do not narrow taint by reparsing a percent prefix; any preceding
        // alignment may be affected. Bytes no utterance took are kept as an
        // unreadable line. The taint carries the error reported for
        // the region, so it is reported first.
        let reported = analyze_error_node(bound, self.errors);
        match self
            .lines
            .recover(tier, span_of(bound.raw_node()), reported)
        {
            RecoveryPlace::Attached => {}
            RecoveryPlace::Unattached => {
                self.keep_unreadable(bound.source(), bound.raw_node().byte_range());
            }
        }
    }

    /// Lower the selected line content and its unplaced recovery from one walk.
    fn dispatch_line(&mut self, line: SourceBound<'a, 'a, LineNode<'a>>) {
        const RULE: &str = "line";
        let view =
            crate::generated_views::line::SourceView::of(line).map_err(crate::CstFailure::from);
        let view = match view {
            Ok(view) => view,
            Err(fault) => {
                report_cst_failure(line.raw_node(), line.source(), fault, self.errors);
                return;
            }
        };
        if view.walk().verdict() == Verdict::Disagrees && !line.raw_node().has_error() {
            report_cst_failure(
                line.raw_node(),
                line.source(),
                CstFailure::DeterministicRuleMismatch { rule: RULE },
                self.errors,
            );
            return;
        }
        if let Err(fault) = self.lower_line_choice(view.body()) {
            report_cst_failure(line.raw_node(), line.source(), fault, self.errors);
        }
        for &(child, placement) in view.walk().children() {
            match placement {
                Placement::Listed(Recovery::Error) => self.lower_line_error(child),
                Placement::Listed(Recovery::Unexpected) => {
                    crate::parser::tree_parsing::parser_helpers::surface_displaced_node(
                        child.language_node(),
                        child.source(),
                        RULE,
                        self.errors,
                    );
                }
                Placement::Placed { .. } | Placement::Extra => {}
            }
        }
    }

    fn lower_line_choice(
        &mut self,
        choice: line_view::Choice0<SourceSlice<'a, 'a>>,
    ) -> Result<(), CstFailure> {
        const RULE: &str = "line";
        match choice {
            line_view::Choice0::Alternative0(SourceMember::Present(header)) => {
                let node = header.raw_node();
                match parse_header_node(header, self.errors) {
                    ParseOutcome::Parsed(model) => self.lines.header(span_of(node), model),
                    ParseOutcome::Rejected => {
                        self.keep_unreadable(header.source(), node.byte_range())
                    }
                }
            }
            line_view::Choice0::Alternative1(member @ SourceMember::Present(_)) => {
                let utterance = required_view_member::<UtteranceNode>(member, RULE, "utterance")?;
                self.lines.utterance(utterance);
            }
            line_view::Choice0::Alternative2(member @ SourceMember::Present(_)) => {
                let blank = required_view_member::<BlankLineNode>(member, RULE, "blank_line")?;
                self.lower_blank_line(blank);
            }
            line_view::Choice0::Alternative3(member @ SourceMember::Present(_)) => {
                let unsupported =
                    required_view_member::<UnsupportedLineNode>(member, RULE, "unsupported_line")?;
                self.report_unsupported_line(unsupported);
                self.keep_unreadable(unsupported.source(), unsupported.raw_node().byte_range());
            }
            line_view::Choice0::Alternative0(SourceMember::Missing(_) | SourceMember::Absent)
            | line_view::Choice0::Alternative1(SourceMember::Missing(_) | SourceMember::Absent)
            | line_view::Choice0::Alternative2(SourceMember::Missing(_) | SourceMember::Absent)
            | line_view::Choice0::Alternative3(SourceMember::Missing(_) | SourceMember::Absent)
            | line_view::Choice0::Absent => {}
        }
        Ok(())
    }

    fn lower_line_error(&mut self, child: SourceSlice<'a, 'a>) {
        let range = child.raw_node().byte_range();
        if child.text().trim_end_matches(['\r', '\n']) == "@End" {
            self.recovered_end_candidate = Some(span_of(child.raw_node()));
            self.keep_unreadable(child.source(), range);
            return;
        }
        self.keep_unreadable(child.source(), range);
        let _recorded_by_line = analyze_error_node(child, self.errors);
    }

    fn lower_blank_line(&mut self, blank: SourceBound<'a, 'a, BlankLineNode<'a>>) {
        let node = blank.raw_node();
        let source = blank.source();
        // The grammar represents a blank line as a `blank_line` node
        // (CLAN CHECK 91: blank lines are not allowed). Under error
        // recovery, though, the node can cover just the trailing
        // newline of a NON-blank malformed line (a speaker-less
        // `*:` tier, as seen in real transcripts), and "blank lines are
        // not allowed" on a visibly non-blank line sends the reader
        // hunting for a line that does not exist. A genuine blank
        // line's newline sits at a line boundary: the node starts
        // the file or is preceded by another newline. One-byte
        // boundary probe, the same class of check as the
        // span-adjacency rules; the malformed line already carries
        // its own diagnostics.
        let start = node.start_byte();
        // The model's one owner of where a line opens (never between
        // the CR and LF of a CRLF), shared with re2c.
        let at_line_boundary = talkbank_model::LineStart::of(source, start).is_some();
        if at_line_boundary {
            self.errors.report(ParseError::new(
                ErrorCode::BlankLineNotAllowed,
                DiagnosticLocation::from_offsets(start, node.end_byte()),
                ErrorContext::new(
                    source,
                    talkbank_model::Span::new(start, node.end_byte()),
                    BLANK_LINE,
                ),
                "Blank lines are not allowed".to_string(),
            ));
            // The refused blank line stays in the model as an
            // unreadable line with no bytes, as re2c keeps it.
            self.keep_unreadable(source, start..node.end_byte());
        }
    }

    /// E326 for an `unsupported_line` whose text could be read: the
    /// classification the arm in [`Self::dispatch_line`] used to carry inline.
    fn report_unsupported_line(&self, line: SourceBound<'a, 'a, UnsupportedLineNode<'a>>) {
        let line_span = span_of(line.raw_node());
        let text = line.text().trim();
        // An `unsupported_line` only matches lines that do NOT begin
        // with `*`, `@`, `%`, or a tab, so a line whose TRIMMED text
        // begins with one of those is a recognisable CHAT line pushed
        // off column 1 by leading whitespace. Say so: "Unsupported
        // line skipped" alone sends the reader hunting for junk when
        // the fix is deleting one space.
        // This is a diagnostic hint derived from the already-reported
        // line text, not model construction.
        let report = |message: String| {
            ParseError::new(
                ErrorCode::UnexpectedLineType,
                DiagnosticLocation::new(line_span),
                ErrorContext::new(line.source(), line_span, UNSUPPORTED_LINE),
                message,
            )
        };
        let indented = |kind: &str| {
            report(format!(
                "Unsupported line skipped: {} (looks like {kind} line pushed off \
                 column 1; it must begin at column 1)",
                text
            ))
            .with_suggestion("Remove the leading whitespace so the line starts at column 1")
        };
        let error = match text.chars().next() {
            Some('%') => indented("a dependent tier"),
            Some('*') => indented("a main tier"),
            Some('@') => indented("a header"),
            _ => report(format!("Unsupported line skipped: {text}")),
        };
        self.errors.report(error);
    }
}
