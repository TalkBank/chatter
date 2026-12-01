//! Shared dependent-tier naming warnings (W111) and empty-content checks (E756).
//!
//! An absent or whitespace-only payload declares no annotation. A custom label
//! that shadows a standard tier is diagnosed without interpreting its payload.
//!
//! History: born as W601 firing at Error severity (the warning-prefixed code
//! was the bug; renumbered 2026-07-16, rejection unchanged), and wired ONLY to
//! user-defined `%x*` tiers because `TextTier::content` could not represent an
//! empty standard tier. When it could (2026-08-15), an empty `%eng:` became
//! representable and unjudged: re2c reported such a file VALID where
//! tree-sitter rejected it through E330, an `_auto` stub with no description.
//! The maintainer ruling widened E756 rather than write E330's spec or add a
//! third code, on the grounds that E756's rule ("a tier whose content is empty
//! declares nothing") was never `%x`-specific and only its NAME was.
//!
//! W111 separately warns when a custom label shadows a supported standard tier.
//! Payloads remain uninterpreted. The retired W602 number is never reused.
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};

/// Report a dependent tier that declares no content.
///
/// `label` is the tier label as parsed, without `%` or colon: a `%xtst:` tier
/// arrives as `xtst` and a `%eng:` tier as `eng`. Callers get it from
/// [`crate::model::DependentTier::kind`], and decide WHETHER to call by asking
/// [`crate::model::DependentTier::empty_content_location`], which owns the question
/// of whether a given tier kind can even be empty.
///
/// `pub(crate)` since 2026-08-16, and that is the point rather than tidiness.
/// It was public because the tree-sitter `%x` lowering called it from the
/// PARSE path, which is how an empty `%xtst:` came to be reported without ever
/// being added to the model: the parser both judged the tier and dropped it.
/// With the decision back where it belongs (the validator asks
/// `empty_content_location`), no caller outside this crate remains, and closing the
/// door is what stops the next one reopening it. Leaving a better primitive
/// public only moves the duplication to the next caller.
pub(crate) fn check_dependent_tier_content(
    label: &str,
    location: crate::Location,
    errors: &impl ErrorSink,
) {
    let err = ParseError::new(
        ErrorCode::EmptyDependentTier,
        DiagnosticLocation::from(location),
        ErrorContext::new("", crate::Span::new(0, 0), ""),
        format!("Dependent tier %{label} has no content"),
    )
    .with_suggestion(
        "A dependent tier must carry the annotation it declares; remove the empty tier line otherwise",
    );
    errors.report(err);
}

/// Warn from the admitted label classification, without inspecting its payload.
///
/// W111 examines the label only, so it is asked of every tier that carries
/// a user-defined label: a `UserDefined` tier, and a user-defined line kept
/// as unparsed text because its body could not be read. Whether the body is
/// readable does not change what the label looks like.
pub(crate) fn check_commented_standard_tier(
    label: &crate::model::UserDefinedDependentTierLabel,
    location: crate::Location,
    errors: &impl ErrorSink,
) {
    if let Some(standard) = label.shadowed_standard_tier() {
        errors.report(ParseError::at_location(
            ErrorCode::CommentedStandardTier,
            location,
            format!("User-defined tier %{} looks like %{} commented out with x", label, standard.key()),
        ).with_suggestion(format!(
            "Restore %{} if this is standard annotation and validate its contents; choose a distinct custom name for a genuinely custom tier",
            standard.key(),
        )));
    }
}
