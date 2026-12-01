//! Observe the retained recovery conditions in one walk of the parsed body:
//! each unreadable stretch (reported as it is met), unattached annotations
//! and bare angle groups (each reported once).

use crate::ast::{Chain, ContentItem, ContentRef};
use crate::parser::located::NonEmptyRegion;
use talkbank_model::{ErrorCode, ErrorSink};

#[derive(Clone, Copy, PartialEq)]
enum BodyRecovery {
    Clean,
    OrphanAnnotation,
    BareGroup,
    Both,
}

impl BodyRecovery {
    const fn at(item: &ContentRef<'_, '_>) -> Self {
        match item {
            ContentRef::Item(ContentItem::OrphanAnnotation(_)) => Self::OrphanAnnotation,
            ContentRef::Item(ContentItem::Group(group)) if group.annotations.is_empty() => {
                Self::BareGroup
            }
            ContentRef::Chain(Chain::Group(_, _, annotations)) if annotations.is_empty() => {
                Self::BareGroup
            }
            ContentRef::Item(_) | ContentRef::Chain(_) => Self::Clean,
        }
    }

    const fn join(self, observed: Self) -> Self {
        match (self, observed) {
            (Self::Clean, observed) => observed,
            (already, Self::Clean) => already,
            (Self::OrphanAnnotation, Self::OrphanAnnotation) => Self::OrphanAnnotation,
            (Self::BareGroup, Self::BareGroup) => Self::BareGroup,
            (
                Self::OrphanAnnotation | Self::BareGroup,
                Self::OrphanAnnotation | Self::BareGroup,
            )
            | (Self::Both, _)
            | (_, Self::Both) => Self::Both,
        }
    }

    /// Join `item` and its children, reporting each unreadable stretch met.
    /// The walk visits every item, since every stretch is reported.
    fn inspect(self, item: ContentRef<'_, '_>, errors: &impl ErrorSink) -> Self {
        if let ContentRef::Item(ContentItem::Unreadable(stretch)) = &item {
            errors.report(stretch.diagnostic());
        }
        let mut state = self.join(Self::at(&item));
        for child in item.children() {
            state = state.inspect(child, errors);
        }
        state
    }
}

pub(super) fn report_body_recovery(
    items: &[ContentItem<'_>],
    region: &NonEmptyRegion<'_, '_>,
    errors: &impl ErrorSink,
) {
    let mut recovery = BodyRecovery::Clean;
    for item in items {
        recovery = recovery.inspect(ContentRef::Item(item), errors);
    }
    if matches!(
        recovery,
        BodyRecovery::OrphanAnnotation | BodyRecovery::Both
    ) {
        region.report_error(
            ErrorCode::AnnotationAtUtteranceStart,
            "Scoped annotation has no preceding host",
            errors,
        );
    }
    if matches!(recovery, BodyRecovery::BareGroup | BodyRecovery::Both) {
        region.report_error(
            ErrorCode::MissingRequiredElement,
            "angle-bracket group must be followed by an annotation ([ ])",
            errors,
        );
    }
}
