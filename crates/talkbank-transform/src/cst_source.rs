//! Source-owned coordinate lookup for repairs and review.

use talkbank_model::Span;
use talkbank_parser::BoundKind;
use talkbank_parser::generated_views::{
    AsRawNode, ParsedSource, SourceBindingError, SourceBound, SourceMember, SourceSlice,
};

/// Narrow via the containing child at each depth, retaining the deepest matching carrier.
/// No independent native node participates in source admission.
pub(crate) fn enclosing<'tree, 'source, T>(
    parsed: &'tree ParsedSource<'source>,
    span: Span,
    mut select: impl FnMut(SourceSlice<'tree, 'source>) -> Option<T>,
) -> Result<Option<T>, SourceBindingError> {
    let mut node = parsed.root()?;
    let contains = |child: SourceSlice<'_, '_>| {
        let range = child.raw_node().byte_range();
        range.start <= span.start() && span.end() <= range.end
    };
    let mut selected = None;
    while contains(node) {
        if let Some(found) = select(node) {
            selected = Some(found);
        }
        let mut cursor = node.raw_node().walk();
        let mut enclosing_child = None;
        for child in node.children(&mut cursor) {
            let child = child?;
            if child.raw_node().start_byte() > span.start() {
                break;
            }
            if contains(child) {
                enclosing_child = Some(child);
                break;
            }
        }
        let Some(child) = enclosing_child else {
            break;
        };
        node = child;
    }
    Ok(selected)
}

/// Select a complete non-recovery member with its checked source.
pub(crate) fn present<'tree, 'source>(
    member: SourceMember<'tree, 'source>,
) -> Option<SourceSlice<'tree, 'source>> {
    match member {
        SourceMember::Present(child) => Some(child),
        SourceMember::Missing(_) | SourceMember::Absent => None,
    }
}

/// Select a complete member and retain its concrete kind.
pub(crate) fn typed<'tree, 'source, T>(
    member: SourceMember<'tree, 'source>,
) -> Option<SourceBound<'tree, 'source, T>>
where
    T: BoundKind<'tree>,
{
    present(member)?.typed::<T>()
}
