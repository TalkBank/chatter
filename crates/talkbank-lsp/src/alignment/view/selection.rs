//! A canonical sink retains one exact selection or its authored replacement fallback.

use std::ops::ControlFlow;

use super::{MainPosition, TierDomain};
use talkbank_model::alignment::MainWordIndex;
use talkbank_model::model::UtteranceContent;

pub(super) enum PositionQuery {
    Index(MainWordIndex),
    Offset(usize),
}

pub(super) fn select<'main, D: TierDomain>(
    content: &'main [UtteranceContent],
    query: PositionQuery,
) -> Option<D::Position<'main>> {
    let mut replacement = None;
    let completed = D::try_visit(content, &mut |position| {
        let contains = |location: talkbank_model::Location, offset| {
            location
                .span()
                .is_some_and(|span| crate::editor_target::span_contains(span, offset))
        };
        match query {
            PositionQuery::Index(index) => {
                if position.index() == index {
                    return ControlFlow::Break(position);
                }
            }
            PositionQuery::Offset(offset) => {
                if contains(position.location(), offset) {
                    return ControlFlow::Break(position);
                } else if replacement.is_none()
                    && position
                        .anchor_location()
                        .is_some_and(|location| contains(location, offset))
                {
                    replacement = Some(position);
                }
            }
        }
        ControlFlow::Continue(())
    });
    match completed {
        ControlFlow::Break(position) => Some(position),
        ControlFlow::Continue(()) => replacement,
    }
}
