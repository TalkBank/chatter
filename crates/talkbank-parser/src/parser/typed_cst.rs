//! Admission and internal-failure reporting for source-bound CST views.

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    Bound, ConcreteKind, FromKind, Generated, KindNode, LanguageNode, PlacedWalk, RuleParent,
    SourceBindingError, SourceBound, SourceSelectedMember, SourceSlice,
};
use crate::parser::node_span::span_of;

/// A concrete kind of the CHAT grammar that a source slice can be classified
/// as, keeping its source: the bound generic lowering code names.
///
/// Every generated kind alias (`WordNode<'tree>`, ...) is one. The runtime
/// seals `ConcreteKind`, so nothing else can be; this trait only joins it
/// with the statement that classifying a slice as the kind yields the kind's
/// [`SourceBound`], which the runtime states per kind and generic code needs
/// stated once.
pub trait BoundKind<'tree>: ConcreteKind<'tree, Generated>
    + for<'source> FromKind<'tree, Generated, In<Bound<'source>> = SourceBound<'tree, 'source, Self>>
{
}

impl<'tree, const KIND: usize> BoundKind<'tree> for KindNode<'tree, Generated, KIND> {}

/// A source slice classified as a grammar supertype, kept with the concrete
/// subtype it turned out to be.
///
/// The runtime's supertype enum holds its subtype's wrapper but does not
/// give the slice back without a match on every variant, and a reader that
/// reports against the whole node needs its text. Made only by classifying
/// the slice it keeps, so the pair cannot be of two nodes.
pub(crate) struct Classified<'tree, 'source, K: FromKind<'tree, Generated>> {
    slice: crate::generated_views::SourceSlice<'tree, 'source>,
    kind: K::In<Bound<'source>>,
}

impl<'tree, 'source, K: FromKind<'tree, Generated>> Classified<'tree, 'source, K>
where
    K::In<Bound<'source>>: Copy,
{
    /// Classify `slice` as `K`; `None` when it is not of that kind.
    pub(crate) fn of(slice: crate::generated_views::SourceSlice<'tree, 'source>) -> Option<Self> {
        slice.typed::<K>().map(|kind| Self { slice, kind })
    }

    /// The classified slice.
    pub(crate) const fn slice(&self) -> crate::generated_views::SourceSlice<'tree, 'source> {
        self.slice
    }

    /// The concrete subtype, bound to the same slice.
    pub(crate) const fn kind(&self) -> K::In<Bound<'source>> {
        self.kind
    }
}

/// Admit a node reached from `anchor` by native navigation (a cursor, a
/// parent link) as a node of the same grammar.
///
/// Such a node is of `anchor`'s tree, so the runtime's language check cannot
/// refuse it; the runtime offers no navigation that keeps the admission, so
/// the check is asked again here, in one place, and its refusal is `None`.
pub(in crate::parser) fn same_tree<'tree>(
    anchor: LanguageNode<'tree>,
    node: tree_sitter::Node<'tree>,
) -> Option<LanguageNode<'tree>> {
    anchor.grammar().node(node).ok()
}

/// Project a placed member into its kind wrapper without binding its range
/// again. Only a view's source-carrying member can enter here.
pub(in crate::parser) fn required_view_member<'tree, 'source, T>(
    member: crate::generated_views::SourceMember<'tree, 'source>,
    rule: &'static str,
    position: &'static str,
) -> Result<SourceBound<'tree, 'source, T>, CstFailure>
where
    T: BoundKind<'tree>,
{
    required_view_slice(member, rule, position)?
        .typed::<T>()
        .ok_or(CstFailure::DeterministicRuleMismatch { rule })
}

/// Lower a chosen singleton using its placed child and its original source.
pub(in crate::parser) fn selected_view_member<'tree, 'source, T>(
    member: SourceSelectedMember<'tree, 'source>,
    rule: &'static str,
) -> Result<SourceBound<'tree, 'source, T>, CstFailure>
where
    T: BoundKind<'tree>,
{
    selected_view_slice(member, rule)?
        .typed::<T>()
        .ok_or(CstFailure::DeterministicRuleMismatch { rule })
}

/// A selected singleton always carries the placed child, including a genuine
/// native MISSING node. Absence belongs to the enclosing choice.
pub(in crate::parser) fn selected_view_slice<'tree, 'source>(
    member: SourceSelectedMember<'tree, 'source>,
    rule: &'static str,
) -> Result<SourceSlice<'tree, 'source>, CstFailure> {
    match member {
        SourceSelectedMember::Present(child) => Ok(child),
        SourceSelectedMember::Missing(_) => Err(CstFailure::RecoveryInsideHealthyTier { rule }),
    }
}

/// A member that must be an ordinary child: native recovery at the position,
/// or nothing there, is recovery inside a subtree read as healthy.
pub(in crate::parser) fn required_present_member<'tree, 'source, T>(
    member: crate::generated_views::SourceMember<'tree, 'source>,
    rule: &'static str,
    position: &'static str,
) -> Result<SourceBound<'tree, 'source, T>, CstFailure>
where
    T: BoundKind<'tree>,
{
    use crate::generated_views::SourceMember;
    match member {
        present @ SourceMember::Present(_) => required_view_member(present, rule, position),
        SourceMember::Missing(_) | SourceMember::Absent => {
            Err(CstFailure::RecoveryInsideHealthyTier { rule })
        }
    }
}

/// A placed member whose text is read as it stands: the child present at a
/// required position, with its source. No kind is asked of it, because its
/// reader takes only its text and span.
pub(in crate::parser) fn required_view_slice<'tree, 'source>(
    member: crate::generated_views::SourceMember<'tree, 'source>,
    rule: &'static str,
    position: &'static str,
) -> Result<crate::generated_views::SourceSlice<'tree, 'source>, CstFailure> {
    use crate::generated_views::SourceMember;
    match member {
        SourceMember::Present(child) => Ok(child),
        SourceMember::Missing(_) => Err(CstFailure::RecoveryInsideHealthyTier { rule }),
        SourceMember::Absent => Err(CstFailure::AbsentRequiredPosition {
            rule,
            position: GeneratedPosition::new(position),
        }),
    }
}

/// Optional positions keep absence distinct from native recovery.
pub(in crate::parser) fn optional_view_member<'tree, 'source, T>(
    member: crate::generated_views::SourceMember<'tree, 'source>,
    rule: &'static str,
    position: &'static str,
) -> Result<Option<SourceBound<'tree, 'source, T>>, CstFailure>
where
    T: BoundKind<'tree>,
{
    use crate::generated_views::SourceMember;
    match member {
        SourceMember::Absent => Ok(None),
        selected @ (SourceMember::Present(_) | SourceMember::Missing(_)) => {
            required_view_member(selected, rule, position).map(Some)
        }
    }
}

/// Only walked trees with all required placements and no native errors
/// enter the clean lowering path. A walk over a native ERROR has another
/// origin type and cannot be offered here.
pub(in crate::parser) fn require_clean_view<T: Copy, R>(
    walk: &PlacedWalk<T, RuleParent<R>>,
    rule: &'static str,
) -> Result<(), CstFailure> {
    use crate::generated_views::Verdict;
    match walk.verdict() {
        Verdict::Clean => Ok(()),
        Verdict::Flagged => Err(CstFailure::RecoveryInsideHealthyTier { rule }),
        Verdict::Disagrees => Err(CstFailure::DeterministicRuleMismatch { rule }),
    }
}

/// Native source or deterministic view admission failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CstFailure {
    /// A node could not be associated with its producing source.
    #[error(transparent)]
    Binding(#[from] SourceBindingError),
    /// A generated view does not describe the native node.
    #[error("deterministic view for `{rule}` disagrees with the native tree")]
    DeterministicRuleMismatch {
        /// The generated rule being read.
        rule: &'static str,
    },
    /// The view found recovery inside a subtree admitted as recovery-free.
    #[error("recovery node inside a tier admitted as recovery-free while matching `{rule}`")]
    RecoveryInsideHealthyTier {
        /// The grammar rule whose shape the walk was matching.
        rule: &'static str,
    },
    /// The reconstruction walk left a required position with no child at
    /// all. Only a generated shape that disagrees with the real child list
    /// can produce that (the grammar has no fail-closed partials, and the
    /// slot-state census of 2026-09-09 saw it at no required position), so
    /// it is a generator or grammar fault and never a CHAT invalidity: the
    /// consumer reports it here instead of inventing a CHAT diagnostic for
    /// content that was never read.
    #[error("required position `{position}` of `{rule}` has no child")]
    AbsentRequiredPosition {
        /// The grammar rule whose shape the walk matched.
        rule: &'static str,
        /// The position the walk left empty.
        position: GeneratedPosition,
    },
}

/// A generated carrier and field, spelled as the slot-state census spells
/// them (`ParticipantChildren.code`, `ParticipantsContentsChild1Children.child_2`).
/// A newtype so a fault cannot be built with its rule and position swapped,
/// which two bare `&'static str` fields would let compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeneratedPosition(&'static str);

impl GeneratedPosition {
    /// Name a position; only parser code names them, from the generated
    /// carrier and field it is matching on.
    pub(in crate::parser) const fn new(name: &'static str) -> Self {
        Self(name)
    }
}

impl std::fmt::Display for GeneratedPosition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// Evidence that a producer failure has already been sent to the owning sink.
/// Constructed only after reporting the fault; callers stop lowering instead
/// of inventing replacement fields or emitting a second CHAT diagnostic.
/// It holds the [`talkbank_model::RecoveryFinding`] of that report (a
/// producer fault is an internal error), so a lowering that stops here can
/// drop its line with the record of why.
pub(in crate::parser) struct ReportedCstFailure(talkbank_model::RecoveryFinding);

impl ReportedCstFailure {
    /// Report a producer fault before issuing the evidence that stops lowering.
    pub(in crate::parser) fn report(
        node: tree_sitter::Node<'_>,
        source: &str,
        fault: impl Into<CstFailure>,
        errors: &impl ErrorSink,
    ) -> Self {
        Self(talkbank_model::RecoveryFinding::report_refusal(
            errors,
            cst_failure_diagnostic(node, source, fault),
        ))
    }

    /// The finding of the reported fault.
    pub(in crate::parser) const fn finding(self) -> talkbank_model::RecoveryFinding {
        self.0
    }
}

/// Report failure at the producer boundary before lowering can continue.
pub(in crate::parser) fn report_admission<T>(
    result: Result<T, CstFailure>,
    node: tree_sitter::Node<'_>,
    source: &str,
    errors: &impl ErrorSink,
) -> Result<T, ReportedCstFailure> {
    result.map_err(|fault| ReportedCstFailure::report(node, source, fault, errors))
}

/// Report producer failure at the boundary that still owns the source node.
pub(in crate::parser) fn report_cst_failure(
    node: tree_sitter::Node<'_>,
    source: &str,
    error: impl Into<CstFailure>,
    errors: &impl ErrorSink,
) {
    errors.report(cst_failure_diagnostic(node, source, error));
}

/// Build producer-failure evidence for non-streaming admission boundaries.
pub(in crate::parser) fn cst_failure_diagnostic(
    node: tree_sitter::Node<'_>,
    source: &str,
    error: impl Into<CstFailure>,
) -> ParseError {
    let error = error.into();
    ParseError::new(
        ErrorCode::InternalError,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), node.kind()),
        error.to_string(),
    )
}
