//! One early-exit CST cursor walk admits item membership and geometry.

use talkbank_model::Span;
use tree_sitter::Node;

/// A matching outer item consumes its subtree. Nested phone/sign groups are
/// contents of that item and cannot acquire sibling item ordinals.
fn find_item<T>(
    root: Node<'_>,
    tier: Span,
    kind: &str,
    mut select: impl FnMut(usize, Span) -> Option<T>,
) -> Option<T> {
    let mut cursor = root.walk();
    let mut index = 0;
    loop {
        let node = cursor.node();
        let overlaps = node.end_byte() >= tier.start() && node.start_byte() <= tier.end();
        let selected = !node.is_missing()
            && node.kind() == kind
            && node.start_byte() >= tier.start()
            && node.end_byte() <= tier.end();
        if selected {
            if let Some(result) = select(index, Span::new(node.start_byte(), node.end_byte())) {
                return Some(result);
            }
            index += 1;
        }
        if overlaps && !selected && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return None;
            }
        }
    }
}

pub(super) fn selected_item(
    root: Node<'_>,
    tier: Span,
    kind: &str,
    offset: usize,
) -> Option<(usize, Span)> {
    find_item(root, tier, kind, |index, span| {
        crate::editor_target::span_contains(span, offset).then_some((index, span))
    })
}

pub(super) fn item_span(root: Node<'_>, tier: Span, kind: &str, index: usize) -> Option<Span> {
    find_item(root, tier, kind, |current, span| {
        (current == index).then_some(span)
    })
}
