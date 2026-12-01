//! Cardinality admission for mixed and ambiguous word languages.

use std::sync::Arc;

use crate::{LanguageCode, LanguageCodeError};

/// At least two language codes, in their authored order.
///
/// This proves cardinality only. Code shape and registry membership retain
/// their separate shared validation policy. The marker, its resolution and
/// language metadata share the same immutable list. The JSON representation
/// remains an array, with the same cardinality admission on import.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    talkbank_derive::SemanticEq,
    talkbank_derive::SpanShift,
)]
#[serde(try_from = "Vec<LanguageCode>")]
pub struct MultipleLanguageCodes(#[span_shift(skip)] Arc<[LanguageCode]>);

impl schemars::JsonSchema for MultipleLanguageCodes {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "MultipleLanguageCodes".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut schema = <Vec<LanguageCode> as schemars::JsonSchema>::json_schema(generator);
        schema.insert("minItems".into(), 2.into());
        schema
    }
}

/// A mixed or ambiguous marker did not provide at least two language codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("mixed or ambiguous language marker requires at least two codes; found {observed}")]
pub struct TooFewLanguageCodes {
    /// Number of codes that were actually supplied.
    pub observed: usize,
}

impl TryFrom<Vec<LanguageCode>> for MultipleLanguageCodes {
    type Error = TooFewLanguageCodes;

    fn try_from(codes: Vec<LanguageCode>) -> Result<Self, Self::Error> {
        if codes.len() < 2 {
            Err(TooFewLanguageCodes {
                observed: codes.len(),
            })
        } else {
            Ok(Self(codes.into()))
        }
    }
}

impl MultipleLanguageCodes {
    /// Admit one code and the non-optional remainder after a separator.
    /// Splitting the remainder always supplies at least one segment. An
    /// empty segment refuses admission through `LanguageCode::new`.
    pub(in crate::model) fn from_split(
        first: &str,
        remainder: &str,
        separator: char,
    ) -> Result<Self, LanguageCodeError> {
        std::iter::once(first)
            .chain(remainder.split(separator))
            .map(LanguageCode::new)
            .collect::<Result<Arc<[_]>, _>>()
            .map(Self)
    }

    /// Borrow the admitted codes without granting length-changing access.
    #[must_use]
    pub fn as_slice(&self) -> &[LanguageCode] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    /// Guards: Mixed and ambiguous marker, resolution and metadata JSON reject short lists
    ///   and preserve the authored order of admitted lists.
    /// Kind: wire
    /// Not a type: `MultipleLanguageCodes` carries the cardinality proof between stages.
    ///   Recursive JSON input for every public carrier must actually enter that boundary.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_language_carrier_uses_the_same_wire_admission()
    -> Result<(), Box<dyn std::error::Error>> {
        for wire in ["[]", "[\"eng\"]"] {
            for (variant, kind) in [("Multiple", "multiple"), ("Ambiguous", "ambiguous")] {
                let resolution = format!("{{\"{variant}\":{wire}}}");
                let marker = format!("{{\"type\":\"{kind}\",\"code\":{wire}}}");
                assert!(serde_json::from_str::<crate::WordLanguageMarker>(&marker).is_err());
                assert!(
                    serde_json::from_str::<crate::validation::LanguageResolution>(&resolution)
                        .is_err()
                );
                assert!(serde_json::from_str::<crate::WordLanguages>(&resolution).is_err());
            }
        }
        for wire in ["[\"spa\",\"eng\"]", "[\"fra\",\"eng\",\"spa\"]"] {
            for (variant, kind) in [("Multiple", "multiple"), ("Ambiguous", "ambiguous")] {
                let marker = format!("{{\"type\":\"{kind}\",\"code\":{wire}}}");
                let admitted: crate::WordLanguageMarker = serde_json::from_str(&marker)?;
                assert_eq!(serde_json::to_string(&admitted)?, marker);
                let wire = format!("{{\"{variant}\":{wire}}}");
                let resolution: crate::validation::LanguageResolution = serde_json::from_str(&wire)
                    .map_err(|error| format!("resolved languages: {error:?}"))?;
                let metadata: crate::WordLanguages = serde_json::from_str(&wire)
                    .map_err(|error| format!("language metadata: {error:?}"))?;
                assert_eq!(
                    serde_json::to_string(&resolution)
                        .map_err(|error| format!("resolution wire: {error:?}"))?,
                    wire
                );
                assert_eq!(
                    serde_json::to_string(&metadata)
                        .map_err(|error| format!("metadata wire: {error:?}"))?,
                    wire
                );
            }
        }
        Ok(())
    }
}
