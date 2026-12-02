//! Admitted word-internal overlap-point spelling and its semantic payload.

use serde::{Serialize, Serializer};
use talkbank_model::model::{InvalidOverlapIndex, OverlapIndex, OverlapPointKind, OverlapSpelling};

/// One complete overlap point: a glyph and an optional admitted index 2-9.
///
/// The model's [`OverlapSpelling`] reads the glyph and its digit; a digit
/// that is not an admitted [`OverlapIndex`] (only `1`) refuses the point, so
/// the word that holds it is refused at its place. The kind and index cannot
/// drift from the borrowed spelling, and lowering never reparses that
/// spelling.
///
/// Independently supplied semantic fields cannot forge an admitted point:
///
/// ```text
/// use talkbank_parser_re2c::ast::WordOverlapPoint;
/// use talkbank_model::model::OverlapPointKind;
/// let point = WordOverlapPoint {
///     text: "⌉2",
///     kind: OverlapPointKind::TopOverlapBegin,
///     index: None,
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordOverlapPoint<'a> {
    text: &'a str,
    spelling: OverlapSpelling,
}

impl<'a> WordOverlapPoint<'a> {
    /// Admit a whole overlap-point spelling, with no trailing input.
    #[must_use]
    #[cfg(test)]
    pub fn new(text: &'a str) -> Option<Result<Self, InvalidOverlapIndex>> {
        match Self::take_prefix(text)? {
            Ok((point, remaining)) => remaining.is_empty().then_some(Ok(point)),
            Err(refused) => Some(Err(refused)),
        }
    }

    /// Consume the longest lexical point prefix, retaining the remaining input.
    /// `None` when the source does not start with an overlap glyph; an error
    /// when the glyph is followed by a digit that is not an admitted index.
    pub(crate) fn take_prefix(
        source: &'a str,
    ) -> Option<Result<(Self, &'a str), InvalidOverlapIndex>> {
        Some(OverlapSpelling::read(source)?.map(|spelling| {
            let (text, remaining) = source.split_at(spelling.byte_len());
            (Self { text, spelling }, remaining)
        }))
    }

    /// The exact borrowed lexical spelling.
    #[must_use]
    pub const fn text(self) -> &'a str {
        self.text
    }

    /// The shape decoded during admission.
    #[must_use]
    pub const fn kind(self) -> OverlapPointKind {
        self.spelling.kind()
    }

    /// The optional index decoded during admission.
    #[must_use]
    pub const fn index(self) -> Option<OverlapIndex> {
        self.spelling.index()
    }
}

impl Serialize for WordOverlapPoint<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Preserve the native AST's existing [kind, spelling] inspection wire.
        (self.kind(), self.text).serialize(serializer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::WordBodyItem;

    /// Guards: Overlap-point admission preserves closed kind index spelling and tuple-shaped JSON.
    /// Kind: wire
    /// Not a type: `WordOverlapPoint` privately admits a complete glyph and optional admitted
    ///   index before exposing kind and borrowed spelling. Four glyphs with absent 2 or 9 suffixes,
    ///   the refused 1 and raw malformed zero Unicode suffixes exercise lexical admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn complete_points_own_kind_index_and_existing_wire() -> Result<(), Box<dyn std::error::Error>>
    {
        for (glyph, kind) in [
            ("⌈", OverlapPointKind::TopOverlapBegin),
            ("⌉", OverlapPointKind::TopOverlapEnd),
            ("⌊", OverlapPointKind::BottomOverlapBegin),
            ("⌋", OverlapPointKind::BottomOverlapEnd),
        ] {
            for (suffix, index) in [("", None), ("2", Some(2)), ("9", Some(9))] {
                let text = format!("{glyph}{suffix}");
                let point = WordOverlapPoint::new(&text)
                    .ok_or("expected a complete lexical overlap point")??;
                assert_eq!(point.kind(), kind);
                assert_eq!(point.index().map(OverlapIndex::get), index);
                assert_eq!(point.text().as_ptr(), text.as_ptr());
                assert_eq!(
                    serde_json::to_value(WordBodyItem::OverlapPoint(point))?,
                    serde_json::json!({"OverlapPoint": [kind, text]}),
                );
            }
        }
        for text in ["", "x", "⌈0", "⌈a", "⌈２", "⌈⌉"] {
            assert!(WordOverlapPoint::new(text).is_none(), "{text:?}");
        }
        for text in ["⌈1", "⌋1", "⌊12"] {
            assert!(
                matches!(WordOverlapPoint::new(text), Some(Err(_))),
                "{text:?}"
            );
        }
        Ok(())
    }
}
