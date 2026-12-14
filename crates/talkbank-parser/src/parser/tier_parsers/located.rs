//! A native dependent tier whose exact source owns geometry and lowering.

use crate::generated_views::{
    AsRawNode, Placement, Recovery, SourceBindingError, SourceBound, SourceMember, SourceSlice,
    SourceWalk, TierSepNode,
};
use crate::parser::node_span::span_of;
use crate::parser::tier_parsers::admission::TierAdmission;
use crate::parser::tier_parsers::standard_tier::StandardTierNode;
use crate::parser::tree_parsing::parser_helpers::surface_source_displaced;
use crate::parser::typed_cst::BoundKind;
use crate::parser::typed_cst::{CstFailure, required_view_member};
use talkbank_model::model::dependent_tier::{
    DependentTier, DependentTierContentSpan, DependentTierEntry, StructuredTierLabel,
    UnparsedStructuredTier,
};
use talkbank_model::model::{FreeTextBody, UnreadableTextTier};
use talkbank_model::{ErrorSink, ParseOutcome, RecoveryFinding, Span, TierFindings};
use tree_sitter::TreeCursor;

/// What lowering one dependent-tier line yields: its entry, or the
/// [`RecoveryFinding`] of the error reported for the line when no tier is
/// kept. The utterance records a refused line as a dropped tier with that
/// finding, so a lowering cannot lose a line without the record of why.
pub(in crate::parser) type TierLowered = Result<DependentTierEntry, RecoveryFinding>;

/// A tier body a reader parsed, or the refusal of the line whose body it
/// rejected: the error the reader reported into `errors`, or, should it have
/// reported none, a tool failure at the tier (`span`) saying so.
pub(in crate::parser) fn admit_body<T, S: ErrorSink + ?Sized>(
    outcome: ParseOutcome<T>,
    span: Span,
    errors: &TierFindings<'_, S>,
) -> Result<T, RecoveryFinding> {
    match outcome {
        ParseOutcome::Parsed(body) => Ok(body),
        ParseOutcome::Rejected => Err(errors.refusal(
            span,
            "a dependent tier's body was rejected with no error reported",
        )),
    }
}

/// Reject unreadable free text before a tier reader can emit a second finding.
pub(in crate::parser) fn unreadable_text(
    tier: SourceSlice<'_, '_>,
    span: talkbank_model::Span,
    errors: &impl ErrorSink,
) -> Option<DependentTier> {
    match UnreadableTextTier::judge_line(tier.text(), span, errors) {
        FreeTextBody::Unreadable(marker) => Some(DependentTier::UnreadableText(marker)),
        FreeTextBody::Readable | FreeTextBody::NotJudged => None,
    }
}

/// The exact body excludes the selected prefix, separator and line ending.
pub(in crate::parser) fn content_range<'tree>(
    tier: Span,
    separator: SourceBound<'tree, '_, TierSepNode<'tree>>,
    end: Option<usize>,
) -> Result<Option<DependentTierContentSpan>, CstFailure> {
    let Some(end) = end else { return Ok(None) };
    DependentTierContentSpan::try_new(tier, separator.raw_node().end_byte(), end)
        .map(Some)
        .map_err(|_| SourceBindingError::InvalidRange.into())
}

/// A located body can be ordinary, genuinely omitted, or native recovery.
#[derive(Clone, Copy)]
pub(in crate::parser) enum FlatBody<'tree, 'source, T: BoundKind<'tree>> {
    Present(SourceBound<'tree, 'source, T>),
    Absent,
    Missing(SourceSlice<'tree, 'source>),
    Error(SourceSlice<'tree, 'source>),
}

/// Geometry and body selection computed from one deterministic walk.
pub(in crate::parser) struct LocatedFlatTier<'tree, 'source, B: BoundKind<'tree>> {
    parent: SourceSlice<'tree, 'source>,
    prefix: SourceMember<'tree, 'source>,
    body: FlatBody<'tree, 'source, B>,
    span: Span,
    content: Option<DependentTierContentSpan>,
    displaced: Vec<SourceSlice<'tree, 'source>>,
}

impl<'tree, 'source, B: BoundKind<'tree>> LocatedFlatTier<'tree, 'source, B> {
    pub(in crate::parser) const fn span(&self) -> Span {
        self.span
    }

    pub(in crate::parser) const fn parent(&self) -> SourceSlice<'tree, 'source> {
        self.parent
    }

    pub(in crate::parser) const fn prefix(&self) -> SourceMember<'tree, 'source> {
        self.prefix
    }

    pub(in crate::parser) const fn body(&self) -> FlatBody<'tree, 'source, B> {
        self.body
    }

    pub(in crate::parser) fn unreadable_text(
        &self,
        errors: &impl ErrorSink,
    ) -> Option<DependentTier> {
        unreadable_text(self.parent, self.span, errors)
    }

    pub(in crate::parser) fn report_displaced(&self, kind: &str, errors: &impl ErrorSink) {
        surface_source_displaced(&self.displaced, kind, errors);
    }

    pub(in crate::parser) fn into_entry(self, tier: DependentTier) -> DependentTierEntry {
        DependentTierEntry::from_source(tier, self.content)
    }
}

/// The shape a concrete flat tier supplies from its grammar's placed body.
pub(in crate::parser) trait FlatTierRule<'tree>: BoundKind<'tree> {
    type Body: BoundKind<'tree>;

    fn locate<'source>(
        node: SourceBound<'tree, 'source, Self>,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<LocatedFlatTier<'tree, 'source, Self::Body>, CstFailure>
    where
        Self: Sized;
}

pub(in crate::parser) fn locate_flat_tier<'tree, 'source, T: FlatTierRule<'tree>>(
    node: SourceBound<'tree, 'source, T>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<LocatedFlatTier<'tree, 'source, T::Body>, CstFailure> {
    T::locate(node, cursor)
}

pub(in crate::parser) fn locate_view<'tree, 'source, B, R>(
    walk: &SourceWalk<'tree, 'source, R>,
    rule: &'static str,
    prefix: SourceMember<'tree, 'source>,
    separator: SourceMember<'tree, 'source>,
    body: SourceMember<'tree, 'source>,
    newline: SourceMember<'tree, 'source>,
) -> Result<LocatedFlatTier<'tree, 'source, B>, CstFailure>
where
    B: BoundKind<'tree>,
{
    let parent = walk.source();
    let span = span_of(parent.raw_node());
    let separator = required_view_member::<TierSepNode>(separator, rule, "tier_sep")?;
    let end = match newline {
        SourceMember::Present(child) | SourceMember::Missing(child) => {
            Some(child.raw_node().start_byte())
        }
        SourceMember::Absent => None,
    };
    let content = content_range(span, separator, end)?;
    let mut body = match body {
        SourceMember::Present(child) => FlatBody::Present(
            child
                .typed::<B>()
                .ok_or(CstFailure::DeterministicRuleMismatch { rule })?,
        ),
        SourceMember::Missing(child) => FlatBody::Missing(child),
        SourceMember::Absent => FlatBody::Absent,
    };
    let mut displaced = Vec::new();
    for &(child, placement) in walk.children() {
        match placement {
            Placement::Listed(Recovery::Error)
                if matches!(body, FlatBody::Absent)
                    && child.raw_node().start_byte() >= separator.raw_node().end_byte()
                    && end.is_none_or(|end| child.raw_node().start_byte() < end) =>
            {
                body = FlatBody::Error(child);
            }
            Placement::Listed(_) => displaced.push(child),
            Placement::Extra | Placement::Placed { .. } => {}
        }
    }

    Ok(LocatedFlatTier {
        parent,
        prefix,
        body,
        span,
        content,
        displaced,
    })
}

macro_rules! located_envelope {
    ($node:ident, $rule:ident, $prefix:ident, $body:ident, $project:ident) => {
        impl<'tree> $crate::parser::tier_parsers::located::FlatTierRule<'tree>
            for $crate::generated_views::$node<'tree>
        {
            type Body = $crate::generated_views::$body<'tree>;

            fn locate<'source>(
                node: $crate::generated_views::SourceBound<'tree, 'source, Self>,
                cursor: &mut tree_sitter::TreeCursor<'tree>,
            ) -> Result<
                $crate::parser::tier_parsers::located::LocatedFlatTier<'tree, 'source, Self::Body>,
                $crate::CstFailure,
            > {
                let view = $crate::generated_views::$rule::SourceView::of(node, cursor)?;
                let body = view.body();
                $crate::parser::tier_parsers::located::locate_view(
                    view.walk(),
                    stringify!($rule),
                    body.$prefix(),
                    body.tier_sep(),
                    body.$project(),
                    body.newline(),
                )
            }
        }
    };
}

pub(in crate::parser) use located_envelope;

located_envelope!(
    MorDependentTierNode,
    mor_dependent_tier,
    mor_tier_prefix,
    MorContentsNode,
    mor_contents
);
located_envelope!(
    GraDependentTierNode,
    gra_dependent_tier,
    gra_tier_prefix,
    GraContentsNode,
    gra_contents
);

/// Native healthy admission and the enclosing view establish a complete body.
pub(in crate::parser) struct HealthyTierEnvelope<'tree, 'source, B: BoundKind<'tree>> {
    body: SourceBound<'tree, 'source, B>,
    parent: SourceSlice<'tree, 'source>,
    span: Span,
}

impl<'tree, 'source, B: BoundKind<'tree>> HealthyTierEnvelope<'tree, 'source, B> {
    pub(in crate::parser) fn lower<R>(
        self,
        lower: impl FnOnce(SourceBound<'tree, 'source, B>, SourceSlice<'tree, 'source>, Span) -> R,
    ) -> R {
        lower(self.body, self.parent, self.span)
    }
}

pub(in crate::parser) type HealthyLowering<'tree, 'source, 'sink, B, S, T> =
    fn(
        HealthyTierEnvelope<'tree, 'source, B>,
        &TierFindings<'sink, S>,
        &mut TreeCursor<'tree>,
    ) -> Result<ParseOutcome<T>, CstFailure>;

/// Retain a rejected structured tier's exact line, or refuse it.
///
/// Tree-sitter's recovery can extend a damaged tier over the next line when
/// that line does not begin with a continuation tab. That is the source's
/// fault, not this parser's: the tier is reported as unparsable (E316) and
/// dropped, rather than retained as one line, which the model refuses, or
/// reported as a tool failure. Any other refusal of the line by the model
/// remains this parser's defect, reported by the model as a tool failure.
pub(in crate::parser) fn retain_rejected_tier<L: StructuredTierLabel>(
    span: Span,
    source: &str,
    errors: &(impl ErrorSink + ?Sized),
) -> Result<UnparsedStructuredTier<L>, RecoveryFinding> {
    if let Err(talkbank_model::model::UnparsedTierError::SeveralLines) =
        talkbank_model::model::dependent_tier::ObservedTierLine::new(span, source)
    {
        return Err(RecoveryFinding::report_refusal(
            errors,
            talkbank_model::ParseError::at_span(
                talkbank_model::ErrorCode::UnparsableContent,
                span,
                "this tier runs on to a line that does not begin with a tab; a \
                 continuation line begins with a tab",
            ),
        ));
    }
    UnparsedStructuredTier::retain(span, source, errors)
}

/// Use the same admitted selection for geometry and model lowering. A body
/// rejected by the healthy lowerer and a native recovery both retain the
/// exact original tier. A line the shared model refuses to retain is
/// refused with the finding of the tool failure it reported; a producer
/// fault is the outer error.
pub(in crate::parser) fn lower_structured<'tree, 'source, 'sink, W, T, L, S>(
    node: SourceBound<'tree, 'source, W>,
    parse: HealthyLowering<'tree, 'source, 'sink, W::Body, S, T>,
    parsed: fn(T) -> DependentTier,
    rejected: fn(UnparsedStructuredTier<L>) -> DependentTier,
    errors: &TierFindings<'sink, S>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierLowered, CstFailure>
where
    W: FlatTierRule<'tree> + StandardTierNode,
    L: StructuredTierLabel,
    S: ErrorSink + ?Sized,
{
    let located = locate_flat_tier(node, cursor)?;
    let span = located.span;
    let content = located.content;
    let raw = |source: SourceBound<'tree, 'source, W>| {
        retain_rejected_tier(span, source.text(), errors).map(rejected)
    };

    let tier = match TierAdmission::admit(node) {
        TierAdmission::Recovery(recovery) => raw(recovery.report(errors)),
        TierAdmission::Healthy(healthy) => {
            located.report_displaced(W::KIND.name, errors);
            let body = match located.body {
                FlatBody::Present(body) => body,
                FlatBody::Absent => {
                    return Err(CstFailure::DeterministicRuleMismatch { rule: W::KIND.name });
                }
                FlatBody::Missing(_) | FlatBody::Error(_) => {
                    return Err(CstFailure::RecoveryInsideHealthyTier { rule: W::KIND.name });
                }
            };
            let envelope = HealthyTierEnvelope {
                body,
                parent: located.parent,
                span,
            };
            match parse(envelope, errors, cursor)? {
                ParseOutcome::Parsed(tier) => Ok(parsed(tier)),
                ParseOutcome::Rejected => raw(healthy.node()),
            }
        }
    };
    Ok(tier.map(|tier| DependentTierEntry::from_source(tier, content)))
}
