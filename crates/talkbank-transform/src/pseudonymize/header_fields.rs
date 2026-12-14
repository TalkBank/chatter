//! Name decisions over generated, source-bound header fields.

use talkbank_model::Header;
use talkbank_parser::generated_views::{
    AsRawNode, IdHeaderNode, ParticipantsHeaderNode, SourceSlice, Verdict,
};

use super::{FreeTextDecision, PseudonymizationInput};

/// Supported typed name field; speaker codes and roles are not names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderNameField {
    /// Name word from a participant declaration, excluding its code and role.
    Participant,
    /// Corpus-specific free-text extension.
    Custom,
    /// Free-text education description.
    Education,
    /// Participant group label.
    Group,
}

/// Original header and typed metadata field selected by the producer.
/// The index is zero-based in `headers_with_locations`, including structural headers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderFieldLocation {
    header: usize,
    field: HeaderNameField,
}

impl HeaderFieldLocation {
    /// Original header's zero-based document position.
    pub fn header(self) -> usize {
        self.header
    }
    /// Typed metadata field, not a raw pipe index.
    pub fn field(self) -> HeaderNameField {
        self.field
    }
}

/// Source binding failed; no raw-text fallback may authorize a rewrite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderFieldRefusal;

/// Sensitive typed name-field finding tied to its producing CST.
/// No serializer or output-writing authority is provided.
pub struct HeaderFieldReview<'input> {
    location: HeaderFieldLocation,
    matched: super::free_text::TextMatch<'input>,
}

impl HeaderFieldReview<'_> {
    /// Typed field classification, not a guessed pipe position.
    pub fn field(&self) -> HeaderNameField {
        self.location.field()
    }
    /// Producer-assigned header/field context for private receipts.
    pub fn location(&self) -> HeaderFieldLocation {
        self.location
    }
    /// Exact protected matched text within the field.
    pub fn original(&self) -> &str {
        self.matched.original()
    }
    /// Source byte range produced by the generated field traversal.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.matched.range()
    }
    /// Shared Unicode decision for a word within a participant or ID name field.
    pub fn decision(&self) -> &FreeTextDecision<'_> {
        self.matched.decision()
    }
}

pub(super) fn plan<'input>(
    input: &'input PseudonymizationInput<'_, '_>,
) -> Result<Vec<HeaderFieldReview<'input>>, HeaderFieldRefusal> {
    let parsed = input.parsed_source();
    let mut findings = Vec::new();
    for (header_index, (header, span)) in input
        .document()
        .document()
        .headers_with_locations()
        .enumerate()
    {
        if !matches!(header, Header::ID(_) | Header::Participants { .. }) {
            continue;
        }
        // A header that cannot be placed in the source cannot be edited in it.
        let span = span.span().ok_or(HeaderFieldRefusal)?;
        let raw = crate::cst_source::enclosing(parsed, span, |child| {
            (child.typed::<IdHeaderNode>().is_some()
                || child.typed::<ParticipantsHeaderNode>().is_some())
            .then_some(child)
        })
        .map_err(|_| HeaderFieldRefusal)?
        .ok_or(HeaderFieldRefusal)?;
        let mut cursor = raw.raw_node().walk();
        if matches!(header, Header::Participants { .. }) {
            let header = raw
                .typed::<talkbank_parser::generated_views::ParticipantsHeaderNode>()
                .ok_or(HeaderFieldRefusal)
                .and_then(|typed| {
                    talkbank_parser::generated_views::participants_header::SourceView::of(
                        typed,
                        &mut cursor,
                    )
                    .map_err(|_| HeaderFieldRefusal)
                })?;
            if header.walk().verdict() != Verdict::Clean {
                return Err(HeaderFieldRefusal);
            }
            let contents = crate::cst_source::typed::<
                talkbank_parser::generated_views::ParticipantsContentsNode,
            >(header.body().participants_contents())
            .ok_or(HeaderFieldRefusal)?;
            let contents = talkbank_parser::generated_views::participants_contents::SourceView::of(
                contents,
                &mut cursor,
            )
            .map_err(|_| HeaderFieldRefusal)?;
            if contents.walk().verdict() != Verdict::Clean {
                return Err(HeaderFieldRefusal);
            }
            let body = contents.body();
            for member in std::iter::once(body.participant())
                .chain(body.part1().iter().map(|group| group.participant()))
            {
                participant(
                    input,
                    header_index,
                    crate::cst_source::present(member).ok_or(HeaderFieldRefusal)?,
                    &mut findings,
                )?;
            }
            continue;
        }
        let header = raw
            .typed::<talkbank_parser::generated_views::IdHeaderNode>()
            .ok_or(HeaderFieldRefusal)
            .and_then(|typed| {
                talkbank_parser::generated_views::id_header::SourceView::of(typed, &mut cursor)
                    .map_err(|_| HeaderFieldRefusal)
            })?;
        if header.walk().verdict() != Verdict::Clean {
            return Err(HeaderFieldRefusal);
        }
        let contents =
            crate::cst_source::typed::<talkbank_parser::generated_views::IdContentsNode>(
                header.body().id_contents(),
            )
            .ok_or(HeaderFieldRefusal)?;
        let fields =
            talkbank_parser::generated_views::id_contents::SourceView::of(contents, &mut cursor)
                .map_err(|_| HeaderFieldRefusal)?;
        if fields.walk().verdict() != Verdict::Clean {
            return Err(HeaderFieldRefusal);
        }
        let body = fields.body();
        for (field, member) in [
            (
                HeaderNameField::Group,
                body.part16().map(|group| group.id_group()),
            ),
            (
                HeaderNameField::Education,
                body.part26().map(|group| group.id_education()),
            ),
            (
                HeaderNameField::Custom,
                body.part29().map(|group| group.id_custom_field()),
            ),
        ] {
            let Some(member) = member else { continue };
            let source = crate::cst_source::present(member).ok_or(HeaderFieldRefusal)?;
            for matched in
                super::free_text::matches(source, input.names()).map_err(|_| HeaderFieldRefusal)?
            {
                findings.push(HeaderFieldReview {
                    location: HeaderFieldLocation {
                        header: header_index,
                        field,
                    },
                    matched,
                });
            }
        }
    }
    Ok(findings)
}

fn participant<'input>(
    input: &'input PseudonymizationInput<'_, '_>,
    header_index: usize,
    node: SourceSlice<'input, 'input>,
    findings: &mut Vec<HeaderFieldReview<'input>>,
) -> Result<(), HeaderFieldRefusal> {
    let mut cursor = node.raw_node().walk();
    let fields = node
        .typed::<talkbank_parser::generated_views::ParticipantNode>()
        .ok_or(HeaderFieldRefusal)
        .and_then(|typed| {
            talkbank_parser::generated_views::participant::SourceView::of(typed, &mut cursor)
                .map_err(|_| HeaderFieldRefusal)
        })?;
    if fields.walk().verdict() != Verdict::Clean {
        return Err(HeaderFieldRefusal);
    }
    let words = fields
        .body()
        .part1()
        .iter()
        .map(|group| crate::cst_source::present(group.participant_word()).ok_or(HeaderFieldRefusal))
        .collect::<Result<Vec<_>, _>>()?;
    // Only a positionally readable entry has a name word to review; an
    // entry with no role or with extra words (E554) is refused.
    use talkbank_model::model::ParticipantWords;
    let name = match ParticipantWords::assign(words) {
        ParticipantWords::Complete { name, .. } => name,
        ParticipantWords::MissingRole | ParticipantWords::ExtraWords(_) => {
            return Err(HeaderFieldRefusal);
        }
    };
    if let Some(source) = name {
        for matched in
            super::free_text::matches(source, input.names()).map_err(|_| HeaderFieldRefusal)?
        {
            findings.push(HeaderFieldReview {
                location: HeaderFieldLocation {
                    header: header_index,
                    field: HeaderNameField::Participant,
                },
                matched,
            });
        }
    }
    Ok(())
}
