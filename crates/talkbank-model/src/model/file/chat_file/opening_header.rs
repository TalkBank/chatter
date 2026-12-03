//! A header admitted to stand at the end of a file's opening headers, and
//! the one route that writes it there.
//!
//! A tool that adds a `@Comment` (a provenance stamp, a review warning) has
//! to choose a line for it. Choosing by hand re-derives CHAT's header order
//! at every call site, and one such choice, "before the first utterance, or
//! else at the last line", wrote the comment after `@End` in a file with no
//! utterances. [`OpeningHeader`] admits only the kinds that may stand at the
//! end of the opening headers any number of times, judged by the one
//! placement classification the validator also reads
//! ([`HeaderKind::place`]), and [`ChatFile::insert_opening_header`] is where
//! it goes: before the first line that ends the opening headers, which is an
//! utterance, a gem, an `@New Episode` or `@End`.

use crate::model::header::HeaderPlace;
use crate::model::{Header, HeaderKind};
use crate::{ChatFile, Line, Location};

/// A header that may stand at the end of the opening headers any number of
/// times: `@Comment`, `@Date`, `@Situation` and the other headers placed
/// throughout a file. Only [`TryFrom<Header>`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningHeader(Header);

impl OpeningHeader {
    /// The admitted header.
    #[must_use]
    pub const fn header(&self) -> &Header {
        &self.0
    }
}

/// A header refused by [`OpeningHeader`]'s admission: its kind has its own
/// place in the file (a structural marker, an opening declaration, a hidden
/// header, a gem, a header counted once) or no label to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("@{} has its own place in the file; it is not inserted at the end of the opening headers", .kind.label())]
pub struct UnplaceableHeader {
    /// The refused header's kind.
    pub kind: HeaderKind,
}

impl TryFrom<Header> for OpeningHeader {
    type Error = UnplaceableHeader;

    /// Admit a header placed anywhere after `@Begin` any number of times;
    /// refuse every other place, each of which a writer chooses by its own
    /// rule.
    fn try_from(header: Header) -> Result<Self, Self::Error> {
        let kind = header.kind();
        match kind.place() {
            HeaderPlace::Repeatable => Ok(Self(header)),
            HeaderPlace::Hidden
            | HeaderPlace::Opening
            | HeaderPlace::Boundary
            | HeaderPlace::Marker
            | HeaderPlace::Gem
            | HeaderPlace::OnceThroughout
            | HeaderPlace::Unlabelled => Err(UnplaceableHeader { kind }),
        }
    }
}

/// Whether `line` ends the opening headers: an utterance, or a header whose
/// place ends them ([`HeaderPlace::ends_opening_headers`]).
fn ends_opening(line: &Line) -> bool {
    match line {
        Line::Utterance(_) => true,
        Line::Header(header) => header.header().kind().place().ends_opening_headers(),
        Line::Unreadable(_) | Line::Record(_) => false,
    }
}

impl ChatFile {
    /// Write `header` at the end of the opening headers: before the first
    /// utterance, gem, `@New Episode` or `@End`, after any opening header
    /// already there (so repeated insertions keep their order). A file with
    /// none of those lines gets it as its last line.
    pub fn insert_opening_header(&mut self, header: OpeningHeader) {
        let line = Line::header(Location::Unlocated, header.0);
        self.edit_lines(|mut lines| {
            let at = lines.iter().position(ends_opening).unwrap_or(lines.len());
            lines.insert(at, line);
            lines
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CommentContent;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn comment(text: &str) -> Result<Header, crate::model::CommentTextError> {
        Ok(Header::Comment {
            content: CommentContent::try_from_text(text)?,
        })
    }

    fn kinds(file: &ChatFile) -> Vec<String> {
        file.lines()
            .iter()
            .map(|line| match line {
                Line::Header(header) => header.header().kind().label().to_owned(),
                Line::Utterance(_) => "*".to_owned(),
                Line::Unreadable(_) | Line::Record(_) => "?".to_owned(),
            })
            .collect()
    }

    /// Guards: the insertion point is the end of the opening headers, before
    ///   `@End` when there is no utterance, and repeated insertions keep their
    ///   order.
    /// Kind: policy
    /// Not a type: where in a line sequence a header goes is a position the
    ///   admission type cannot carry; the placement algorithm is the claim.
    /// State: in-memory model built from header values; no files.
    /// Concurrency: none
    #[test]
    fn an_opening_header_goes_before_end_when_nothing_else_ends_the_opening() -> TestResult {
        let mut file = ChatFile::new(vec![
            Line::header(Location::Unlocated, Header::Utf8),
            Line::header(Location::Unlocated, Header::Begin),
            Line::header(Location::Unlocated, Header::End),
        ]);
        for text in ["first", "second"] {
            file.insert_opening_header(OpeningHeader::try_from(comment(text)?)?);
        }
        assert_eq!(kinds(&file), ["UTF8", "Begin", "Comment", "Comment", "End"]);
        Ok(())
    }

    /// Guards: structural and once-only headers are refused, a comment is
    ///   admitted.
    /// Kind: policy
    /// Not a type: the admission is the type; this checks its verdicts on the
    ///   kinds whose placement the validator already fixes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn headers_with_their_own_place_are_refused() -> TestResult {
        assert!(OpeningHeader::try_from(comment("x")?).is_ok());
        for header in [Header::Begin, Header::End, Header::Utf8] {
            let kind = header.kind();
            assert_eq!(
                OpeningHeader::try_from(header),
                Err(UnplaceableHeader { kind })
            );
        }
        Ok(())
    }
}
