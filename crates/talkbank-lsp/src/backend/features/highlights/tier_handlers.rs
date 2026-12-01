//! Highlight presentation consumes actual selected or located relationships.

use crate::alignment::view::{
    GraView, MainPosition, ModelPhonology, Morphology, NativeUtteranceView, Phonology, Sign,
    TierDomain, TierView,
};
use crate::backend::utils::LineIndex;
use crate::editor_target::find_content_at_offset;
use talkbank_model::Span;
use tower_lsp::lsp_types::{DocumentHighlight, DocumentHighlightKind, Range};

fn highlight(lines: &LineIndex<'_>, span: Span, kind: DocumentHighlightKind) -> DocumentHighlight {
    DocumentHighlight {
        range: Range {
            start: lines.offset_to_position(span.start()),
            end: lines.offset_to_position(span.end()),
        },
        kind: Some(kind),
    }
}

fn append_aligned<D: TierDomain>(
    source_view: &NativeUtteranceView<'_>,
    lines: &LineIndex<'_>,
    highlights: &mut Vec<DocumentHighlight>,
) {
    if let Some(view) = TierView::<D, _>::new(source_view)
        && let Some(link) = view.at_main()
        && let Some(located) = link.locate()
    {
        highlights.push(highlight(
            lines,
            located.span(),
            DocumentHighlightKind::READ,
        ));
    }
}

pub(super) fn highlights_from_main_tier(
    source_view: &NativeUtteranceView<'_>,
) -> Option<Vec<DocumentHighlight>> {
    let utterance = source_view.utterance();
    let offset = source_view.cursor().offset();
    let target = find_content_at_offset(&utterance.main.content.content, offset)?;
    let lines = source_view.cursor().line_index();
    let mut highlights = vec![highlight(
        &lines,
        target.span(),
        DocumentHighlightKind::TEXT,
    )];
    append_aligned::<Morphology>(source_view, &lines, &mut highlights);
    append_aligned::<Phonology>(source_view, &lines, &mut highlights);
    append_aligned::<ModelPhonology>(source_view, &lines, &mut highlights);
    append_aligned::<Sign>(source_view, &lines, &mut highlights);
    Some(highlights)
}

pub(super) fn from_dependent<D: TierDomain>(
    source_view: &NativeUtteranceView<'_>,
) -> Option<Vec<DocumentHighlight>> {
    let view = TierView::<D, _>::new(source_view)?;
    let link = view.at_target()?.into_link()?;
    let lines = source_view.cursor().line_index();
    let mut highlights = Vec::with_capacity(2);
    if let Some(span) = link.source().location().span() {
        highlights.push(highlight(&lines, span, DocumentHighlightKind::TEXT));
    }
    highlights.push(highlight(&lines, link.span(), DocumentHighlightKind::READ));
    Some(highlights)
}

pub(super) use from_dependent as highlights_from_dependent;

pub(super) fn highlights_from_gra_tier(
    source_view: &NativeUtteranceView<'_>,
) -> Option<Vec<DocumentHighlight>> {
    let view = GraView::new(source_view)?;
    let link = view.at_target()?.into_link()?;
    let lines = source_view.cursor().line_index();
    let mut highlights = Vec::with_capacity(3);
    if let Some(span) = link.host().source().location().span() {
        highlights.push(highlight(&lines, span, DocumentHighlightKind::TEXT));
    }
    highlights.push(highlight(&lines, link.span(), DocumentHighlightKind::WRITE));
    if let Some(host) = link.into_host().locate() {
        highlights.push(highlight(&lines, host.span(), DocumentHighlightKind::READ));
    }
    Some(highlights)
}
