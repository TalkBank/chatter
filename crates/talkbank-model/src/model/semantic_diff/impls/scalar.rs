//! `SemanticDiff` implementations for scalar and string-like types.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//!
//! These impls provide leaf-level comparisons used by all higher-level model
//! diffs. They intentionally report `ValueMismatch` only, leaving structural
//! path context to container/object walkers.

use std::borrow::Cow;

use crate::Span;
use crate::model::semantic_diff::{
    SemanticDiff, SemanticDiffContext, SemanticDiffKind, SemanticDiffReport, SemanticPath,
};

// =============================================================================
// Critical Implementation: Span is always Semantically Equal
// =============================================================================

impl SemanticDiff for Span {
    /// Treats source spans as semantically equal.
    ///
    /// `Span` carries positional metadata, not linguistic content, so span-only
    /// differences should not fail semantic-equivalence checks.
    fn semantic_diff_into(
        &self,
        _other: &Self,
        _path: &mut SemanticPath,
        _report: &mut SemanticDiffReport,
        _ctx: &mut SemanticDiffContext,
    ) {
        // Spans are always semantically equal - they're metadata, not content
    }
}

impl SemanticDiff for crate::Location {
    /// Treats source locations as semantically equal.
    ///
    /// `Location` carries positional metadata, not linguistic content, so location-only
    /// differences should not fail semantic-equivalence checks.
    fn semantic_diff_into(
        &self,
        _other: &Self,
        _path: &mut SemanticPath,
        _report: &mut SemanticDiffReport,
        _ctx: &mut SemanticDiffContext,
    ) {
        // Spans are always semantically equal - they're metadata, not content
    }
}

// =============================================================================
// String implementations
// =============================================================================

impl SemanticDiff for String {
    /// Compares owned strings by exact byte content.
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut SemanticPath,
        report: &mut SemanticDiffReport,
        ctx: &mut SemanticDiffContext,
    ) {
        if self != other {
            report.push_with_context(
                path,
                SemanticDiffKind::ValueMismatch,
                format!("{self:?}"),
                format!("{other:?}"),
                ctx,
            );
        }
    }
}

impl SemanticDiff for smol_str::SmolStr {
    /// Compares interned/small strings by exact byte content.
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut SemanticPath,
        report: &mut SemanticDiffReport,
        ctx: &mut SemanticDiffContext,
    ) {
        if self != other {
            report.push_with_context(
                path,
                SemanticDiffKind::ValueMismatch,
                format!("{self:?}"),
                format!("{other:?}"),
                ctx,
            );
        }
    }
}

impl SemanticDiff for str {
    /// Compares borrowed string slices by exact byte content.
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut SemanticPath,
        report: &mut SemanticDiffReport,
        ctx: &mut SemanticDiffContext,
    ) {
        if self != other {
            report.push_with_context(
                path,
                SemanticDiffKind::ValueMismatch,
                format!("{self:?}"),
                format!("{other:?}"),
                ctx,
            );
        }
    }
}

impl SemanticDiff for &str {
    /// Compares borrowed `&str` references by pointed-to content.
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut SemanticPath,
        report: &mut SemanticDiffReport,
        ctx: &mut SemanticDiffContext,
    ) {
        if *self != *other {
            report.push_with_context(
                path,
                SemanticDiffKind::ValueMismatch,
                format!("{self:?}"),
                format!("{other:?}"),
                ctx,
            );
        }
    }
}

impl SemanticDiff for Cow<'_, str> {
    /// Compares `Cow<str>` values by normalized borrowed view.
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut SemanticPath,
        report: &mut SemanticDiffReport,
        ctx: &mut SemanticDiffContext,
    ) {
        if self.as_ref() != other.as_ref() {
            report.push_with_context(
                path,
                SemanticDiffKind::ValueMismatch,
                format!("{:?}", self.as_ref()),
                format!("{:?}", other.as_ref()),
                ctx,
            );
        }
    }
}

// =============================================================================
// Numeric and primitive implementations via macro
// =============================================================================

macro_rules! impl_semantic_diff_scalar {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl SemanticDiff for $ty {
                fn semantic_diff_into(
                    &self,
                    other: &Self,
                    path: &mut SemanticPath,
                    report: &mut SemanticDiffReport,
                    ctx: &mut SemanticDiffContext,
                ) {
                    if self != other {
                        report.push_with_context(
                            path,
                            SemanticDiffKind::ValueMismatch,
                            self.to_string(),
                            other.to_string(),
                            ctx,
                        );
                    }
                }
            }
        )+
    };
}

impl_semantic_diff_scalar!(
    bool,
    char,
    u8,
    u16,
    u32,
    u64,
    usize,
    std::num::NonZeroUsize,
    crate::alignment::indices::SemanticWordIndex1,
    crate::alignment::indices::GraHeadRef,
    i8,
    i16,
    i32,
    i64
);

/// A ranged integer differs exactly when its value does, like the scalar it
/// wraps; the range is part of the type, never of the comparison.
macro_rules! impl_semantic_diff_ranged {
    ($($ranged:ident<$internal:ty>),+ $(,)?) => {
        $(
            impl<const MIN: $internal, const MAX: $internal> SemanticDiff
                for deranged::$ranged<MIN, MAX>
            {
                fn semantic_diff_into(
                    &self,
                    other: &Self,
                    path: &mut SemanticPath,
                    report: &mut SemanticDiffReport,
                    ctx: &mut SemanticDiffContext,
                ) {
                    self.get().semantic_diff_into(&other.get(), path, report, ctx);
                }
            }
        )+
    };
}

impl_semantic_diff_ranged!(RangedU8<u8>, RangedU16<u16>);
