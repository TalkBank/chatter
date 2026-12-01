//! Parser for inline picture references (`%pic`) inside tier text.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, InlinePicNode, SourceBound};
use crate::parser::node_span::span_of;
use talkbank_model::{
    InvalidPictureFilename, ParseOutcome, PictureFilename, model::BulletContentSegment,
};

/// A nonempty filename admitted from delimited inline-picture text.
///
/// The inline_pic node is now a single token matching:
///   `\u{15}%pic:"FILENAME"\u{15}`
///
/// Construction checks the delimiters and filename before ownership conversion.
#[derive(Debug, PartialEq)]
pub(super) struct InlinePictureFilename(PictureFilename);

#[derive(Debug, PartialEq, thiserror::Error)]
enum InlinePictureError {
    #[error("inline picture delimiters are incomplete")]
    Delimiters,
    #[error(transparent)]
    Filename(#[from] InvalidPictureFilename),
}

impl InlinePictureFilename {
    fn admit(text: &str) -> Result<Self, InlinePictureError> {
        let inner = text
            .strip_prefix("\u{15}%pic:\"")
            .ok_or(InlinePictureError::Delimiters)?;
        let filename = inner
            .strip_suffix("\"\u{15}")
            .ok_or(InlinePictureError::Delimiters)?;
        Ok(Self(PictureFilename::new(filename)?))
    }

    /// Consume the filename proof at the model boundary, without an untyped
    /// intermediate string or a second allocation before the segment owns it.
    pub(super) fn into_segment(self) -> BulletContentSegment {
        BulletContentSegment::from_picture_filename(self.0)
    }
}

/// Converts one `inline_pic` node into a picture filename.
///
/// **Grammar Rule (coarsened):**
/// ```text
/// inline_pic: $ => token(/\u0015%pic:"[a-zA-Z0-9][a-zA-Z0-9\/\-_'.]*"\u0015/)
/// ```
///
/// Returns the admitted filename or rejection, streaming errors via `ErrorSink`.
pub(super) fn parse_inline_pic<'tree, 'source>(
    typed: SourceBound<'tree, 'source, InlinePicNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<InlinePictureFilename> {
    let node = typed.raw_node();
    let source = typed.source();
    let text = typed.text();

    match InlinePictureFilename::admit(text) {
        Ok(filename) => ParseOutcome::parsed(filename),
        Err(error) => {
            errors.report(ParseError::new(
                ErrorCode::TreeParsingError,
                DiagnosticLocation::new(span_of(node)),
                ErrorContext::new(source, span_of(node), "inline_pic"),
                format!("Invalid inline picture reference: {error}"),
            ));
            ParseOutcome::rejected()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TreeSitterParser;
    use crate::error::ErrorCollector;

    /// Guards: Picture lowering preserves checked filenames while refusing injected delimiters.
    /// Kind: contract
    /// Not a type: SourceBound and ReadableRecovery retain the exact producing tree and admitted
    ///   source ranges before model lowering. Actual reference tokens and raw missing-wrapper
    ///   empty-name newline quote and NAK inputs must cross lexical admission.
    /// State: [native-tree-identity]
    /// Concurrency: [native-tree-isolation]
    #[test]
    fn real_picture_tokens_admit_filenames_and_refuse_malformed_delimiters() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/content/media-bullets.cha"
        ));
        let parser = TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("parse");
        let mut witnessed = 0;
        for region in parsed.root().expect("root").descendants() {
            let region = region.expect("readable descendant");
            let Some(picture) = region.typed::<InlinePicNode>() else {
                continue;
            };
            let text = picture.text();
            let admitted = InlinePictureFilename::admit(text).expect("reference picture");
            let errors = ErrorCollector::new();
            assert_eq!(
                parse_inline_pic(picture, &errors).into_option(),
                Some(admitted)
            );
            assert!(errors.into_vec().is_empty());
            // Retained-token delimiter mutations exercise the admission boundary,
            // not fabricated tree-sitter nodes or production recovery witnesses.
            assert!(InlinePictureFilename::admit(&text[1..]).is_err());
            assert!(InlinePictureFilename::admit(&text[..text.len() - 1]).is_err());
            assert!(InlinePictureFilename::admit("\u{15}%pic:\"\"\u{15}").is_err());
            for filename in ["a\nb.jpg", "a\rb.jpg", "a\"b.jpg", "a\u{15}b.jpg"] {
                let delimited = format!("\u{15}%pic:\"{filename}\"\u{15}");
                assert!(matches!(
                    InlinePictureFilename::admit(&delimited),
                    Err(InlinePictureError::Filename(_)),
                ));
            }
            // The leaf cannot receive a different source after admission.
            witnessed += 1;
        }
        assert!(witnessed > 0);
    }
}
