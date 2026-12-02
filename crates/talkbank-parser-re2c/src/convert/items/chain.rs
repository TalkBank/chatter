//! Shared lowering for the content admitted to a marker chain.

use super::*;

pub(super) fn content_ref_to_bracketed(
    item: ast::ContentRef<'_, '_>,
    source: SourceText<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> BracketedItem {
    match item {
        ast::ContentRef::Item(item) => content_item_to_bracketed(item, source, errors),
        ast::ContentRef::Chain(item) => match item {
            ast::Chain::Word(w) => word(w, errors),
            ast::Chain::Event(e, annotations) => event(e, annotations),
            ast::Chain::Action(zero, annotations) => action(*zero, annotations),
            ast::Chain::Group(enclosure, contents, annotations) => {
                group(*enclosure, contents, annotations, source, errors)
            }
            ast::Chain::Quotation(q) => match ModelQuotation::from_parsed(q, source, errors) {
                ModelQuotation::Bare(q) => BracketedItem::Quotation(q),
                ModelQuotation::Annotated(q) => BracketedItem::AnnotatedQuotation(q),
            },
            ast::Chain::Wrapped(r) => retrace(r, source, errors),
        },
    }
}

pub(super) fn word(
    w: &ast::WordWithAnnotations<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> BracketedItem {
    let word = word_from_parsed(w, errors);
    let parsed_replacement = w.replacement();

    if let Some(parsed_replacement) = parsed_replacement {
        let replacement = replacement_to_model(parsed_replacement, errors);
        let scoped = annotations_to_scoped(&w.annotations);
        let replaced = ReplacedWord::new(
            replaced_word_location(w.source(), parsed_replacement, &w.annotations),
            word,
            replacement,
        )
        .with_scoped_annotations(scoped);
        BracketedItem::ReplacedWord(Box::new(replaced))
    } else {
        let scoped = annotations_to_scoped(&w.annotations);
        match AnnotatedContentAnnotations::new(scoped) {
            None => BracketedItem::Word(Box::new(word)),
            Some(scoped) => {
                // Read the span BEFORE the word moves into the wrapper.
                let placed = annotated_location(word.location, &w.annotations);
                BracketedItem::AnnotatedWord(Box::new(Annotated::new(placed, word, scoped)))
            }
        }
    }
}

pub(super) fn event(
    event: &ast::ParsedEvent<'_>,
    annotations: &[ast::ScopedAnnotationParsed<'_>],
) -> BracketedItem {
    let event_location = talkbank_model::Location::Located(event.span());
    let event_model = event.to_model();
    let scoped = annotations_to_scoped(annotations);
    match AnnotatedContentAnnotations::new(scoped) {
        None => BracketedItem::Event(event_model),
        Some(scoped) => BracketedItem::AnnotatedEvent(Annotated::new(
            annotated_location(event_location, annotations),
            event_model,
            scoped,
        )),
    }
}

pub(super) fn action(
    zero: ast::ZeroAction<'_>,
    annotations: &[ast::ScopedAnnotationParsed<'_>],
) -> BracketedItem {
    let scoped = annotations_to_scoped(annotations);
    let location = talkbank_model::Location::Located(zero.span());
    match AnnotatedContentAnnotations::new(scoped) {
        None => BracketedItem::Action(Action::new(location)),
        Some(scoped) => BracketedItem::AnnotatedAction(Annotated::new(
            annotated_location(location, annotations),
            Action::new(location),
            scoped,
        )),
    }
}

pub(super) fn group(
    enclosure: ast::Enclosure<'_>,
    contents: &NonEmptyVec<ast::ContentItem<'_>>,
    annotations: &[ast::ScopedAnnotationParsed<'_>],
    source: SourceText<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> BracketedItem {
    let inner = contents.map_ref(|i| content_item_to_bracketed(i, source, errors));
    let group_location = talkbank_model::Location::Located(enclosure.span());
    let group = Group::new(group_location, BracketedContent::new(inner));
    // `BracketedItem` HAS a bare `Group` now. It did not until
    // 2026-08-26, which is why this used to hand an empty annotation
    // list to `AnnotatedGroup` and explain itself in a comment.
    let scoped = annotations_to_scoped(annotations);
    match AnnotatedContentAnnotations::new(scoped) {
        None => BracketedItem::Group(group),
        Some(scoped) => BracketedItem::AnnotatedGroup(Annotated::new(
            annotated_location(group_location, annotations),
            group,
            scoped,
        )),
    }
}

pub(super) fn retrace(
    r: &ast::Retrace<'_>,
    source: SourceText<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> BracketedItem {
    let kind = r.kind;
    let inner = retraced_content(&r.body, source, errors);
    let retrace_location = talkbank_model::Location::Located(retrace_span(r));
    let retrace = talkbank_model::model::Retrace::new(
        retrace_location,
        talkbank_model::Location::Located(r.marker.span()),
        inner,
        kind,
    );
    // As at the tier-level site above: only the after-the-marker
    // annotations reach here.
    let scoped = annotations_to_scoped(&r.annotations);
    match AnnotatedContentAnnotations::new(scoped) {
        None => BracketedItem::Retrace(Box::new(retrace)),
        Some(scoped) => {
            BracketedItem::AnnotatedRetrace(Box::new(talkbank_model::model::Annotated::new(
                annotated_location(retrace_location, &r.annotations),
                retrace,
                scoped,
            )))
        }
    }
}

/// What a retrace marker scopes over, as the model's closed content: the
/// AST's two body shapes map one to one.
pub(super) fn retraced_content(
    body: &ast::RetraceBody<'_>,
    source: SourceText<'_>,
    errors: &(impl ErrorSink + ?Sized),
) -> RetraceContent {
    match body {
        ast::RetraceBody::Enclosed(_, items) => {
            RetraceContent::Group(BracketedContent::new(items.map_ref(|item| {
                content_ref_to_bracketed(ast::ContentRef::Item(item), source, errors)
            })))
        }
        ast::RetraceBody::Single(item) => RetraceContent::Single(content_ref_to_bracketed(
            ast::ContentRef::Chain(item),
            source,
            errors,
        )),
    }
}
