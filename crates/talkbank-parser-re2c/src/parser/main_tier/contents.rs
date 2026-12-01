//! The recursive contents parser: a sequence of items, groups and
//! quotations, each content item recovered as an unreadable stretch when no
//! production reads it.

use super::*;

/// Parser-local admission for a container's required material.
///
/// A tier body may be empty, but completing an enclosed construct may not use
/// that empty success. Only this checked constructor issues the value consumed
/// by the group/quotation builders; the native AST representation is unchanged.
struct EnclosedContents<'a>(Vec<ContentItem<'a>>);

impl<'a> EnclosedContents<'a> {
    fn new(items: Vec<ContentItem<'a>>) -> Option<Self> {
        (!items.is_empty()).then_some(Self(items))
    }

    fn into_items(self) -> Vec<ContentItem<'a>> {
        self.0
    }
}

/// Build the recursive contents parser.
///
/// Returns a parser that produces `Vec<ContentItem>`, the content items
/// of a tier body (main tier or inside groups/quotations).
pub fn contents_parser<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, Vec<ContentItem<'a>>, Faulted> + Clone {
    recursive(|contents| {
        let enclosed = contents
            .clone()
            .try_map(|items, span| EnclosedContents::new(items).ok_or(TokenFault::at(span)));
        // Admit each delimiter pair once, before folding any annotations.
        let group = select! { Token::LessThan(open) => open }
            .then(enclosed.clone())
            .then(select! { Token::GreaterThan(close) => close })
            .then(trailing_base_annotations(source))
            .try_map(move |(((open, contents), close), annotations), span| {
                let enclosure =
                    Enclosure::new(source, open, close).map_err(|_| TokenFault::at(span))?;
                // A bare group remains bare; the sink-bearing dispatcher reports
                // its missing annotation before lowering.
                Ok(Chain::Group(enclosure, contents.into_items(), Vec::new())
                    .fold(annotations)
                    .into_content_item())
            });

        // The same ordered chain owns quotation annotations and retraces.
        let quotation = select! { Token::LeftDoubleQuote(open) => open }
            .then(enclosed.clone())
            .then(select! { Token::RightDoubleQuote(close) => close })
            .then(trailing_base_annotations(source))
            .try_map(move |(((open, contents), close), annotations), span| {
                let enclosure =
                    Enclosure::new(source, open, close).map_err(|_| TokenFault::at(span))?;
                Ok(Chain::Quotation(Quotation {
                    enclosure,
                    contents: contents.into_items(),
                    annotations: Vec::new(),
                })
                .fold(annotations)
                .into_content_item())
            });

        let pho_group = select! { Token::PhoGroupBegin(open) => open }
            .then(enclosed.clone())
            .then(select! { Token::PhoGroupEnd(close) => close })
            .try_map(move |((open, contents), close), span| {
                let enclosure =
                    Enclosure::new(source, open, close).map_err(|_| TokenFault::at(span))?;
                Ok(ContentItem::PhoGroup(EnclosedGroup {
                    enclosure,
                    contents: contents.into_items(),
                }))
            });

        let sin_group = select! { Token::SinGroupBegin(open) => open }
            .then(enclosed)
            .then(select! { Token::SinGroupEnd(close) => close })
            .try_map(move |((open, contents), close), span| {
                let enclosure =
                    Enclosure::new(source, open, close).map_err(|_| TokenFault::at(span))?;
                Ok(ContentItem::SinGroup(EnclosedGroup {
                    enclosure,
                    contents: contents.into_items(),
                }))
            });

        // A single content item: one of many alternatives.
        // Order matters for chumsky's `choice`, more specific alternatives first.
        let content_item = choice((
            group,
            quotation,
            pho_group,
            sin_group,
            event(source),
            other_spoken_event(source),
            rich_word(source),
            overlap_point(),
            pause(),
            separator(source).map(ContentItem::Separator),
            zero_action(source),
            freecode(),
            structural_markers(source),
            inline_media_bullet(),
            bare_annotation(source),
        ))
        // A position no production reads is an unreadable stretch, kept as
        // written; reading goes on after it (see `unreadable`).
        .recover_with(via_parser(unreadable::unreadable_stretch(source)));

        // Contents: one or more content items separated by whitespace
        content_item.padded_by(ws()).repeated().collect::<Vec<_>>()
    })
}
