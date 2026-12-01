//! Related locations retain one observation of the actual model's first headers.

use super::DiagnosticProjection;
use std::cell::OnceCell;
use talkbank_model::model::{Header, Line, ReadChatFile};
use talkbank_model::{ErrorCode, Location as SourceLocation, ParseError};
use tower_lsp::lsp_types::{DiagnosticRelatedInformation, Location, Position, Range};

/// Each requested kind records absence or its first location exactly once.
/// Some(Unlocated) remains an observed first header and blocks later replacement.
#[derive(Default)]
pub(super) struct HeaderLocations {
    participants: OnceCell<Option<SourceLocation>>,
    media: OnceCell<Option<SourceLocation>>,
    languages: OnceCell<Option<SourceLocation>>,
}

impl HeaderLocations {
    const fn slot(&self, kind: HeaderKind) -> &OnceCell<Option<SourceLocation>> {
        match kind {
            HeaderKind::Participants => &self.participants,
            HeaderKind::Media => &self.media,
            HeaderKind::Languages => &self.languages,
        }
    }
}

/// Observe only the requested actual header kind, retaining the first location.
fn first_header(file: &(impl ReadChatFile + ?Sized), kind: HeaderKind) -> Option<SourceLocation> {
    file.lines().iter().find_map(|line| match line {
        Line::Header(header) if kind.matches(header.header()) => Some(header.location()),
        Line::Header(_) | Line::Utterance(_) | Line::Unreadable(_) | Line::Record(_) => None,
    })
}

impl DiagnosticProjection<'_, '_> {
    pub(super) fn related_information(
        &self,
        error: &ParseError,
    ) -> Option<Vec<DiagnosticRelatedInformation>> {
        let request = if error.code == ErrorCode::SpeakerNotDefined {
            Some((
                HeaderKind::Participants,
                "Speakers must be declared in @Participants header",
            ))
        } else if matches!(
            error.code,
            ErrorCode::MediaFilenameMismatch
                | ErrorCode::MediaFilenameNonCanonicalUnicode
                | ErrorCode::MediaFilenameCaseDiffers
        ) {
            Some((
                HeaderKind::Media,
                "Media filename should match @Media header",
            ))
        } else if error.code == ErrorCode::InvalidLanguageCode {
            Some((
                HeaderKind::Languages,
                "Language codes should use ISO 639-3 standard",
            ))
        } else {
            None
        };
        if let Some((kind, message)) = request {
            let location = self
                .headers
                .slot(kind)
                .get_or_init(|| first_header(&self.producer.phase.document(), kind));
            if let Some(span) = location.and_then(SourceLocation::span) {
                return Some(vec![DiagnosticRelatedInformation {
                    location: Location {
                        uri: self.producer.uri.clone(),
                        range: Range::new(
                            self.index.offset_to_position(span.start()),
                            self.index.offset_to_position(span.end()),
                        ),
                    },
                    message: message.to_owned(),
                }]);
            }
        }
        error.suggestion.as_ref().map(|suggestion| {
            vec![DiagnosticRelatedInformation {
                location: Location {
                    uri: self.producer.uri.clone(),
                    range: Range::new(Position::new(0, 0), Position::new(0, 0)),
                },
                message: suggestion.clone(),
            }]
        })
    }
}

#[derive(Clone, Copy)]
enum HeaderKind {
    Participants,
    Media,
    Languages,
}

impl HeaderKind {
    const fn matches(self, header: &Header) -> bool {
        match self {
            Self::Participants => matches!(header, Header::Participants { .. }),
            Self::Media => matches!(header, Header::Media(_)),
            Self::Languages => matches!(header, Header::Languages { .. }),
        }
    }
}
