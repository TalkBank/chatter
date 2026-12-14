//! The verbs a header's typed content slot is read through, and the
//! `Header::Unknown` recovery they build: one owner for what the simple and
//! special header families, the pre-`@Begin` headers and `@Media` had each
//! written for themselves.

use crate::error::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, Generated, HeaderSepNode, KindNode, Placement, RuleOf, SourceBindingError,
    SourceBound, SourceMember, SourceSlice, SourceWalk, ValueHeaderSepNode,
};
use crate::model::{Header, HeaderContent, HeaderText, RecoveryText, WrittenSeparator};
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::BoundKind;
use crate::parser::typed_cst::CstFailure;
use talkbank_model::ParseOutcome;
use tree_sitter::{Node, TreeCursor};

/// Build `Header::Unknown` from malformed header input: the header's own text
/// with the reason the parser gave up. Unreadable text is a producer failure,
/// not a header whose text is the grammar node's name.
/// Shared by the simple and special header families, the pre-`@Begin`
/// headers and `@Media`, each of which had written its own copy.
pub(crate) fn unknown_header_from_node(
    header_actual: Node,
    input: &str,
    reason: impl Into<String>,
    suggested_fix: Option<&str>,
) -> Result<Header, SourceBindingError> {
    let text = input
        .get(header_actual.byte_range())
        .ok_or(SourceBindingError::InvalidRange)?;
    Ok(unknown_header_from_line(
        HeaderLine::of(text),
        reason,
        suggested_fix,
    ))
}

/// An `unsupported_header` node, a header name the model does not carry, kept
/// as `Header::Unknown` with its text. Its reason is the shared
/// [`MALFORMED_HEADER_CONTENT`](crate::model::MALFORMED_HEADER_CONTENT) when
/// it holds an ERROR, the reason re2c records for a catch-all line with a
/// malformed token, and "Unsupported header type" otherwise.
pub(crate) fn unsupported_header_from_node(
    header_actual: Node,
    input: &str,
) -> Result<Header, SourceBindingError> {
    let reason = if holds_error(header_actual) {
        crate::model::MALFORMED_HEADER_CONTENT
    } else {
        "Unsupported header type"
    };
    unknown_header_from_node(header_actual, input, reason, None)
}

/// The one builder of this backend's `Header::Unknown`: only a
/// [`HeaderLine`] can supply its text, so no recovery keeps a line
/// terminator that re2c's recovery of the same line does not.
fn unknown_header_from_line(
    line: HeaderLine<'_>,
    reason: impl Into<String>,
    suggested_fix: Option<&str>,
) -> Header {
    Header::Unknown {
        text: RecoveryText::observed(line.0),
        parse_reason: Some(reason.into()),
        suggested_fix: suggested_fix.map(str::to_string),
    }
}

/// A header's line as written, without the line terminator that ends it:
/// the text every `Header::Unknown` this backend keeps.
///
/// A header node's text ends with its `newline` token, while re2c's header
/// region stops before that token, so until this type the two backends kept
/// different text for the same malformed line, and tree-sitter's E525
/// message carried a line break. Built only by [`HeaderLine::of`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct HeaderLine<'src>(&'src str);

impl<'src> HeaderLine<'src> {
    /// The header node's text without its trailing `newline` token (the
    /// grammar's `\r\n`, `\r` or `\n`). A header that ends the input
    /// without a written terminator is its whole text. A continuation line
    /// break inside the content is content and is kept: the terminator is
    /// only the token that ends the header.
    fn of(header_text: &'src str) -> Self {
        match header_text.strip_suffix("\r\n") {
            Some(line) => Self(line),
            None => match header_text.strip_suffix(['\r', '\n']) {
                Some(line) => Self(line),
                None => Self(header_text),
            },
        }
    }
}

#[cfg(test)]
mod unknown_header_admission_tests {
    use super::*;
    use crate::generated_views::LanguagesHeaderNode;

    /// Guards: Header recovery retains original text while foreign source reads fail explicitly.
    /// Kind: contract
    /// Not a type: HeaderSite and CompleteBody retain the selected source-bound header across
    ///   content and recovery transitions. A parsed Languages header must preserve exact
    ///   unknown-header text after site release and reject an empty replacement source.
    /// State: A real reference CST supplies Languages nodes. Independent empty source is a
    ///   deliberate raw-boundary misuse witness and cannot be created from the bound reader.
    /// Concurrency: Each test owns its parsed source and diagnostic collector.
    #[test]
    fn unknown_header_retains_admitted_text_and_refuses_unreadable_source() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/tiers/mor-gra.cha"
        ));
        let parser = crate::TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("reference");
        let mut witnessed = 0;
        for region in parsed.root().expect("root").descendants() {
            let region = region.expect("readable descendant");
            let node = region.raw_node();
            let Some(header) = region.typed::<LanguagesHeaderNode>() else {
                continue;
            };
            let mut cursor = region.raw_node().walk();
            let view =
                crate::generated_views::languages_header::SourceView::of(header, &mut cursor)
                    .expect("reference header view");
            let site = HeaderSite::from_walk(view.walk());
            let observed =
                unknown_header_from_node(node, source, "boundary control", None).expect("readable");
            assert_eq!(site.unknown("boundary control", None), observed);
            let words = ContentSlot {
                missing: "boundary control",
                suggested_fix: None,
            };
            let errors = crate::error::ErrorCollector::new();
            let refused = {
                let selected = HeaderSite::from_walk(view.walk());
                words.refuse(&selected, "payload", &errors)
            };
            // Reporting selected the source already. Recovery needs neither
            // the temporary site nor a caller-selected replacement header.
            assert_eq!(refused.into_header(), observed);
            assert_eq!(errors.into_vec().len(), 1);
            let Header::Unknown { text, .. } = observed else {
                panic!("unknown header")
            };
            // The line without its terminator, as re2c keeps it.
            let line = &source[node.byte_range()];
            assert_eq!(text.to_string(), line.strip_suffix('\n').expect("a line"));
            assert!(matches!(
                unknown_header_from_node(node, "", "boundary control", None),
                Err(SourceBindingError::InvalidRange)
            ));
            witnessed += 1;
        }
        assert!(witnessed > 0);
    }
}

/// A placed header owns its diagnostic site and reads its separator from the
/// same walk. All slices come from the view's admitted source.
pub(crate) struct HeaderSite<'view, 'tree, 'src> {
    /// The header node, with its source.
    header: SourceSlice<'tree, 'src>,
    /// Every child of the header with its placement, from the header's walk.
    children: &'view [(SourceSlice<'tree, 'src>, Placement)],
    kind: &'static str,
}

impl<'view, 'tree, 'src> HeaderSite<'view, 'tree, 'src> {
    /// Retain the completed header walk for body admission.
    ///
    /// The kind is the walked rule's own, read from the walk's type, so a
    /// site cannot be labelled as another header's.
    pub(crate) fn from_walk<const KIND: usize>(
        walk: &'view SourceWalk<'tree, 'src, RuleOf<Generated, KIND>>,
    ) -> Self {
        Self {
            header: walk.source(),
            children: walk.children(),
            kind: KindNode::<'tree, Generated, KIND>::KIND.name,
        }
    }

    /// The header node itself.
    pub(crate) fn actual(&self) -> Node<'tree> {
        self.header.raw_node()
    }

    /// The kind of the native header described by the view.
    pub(crate) fn kind(&self) -> &'static str {
        self.kind
    }

    /// Report siblings that the same header view listed as recovery.
    pub(crate) fn surface_displaced(&self, errors: &impl ErrorSink) {
        super::error_checking::surface_listed_children(self.children, self.kind(), errors);
    }

    fn line(&self) -> HeaderLine<'src> {
        HeaderLine::of(self.header.text())
    }

    /// The `Header::Unknown` recovery for this header, with `reason`.
    pub(crate) fn unknown(&self, reason: impl Into<String>, suggested_fix: Option<&str>) -> Header {
        unknown_header_from_line(self.line(), reason, suggested_fix)
    }

    /// Refuse content the header's own reader found malformed: report it
    /// (E316) at the header and keep the header as unknown with `reason`, the
    /// counterpart of re2c's refusal of the same line.
    pub(crate) fn refuse_content(&self, reason: &str, errors: &impl ErrorSink) -> Header {
        errors.report(ParseError::at_span(
            ErrorCode::UnparsableContent,
            span_of(self.actual()),
            reason,
        ));
        self.unknown(reason, None)
    }

    /// The header's separator, when its colon and tab were both written:
    /// the separator node's own text, admitted by the model. A colon whose
    /// tab is a recovery placeholder (zero-width, E303) is no written
    /// separator.
    fn written_separator(
        &self,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<Option<WrittenSeparator>, CstFailure> {
        for &(child, placement) in self.children {
            if !matches!(placement, Placement::Placed { .. }) || child.raw_node().is_missing() {
                continue;
            }
            if let Some(separator) = child.typed::<HeaderSepNode>() {
                return Ok(WrittenSeparator::admit(separator.text()));
            }
            let Some(value_separator) = child.typed::<ValueHeaderSepNode>() else {
                continue;
            };
            let view =
                crate::generated_views::value_header_sep::SourceView::of(value_separator, cursor)?;
            let whole = child.raw_node().byte_range();
            let end = match view.body().part3() {
                SourceMember::Present(lead) | SourceMember::Missing(lead) => {
                    lead.raw_node().start_byte()
                }
                SourceMember::Absent => whole.end,
            };
            let text = child
                .source()
                .get(whole.start..end)
                .ok_or(SourceBindingError::InvalidRange)?;
            return Ok(WrittenSeparator::admit(text));
        }
        Ok(None)
    }

    /// What a header with nothing after its separator is, once it is known
    /// to hold no unparsable text: the empty state, when the separator was
    /// written, else a malformed header.
    fn empty_body<'w>(
        &self,
        complete: CompleteBody<()>,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<WrittenSeparator, ContentReadError<'src, 'w>> {
        let CompleteBody(()) = complete;
        match self.written_separator(cursor) {
            Ok(Some(separator)) => Ok(separator),
            Ok(None) => Err(ContentReadError::Unseparated),
            Err(failure) => Err(ContentReadError::Producer(failure)),
        }
    }

    /// The one decision of whether a header's body is all that was written:
    /// `body` (read from this same header) comes back proven
    /// [`CompleteBody`] when no node of the header is or holds an ERROR
    /// node, and is refused as unparsable text
    /// ([`ContentReadError::Unparsable`]) otherwise.
    ///
    /// An ERROR holds text no slot of the header does: `@Situation:` and a
    /// tab, then `at`, a NUL and `home`, parses `at` as the body and the rest
    /// as an ERROR beside it. Lowering the body would build a header from the
    /// part before the ERROR and silently drop the rest; re2c, whose lexer
    /// marks the same bytes malformed, keeps the line as an unknown header.
    /// The whole header is judged, not only what follows its separator: an
    /// ERROR between a participant and the colon, inside the separator, or
    /// after a gem's bare marker drops text just the same. Every header
    /// family's content reaches the model through this one check
    /// ([`read_view_body`], [`read_empty_body`], a gem's bare form and the `@Types`
    /// field group), so none can lower partial content.
    ///
    /// A MISSING placeholder is not judged here. It is zero-width, so it
    /// drops no text; the reader of the slot it stands in refuses it with
    /// that slot's own recovery and diagnostic (the whole-tree backstop does
    /// not report every placeholder, so refusing one here as unparsable
    /// would leave it unreported); and a header that ends the input without
    /// a line terminator carries one in its `newline` position, which is no
    /// defect at all.
    pub(crate) fn complete_body<'w, B>(
        &self,
        body: B,
    ) -> Result<CompleteBody<B>, ContentReadError<'src, 'w>> {
        if holds_error(self.actual()) {
            Err(ContentReadError::Unparsable)
        } else {
            Ok(CompleteBody(body))
        }
    }
}

/// Whether `node` is, or has among its descendants, an ERROR node. Only a
/// subtree tree-sitter flags as holding recovery is walked, so a clean
/// subtree costs one flag read.
fn holds_error(node: Node<'_>) -> bool {
    if node.is_error() {
        return true;
    }
    if !node.has_error() {
        return false;
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).any(holds_error)
}

/// A header body proven complete: nothing after the header's separator is
/// or holds an ERROR node, so the body is all the text the author wrote and
/// not the part of it before an ERROR.
///
/// Issued only by [`HeaderSite::complete_body`], the one place that decision
/// is made; its field is private to this module, so a [`Body::Written`], the
/// only state that lowers content, cannot be built without it.
pub(crate) struct CompleteBody<B>(B);

impl<B> CompleteBody<B> {
    /// The proven body.
    pub(crate) fn into_inner(self) -> B {
        self.0
    }

    /// The proof apart from the slot it was judged with, so the body read
    /// from that slot can carry it ([`CompleteBody::holding`]).
    fn split(self) -> (CompleteBody<()>, B) {
        (CompleteBody(()), self.0)
    }
}

impl CompleteBody<()> {
    /// The same header's proof, now holding the body read from it.
    fn holding<B>(self, body: B) -> CompleteBody<B> {
        CompleteBody(body)
    }
}

/// A content slot that did not deliver, its diagnostic already reported:
/// the header's admitted text and the words of the slot that refused.
/// Recovery consumes this evidence without selecting a header a second time.
/// The borrowed payload avoids constructing a full Header on the error path.
#[derive(Debug)]
pub(crate) struct Refused<'source, 'w> {
    line: HeaderLine<'source>,
    words: &'w ContentSlot<'w>,
}

impl Refused<'_, '_> {
    /// The `Header::Unknown` for the same header whose slot was refused.
    pub(crate) fn into_header(self) -> Header {
        unknown_header_from_line(self.line, self.words.missing, self.words.suggested_fix)
    }
}

/// Structural recovery may retain an unknown header; a producer fault may not.
#[derive(Debug)]
pub(crate) enum ContentReadError<'source, 'w> {
    /// The recovery diagnostic was already reported by the slot owner.
    Recovery(Refused<'source, 'w>),
    /// An ERROR stands where the grammar-optional content belongs, or
    /// anywhere else in the header ([`HeaderSite::complete_body`]):
    /// the text is unparsable, which the whole-tree backstop reports (E316).
    /// Neither empty content nor a header of this kind can be built from it,
    /// so the header is kept as unknown with its text, the recovery every
    /// other malformed header gets and the one re2c builds for the same line.
    Unparsable,
    /// Nothing follows a separator whose tab was not written (a colon alone,
    /// which the whole-tree pass reports as E303): a malformed header, kept
    /// as unknown with its text, never the empty state.
    Unseparated,
    /// Source admission failed; the dispatch boundary must report this fault.
    Producer(CstFailure),
}

impl ContentReadError<'_, '_> {
    /// Finish at a diagnostic-sink boundary without fabricating fault recovery.
    pub(crate) fn into_outcome(
        self,
        site: &HeaderSite<'_, '_, '_>,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Header> {
        match self {
            Self::Recovery(refused) => ParseOutcome::parsed(refused.into_header()),
            // The reason is the model's one constant, which re2c records
            // for the same line; the diagnostic (E316) is the whole-tree
            // backstop's, which names the text.
            Self::Unparsable => {
                ParseOutcome::parsed(site.unknown(crate::model::MALFORMED_HEADER_CONTENT, None))
            }
            Self::Unseparated => {
                ParseOutcome::parsed(site.unknown("Header colon is not followed by its tab", None))
            }
            Self::Producer(failure) => {
                crate::parser::typed_cst::report_cst_failure(site.actual(), failure, errors);
                ParseOutcome::rejected()
            }
        }
    }
}

/// What a header says when its content slot does not deliver: the reason
/// recorded on the `Header::Unknown` recovery, and the fix to suggest with
/// it. The node kinds the diagnostic names come from the typed nodes
/// themselves (`NamedKind::KIND.name`), never from a string the caller spells.
#[derive(Debug)]
pub(crate) struct ContentSlot<'a> {
    /// The `parse_reason` of the `Header::Unknown` built when the slot fails.
    pub missing: &'a str,
    /// The `suggested_fix` beside that reason, when the header has one.
    pub suggested_fix: Option<&'a str>,
}

impl<'w> ContentSlot<'w> {
    /// Report a missing/recovered payload using the family's existing policy.
    fn refuse<'source>(
        &'w self,
        site: &HeaderSite<'_, '_, 'source>,
        child_kind: &str,
        errors: &impl ErrorSink,
    ) -> Refused<'source, 'w> {
        let node = site.actual();
        errors.report(ParseError::new(
            ErrorCode::TreeParsingError,
            DiagnosticLocation::new(span_of(node)),
            format!("Missing expected {child_kind} node in {}", site.kind()),
        ));
        Refused {
            line: site.line(),
            words: self,
        }
    }
}

/// Read a required selected field. A missing source fails through the
/// field's recovery policy without supplying fabricated content.
pub(crate) fn read_view_content<'tree, 'source, 'w, T>(
    site: &HeaderSite<'_, 'tree, 'source>,
    member: SourceMember<'tree, 'source>,
    words: &'w ContentSlot<'w>,
    errors: &impl ErrorSink,
) -> Result<SourceBound<'tree, 'source, T>, ContentReadError<'source, 'w>>
where
    T: BoundKind<'tree>,
{
    match member {
        SourceMember::Present(child) => child.typed::<T>().ok_or(ContentReadError::Producer(
            CstFailure::DeterministicRuleMismatch { rule: site.kind() },
        )),
        SourceMember::Missing(_) | SourceMember::Absent => Err(ContentReadError::Recovery(
            words.refuse(site, T::KIND.name, errors),
        )),
    }
}

/// What a header's grammar-optional body held, read once.
pub(crate) enum Body<'source, B> {
    /// Nothing, or only whitespace, after a written separator: the empty
    /// state, which only this evidence can make.
    Empty(WrittenSeparator),
    /// Content: the body and its text, proven nonblank, the body proven to
    /// be all that was written ([`CompleteBody`]).
    Written {
        /// The body, for a header whose content has its own grammar.
        body: CompleteBody<B>,
        /// The body's text, from the one emptiness decision.
        text: HeaderText<'source>,
    },
}

/// A deterministic view already owns the actual source of each selected
/// member. Reading one never creates a second range carrier.
pub(crate) fn read_view_body<'tree, 'source, 'w, T>(
    site: &HeaderSite<'_, 'tree, 'source>,
    content: SourceMember<'tree, 'source>,
    words: &'w ContentSlot<'w>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<Body<'source, SourceBound<'tree, 'source, T>>, ContentReadError<'source, 'w>>
where
    T: BoundKind<'tree>,
{
    let (complete, content) = site.complete_body(content)?.split();
    let body = match content {
        SourceMember::Present(content) => content.typed::<T>().ok_or(
            ContentReadError::Producer(CstFailure::DeterministicRuleMismatch { rule: site.kind() }),
        )?,
        SourceMember::Missing(_) => {
            return Err(ContentReadError::Recovery(words.refuse(
                site,
                T::KIND.name,
                errors,
            )));
        }
        SourceMember::Absent => return site.empty_body(complete, cursor).map(Body::Empty),
    };
    classify_body(site, complete, body, words, errors, cursor)
}

fn classify_body<'tree, 'source, 'w, T>(
    site: &HeaderSite<'_, 'tree, 'source>,
    complete: CompleteBody<()>,
    body: SourceBound<'tree, 'source, T>,
    words: &'w ContentSlot<'w>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<Body<'source, SourceBound<'tree, 'source, T>>, ContentReadError<'source, 'w>>
where
    T: BoundKind<'tree>,
{
    match HeaderContent::classify(body.text()) {
        HeaderContent::Text(text) => Ok(Body::Written {
            body: complete.holding(body),
            text,
        }),
        // A body whose only content is recovery placeholders supplies no
        // text, but it is a recovery, not an empty header.
        HeaderContent::Blank if body.raw_node().has_error() => Err(ContentReadError::Recovery(
            words.refuse(site, T::KIND.name, errors),
        )),
        HeaderContent::Blank => site.empty_body(complete, cursor).map(Body::Empty),
    }
}

/// Read the empty state of a header whose body is not a single slot (the
/// `@Types` field group): the same separator and recovery rules
/// [`read_view_body`] applies.
pub(crate) fn read_empty_body<'tree, 'source, 'w>(
    site: &HeaderSite<'_, 'tree, 'source>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<WrittenSeparator, ContentReadError<'source, 'w>> {
    site.complete_body(())
        .and_then(|complete| site.empty_body(complete, cursor))
}
