//! The `@ID` language field as written: language codes separated by commas.
//!
//! Both parser backends read the field into the same comma-delimited
//! [`IdLanguageItems`]: a first item, then one item after each comma, each
//! a code or empty. Two codes with no comma between them cannot be written
//! in that shape. [`IdLanguageItems::admit`] is the one owner of the list's
//! shape rule: every comma separates two language codes. An empty item
//! (`eng,, zho`, `eng,`, `,eng`) is not whitespace to be trimmed but a value
//! the transcriber did not write, so it is reported where the list is born
//! (E510, once per comma that bounds an empty item), and the list is kept
//! in its recovery state, [`IdLanguages::WithEmptyItems`], never as clean
//! codes.
//!
//! A blank field (one empty item and no comma) is the empty-field case,
//! which validation reports once as E510 for the whole field: it is an
//! empty [`IdLanguages::Separated`] list. A field of commas alone (`,`) has
//! written empty items and is reported here like any other.
//!
//! Ruled 2026-11-18: an empty list item is an error in both parsers.

use super::LanguageCode;
use crate::model::{LanguageCodes, NonEmptyVec, WriteChat};
use crate::{ErrorCode, ErrorSink, ParseError, Span};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use talkbank_derive::{SemanticEq, SpanShift};

/// One item of a written `@ID` language list: between two commas, or
/// before the first, or after the last. Whitespace is not an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdLanguageItem {
    /// A language code.
    Code(LanguageCode),
    /// Nothing but whitespace.
    Empty,
}

/// A written `@ID` language field as comma-delimited items: the first item,
/// then each comma with the item after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdLanguageItems {
    first: IdLanguageItem,
    rest: Vec<(Span, IdLanguageItem)>,
}

impl IdLanguageItems {
    /// A list whose first item is `first`.
    #[must_use]
    pub const fn new(first: IdLanguageItem) -> Self {
        Self {
            first,
            rest: Vec::new(),
        }
    }

    /// The comma at `comma`, and the item after it.
    pub fn push(&mut self, comma: Span, item: IdLanguageItem) {
        self.rest.push((comma, item));
    }

    /// Admit the list: its codes in order, with one E510 for each comma that
    /// bounds an empty item. An item is located at the comma that begins it,
    /// the first item at the comma that ends it; a comma that both ends one
    /// empty item and begins another (`,,eng`) is reported once.
    ///
    /// One walk: the comma before item `j + 1` is reported when that item is
    /// empty, and the first comma also when the first item is.
    pub fn admit(self, errors: &impl ErrorSink) -> IdLanguages {
        let Self { first, rest } = self;
        let mut layout = Layout::default();
        let first_empty = layout.record(first);
        if rest.is_empty() {
            // A blank field, or one code: validation's to judge.
            return IdLanguages::Separated(layout.codes.into());
        }
        for (position, (comma, item)) in rest.into_iter().enumerate() {
            let empty = layout.record(item);
            if empty || (position == 0 && first_empty) {
                errors.report(
                    ParseError::at_span(
                        ErrorCode::EmptyIDLanguage,
                        comma,
                        "Empty item in the @ID language list: each comma must separate two language codes",
                    )
                    .with_suggestion("Remove the extra comma"),
                );
            }
        }
        layout.finish()
    }
}

/// The codes and empty items of a list, in order, while it is walked.
#[derive(Default)]
struct Layout {
    codes: Vec<LanguageCode>,
    /// For each empty item, how many codes come before it.
    empty_before: Vec<usize>,
}

impl Layout {
    /// Record one item, saying whether it is empty.
    fn record(&mut self, item: IdLanguageItem) -> bool {
        match item {
            IdLanguageItem::Code(code) => {
                self.codes.push(code);
                false
            }
            IdLanguageItem::Empty => {
                self.empty_before.push(self.codes.len());
                true
            }
        }
    }

    fn finish(self) -> IdLanguages {
        let codes = LanguageCodes::from(self.codes);
        match NonEmptyVec::try_from(self.empty_before) {
            Ok(empty_before) => IdLanguages::WithEmptyItems(EmptyItemList {
                codes,
                empty_before,
            }),
            Err(_) => IdLanguages::Separated(codes),
        }
    }
}

/// The `@ID` language field of the model.
///
/// It dereferences to its codes, in order, in both states, so a reader of
/// the participant's languages reads them alike. Whether the list is clean
/// is a separate fact: a list with an empty item is a recovery state
/// ([`Self::is_recovery`]) that error-free admission refuses, and its
/// writer writes the empty items back rather than a repaired list.
///
/// On the wire it is an array with `null` for each empty item, so the two
/// states round-trip and the empty items can stand only where they were.
#[derive(Clone, PartialEq, Eq, SemanticEq, SpanShift)]
pub enum IdLanguages {
    /// Every comma separates two codes. Also the blank field, which
    /// validation reports.
    Separated(LanguageCodes),
    /// At least one item is empty: reported (E510) where the list was read.
    WithEmptyItems(EmptyItemList),
}

/// A language list with empty items: its codes, and where each empty item
/// stands among them. Built only by admission or from the wire, so every
/// position is within the codes and in order.
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub struct EmptyItemList {
    codes: LanguageCodes,
    /// For each empty item, in order, how many codes come before it.
    empty_before: NonEmptyVec<usize>,
}

impl IdLanguages {
    /// The codes, in order.
    #[must_use]
    pub const fn codes(&self) -> &LanguageCodes {
        match self {
            Self::Separated(codes) => codes,
            Self::WithEmptyItems(list) => &list.codes,
        }
    }

    /// Whether the list holds an empty item: the recovery a document must
    /// not hold to be error-free.
    #[must_use]
    pub const fn is_recovery(&self) -> bool {
        match self {
            Self::Separated(_) => false,
            Self::WithEmptyItems(_) => true,
        }
    }

    /// Name `to` wherever this list names `from`, reporting whether it
    /// changed, by the same rule as
    /// [`DeclaredLanguages::retag`](crate::model::DeclaredLanguages::retag):
    /// a `to` the list already names merges with it, and the merged code
    /// keeps the EARLIER of the two positions, so a participant's first
    /// language stays the same language under its right name. An empty item
    /// keeps its place among the codes.
    pub fn retag(&mut self, from: &LanguageCode, to: &LanguageCode) -> bool {
        if from == to || !self.codes().iter().any(|code| code == from) {
            return false;
        }
        let mut named_to = false;
        let items: Vec<Option<LanguageCode>> = self
            .items()
            .filter_map(|item| match item {
                None => Some(None),
                Some(code) => {
                    let code = if code == from { to } else { code };
                    if code == to {
                        // Only the earlier of `to` and the relabelled `from`
                        // is kept.
                        if named_to {
                            return None;
                        }
                        named_to = true;
                    }
                    Some(Some(code.clone()))
                }
            })
            .collect();
        *self = Self::from(items);
        true
    }

    /// Every item as written, `None` for an empty one.
    fn items(&self) -> impl Iterator<Item = Option<&LanguageCode>> {
        let (codes, empty_before): (&LanguageCodes, &[usize]) = match self {
            Self::Separated(codes) => (codes, &[]),
            Self::WithEmptyItems(list) => (&list.codes, &list.empty_before),
        };
        let mut empties = empty_before.iter().copied().peekable();
        let mut codes = codes.iter().enumerate().peekable();
        std::iter::from_fn(move || {
            let next_code = codes.peek().map(|(position, _)| *position);
            match (empties.peek().copied(), next_code) {
                // An empty item stands before the next code (or after the
                // last).
                (Some(before), Some(code)) if before <= code => {
                    empties.next();
                    Some(None)
                }
                (Some(_), None) => {
                    empties.next();
                    Some(None)
                }
                (Some(_) | None, Some(_)) => codes.next().map(|(_, code)| Some(code)),
                (None, None) => None,
            }
        })
    }
}

impl std::fmt::Debug for IdLanguages {
    /// A separated list shows as its codes, as the field did before it had
    /// a recovery state; a list with empty items shows that state.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Separated(codes) => codes.fmt(f),
            Self::WithEmptyItems(list) => f.debug_tuple("WithEmptyItems").field(list).finish(),
        }
    }
}

impl Deref for IdLanguages {
    type Target = LanguageCodes;

    /// The codes, in order.
    fn deref(&self) -> &LanguageCodes {
        self.codes()
    }
}

impl From<LanguageCodes> for IdLanguages {
    /// A list built from codes has a comma between every two: nothing is
    /// recovered.
    fn from(codes: LanguageCodes) -> Self {
        Self::Separated(codes)
    }
}

impl From<Vec<Option<LanguageCode>>> for IdLanguages {
    /// The wire form: each item in order, `None` for an empty one.
    fn from(items: Vec<Option<LanguageCode>>) -> Self {
        let mut layout = Layout::default();
        for item in items {
            layout.record(match item {
                Some(code) => IdLanguageItem::Code(code),
                None => IdLanguageItem::Empty,
            });
        }
        layout.finish()
    }
}

impl WriteChat for IdLanguages {
    /// Writes the items as written, each comma followed by a space: an
    /// empty item writes nothing between its commas.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Separated(codes) => codes.write_chat(w),
            Self::WithEmptyItems(_) => {
                for (position, item) in self.items().enumerate() {
                    if position > 0 {
                        w.write_char(',')?;
                    }
                    if let Some(code) = item {
                        code.write_chat(w)?;
                    }
                }
                Ok(())
            }
        }
    }
}

impl Serialize for IdLanguages {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.items())
    }
}

impl<'de> Deserialize<'de> for IdLanguages {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<Option<LanguageCode>>::deserialize(deserializer).map(Self::from)
    }
}

impl JsonSchema for IdLanguages {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "IdLanguages".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut schema = <Vec<Option<LanguageCode>>>::json_schema(generator);
        schema.insert(
            "description".to_owned(),
            "The @ID language items in order; null is an empty item, which the parser reported (E510)."
                .into(),
        );
        schema
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCollector;
    use crate::model::ChatString;

    /// Items from a compact spelling: a letter run is a code, `,` a comma at
    /// its byte offset, a space nothing (extra whitespace is not an item).
    fn items(field: &str) -> Result<IdLanguageItems, Box<dyn std::error::Error>> {
        let item = |text: &str| -> Result<_, Box<dyn std::error::Error>> {
            Ok(match text.trim() {
                "" => IdLanguageItem::Empty,
                code => IdLanguageItem::Code(
                    LanguageCode::new(code).map_err(|error| format!("test code: {error:?}"))?,
                ),
            })
        };
        let mut segments = field.split(',');
        let mut list = IdLanguageItems::new(item(segments.next().unwrap_or_default())?);
        for (segment, (at, _)) in segments.zip(field.match_indices(',')) {
            list.push(Span::new(at, at + 1), item(segment)?);
        }
        Ok(list)
    }

    /// Guards: Every empty item of a written `@ID` language list is one E510
    ///   at the comma that begins it (the first item at the comma that ends
    ///   it), the list keeps its empty items as a recovery state rather than
    ///   clean codes, and the writer writes them back (ruling of 2026-11-18).
    /// Kind: policy
    /// Not a type: Which commas are reported depends on the order of empty
    ///   and filled items in the source, which both parsers produce as
    ///   `IdLanguageItems`; that shape already makes two adjacent codes
    ///   unwritable and the recovery state already keeps the list from
    ///   passing as clean, and this fixes where and how often each empty
    ///   item is reported and what is written back.
    /// State: none
    /// Concurrency: none
    #[test]
    fn empty_items_are_reported_once_at_their_comma_and_kept()
    -> Result<(), Box<dyn std::error::Error>> {
        for (field, codes, commas, written) in [
            ("eng, zho", 2, vec![], "eng, zho"),
            ("eng,zho", 2, vec![], "eng, zho"),
            ("eng,, zho", 2, vec![3], "eng,,zho"),
            ("eng, , zho", 2, vec![3], "eng,,zho"),
            ("eng,", 1, vec![3], "eng,"),
            (",eng", 1, vec![0], ",eng"),
            (",,eng", 1, vec![0], ",,eng"),
            ("eng,,,zho", 2, vec![3, 4], "eng,,,zho"),
            (",", 0, vec![0], ","),
            (",,", 0, vec![0, 1], ",,"),
            ("", 0, vec![], ""),
        ] {
            let errors = ErrorCollector::new();
            let admitted = items(field)?.admit(&errors);
            assert_eq!(admitted.len(), codes, "{field}");
            assert_eq!(admitted.is_recovery(), !commas.is_empty(), "{field}");
            assert_eq!(
                ChatString::render(|w| admitted.write_chat(w)),
                written,
                "{field}"
            );
            let reported: Vec<usize> = errors
                .into_vec()
                .into_iter()
                .map(|error| {
                    assert_eq!(error.code, ErrorCode::EmptyIDLanguage, "{field}");
                    error
                        .location
                        .span()
                        .map(|span| span.start())
                        .ok_or("an unlocated empty-item report")
                })
                .collect::<Result<_, _>>()?;
            assert_eq!(reported, commas, "{field}");
        }
        Ok(())
    }

    /// Guards: The wire form keeps each empty item where it was, so a
    ///   recovered list read back from JSON is still a recovery state.
    /// Kind: wire
    /// Not a type: JSON is external bytes; the serde impls are the
    ///   boundary that maps them onto the two states.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_wire_form_keeps_empty_items_in_place() -> Result<(), Box<dyn std::error::Error>> {
        let admitted = items("eng,,zho,")?.admit(&ErrorCollector::new());
        let json =
            serde_json::to_string(&admitted).map_err(|error| format!("serializes: {error:?}"))?;
        assert_eq!(json, r#"["eng",null,"zho",null]"#);
        let read: IdLanguages =
            serde_json::from_str(&json).map_err(|error| format!("deserializes: {error:?}"))?;
        assert_eq!(read, admitted);
        let clean: IdLanguages = serde_json::from_str(r#"["eng","zho"]"#)
            .map_err(|error| format!("deserializes: {error:?}"))?;
        assert!(!clean.is_recovery());
        Ok(())
    }
}
