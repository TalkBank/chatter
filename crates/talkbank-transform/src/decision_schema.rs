//! Two-phase reading of versioned decision files.
//!
//! A decision file (pending adjudications, merge overrides) states its
//! `schema_version` at the top level. The shape of everything else depends on
//! that number, so the number must be judged BEFORE the body is interpreted.
//! Reading the whole document first and checking the version afterwards gets
//! this backwards: a file written under an older shape fails inside the body
//! with a field-level message ("missing field `engine`") and never reaches the
//! refusal that names the real cause.
//!
//! The body type selects its required version. [`admit`] parses source once
//! and checks that version before returning [`AdmittedDocument`] with the
//! spanned table, borrowed source and selected type. [`AdmittedDocument::body`] consumes that
//! owner to decode its fixed body interpretation.

use serde::{Deserialize, de::DeserializeOwned};

/// Why a decision document was not read.
#[derive(Debug)]
pub(crate) enum DecisionReadError {
    /// The document's `schema_version` is absent or is not the supported one.
    UnsupportedSchemaVersion {
        /// The version the document states; `None` when it states none.
        found: Option<u32>,
        /// The one version this binary reads.
        supported: u32,
    },
    /// The document is not TOML, or its body does not have the shape the
    /// supported version defines.
    Toml(String),
}

/// A document whose stated version is the one this binary supports.
pub(crate) struct AdmittedDocument<'source, Document> {
    source: &'source str,
    value: toml::Spanned<toml::de::DeTable<'source>>,
    document: std::marker::PhantomData<Document>,
}

/// Couple the interpretation to its required schema before inspecting bytes.
pub(crate) trait VersionedDecision: DeserializeOwned {
    const SCHEMA_VERSION: u32;
}

/// Phase one. Refuses a missing or unsupported version by name, before any
/// versioned payload is decoded.
pub(crate) fn admit<Document: VersionedDecision>(
    text: &str,
) -> Result<AdmittedDocument<'_, Document>, DecisionReadError> {
    let supported = Document::SCHEMA_VERSION;
    let value = toml::de::DeTable::parse(text)
        .map_err(|error| DecisionReadError::Toml(error.to_string()))?;
    let version = value
        .get_ref()
        .get("schema_version")
        .map(|version| u32::deserialize(toml::de::ValueDeserializer::from(version.clone())))
        .transpose()
        .map_err(|error| source_error(error, text))?;
    match version {
        Some(found) if found == supported => Ok(AdmittedDocument {
            source: text,
            value,
            document: std::marker::PhantomData,
        }),
        found => Err(DecisionReadError::UnsupportedSchemaVersion { found, supported }),
    }
}

impl<Document: VersionedDecision> AdmittedDocument<'_, Document> {
    /// Consume the already parsed table under the admitted body interpretation.
    pub(crate) fn body(self) -> Result<Document, DecisionReadError> {
        Document::deserialize(toml::de::Deserializer::from(self.value))
            .map_err(|error| source_error(error, self.source))
    }
}

fn source_error(mut error: toml::de::Error, source: &str) -> DecisionReadError {
    error.set_input(Some(source));
    DecisionReadError::Toml(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    struct Body {
        required: String,
    }

    impl VersionedDecision for Body {
        const SCHEMA_VERSION: u32 = 3;
    }

    /// The defect this module removes: an old document that also lacks a field
    /// the new shape requires is refused for its version, not for the field.
    /// Guards: Unsupported decision versions take precedence over missing body fields.
    /// Kind: boundary
    /// Not a type: AdmittedDocument privately retains the parsed TOML and exposes body decoding
    ///   only after the version admission edge. Version and body observations therefore cannot be
    ///   reordered by consumers. The version-2 document must be refused as UnsupportedSchemaVersion
    ///   with supported version 3 despite lacking required body content.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_old_version_is_refused_before_the_body_is_read() {
        let old = "schema_version = 2\n";
        assert!(matches!(
            admit::<Body>(old),
            Err(DecisionReadError::UnsupportedSchemaVersion {
                found: Some(2),
                supported: 3
            })
        ));
        // The same text read in one phase fails on the body instead.
    }

    /// Guards: Decision TOML without a version cannot acquire body admission.
    /// Kind: boundary
    /// Not a type: AdmittedDocument privately retains the parsed TOML and exposes body decoding
    ///   only after the version admission edge. Version and body observations therefore cannot be
    ///   reordered by consumers. The otherwise present required field must not hide the missing
    ///   schema_version identity.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_document_stating_no_version_is_refused_as_such() {
        assert!(matches!(
            admit::<Body>("required = \"x\"\n"),
            Err(DecisionReadError::UnsupportedSchemaVersion {
                found: None,
                supported: 3
            })
        ));
    }

    /// Guards: Supported-version admission retains both successful body decoding and body-shape
    ///   refusal.
    /// Kind: boundary
    /// Not a type: AdmittedDocument privately retains the parsed TOML and exposes body decoding
    ///   only after the version admission edge. Version and body observations therefore cannot be
    ///   reordered by consumers. Version 3 with required x must decode while the same version
    ///   without required must yield the TOML error. A numeric required field must retain the exact
    ///   native TOML error including source coordinates and the marked input line.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_supported_version_admits_the_body_and_its_own_errors() {
        let body: Body = admit::<Body>("schema_version = 3\nrequired = \"x\"\n")
            .and_then(AdmittedDocument::body)
            .expect("supported version and complete body");
        assert_eq!(body.required, "x");
        assert!(matches!(
            admit::<Body>("schema_version = 3\n").and_then(AdmittedDocument::body),
            Err(DecisionReadError::Toml(_))
        ));
        let malformed = "schema_version = 3\nrequired = 7\n";
        let expected = toml::from_str::<Body>(malformed)
            .expect_err("native body type refusal")
            .to_string();
        let Err(DecisionReadError::Toml(actual)) =
            admit::<Body>(malformed).and_then(AdmittedDocument::body)
        else {
            panic!("retain body type refusal");
        };
        assert_eq!(
            actual, expected,
            "retained parse must preserve native source context"
        );
    }

    /// Guards: Malformed version syntax fails before a decision document can be admitted.
    /// Kind: boundary
    /// Not a type: AdmittedDocument privately retains the parsed TOML and exposes body decoding
    ///   only after the version admission edge. Version and body observations therefore cannot be
    ///   reordered by consumers. The double-equals schema_version bytes must retain the TOML syntax
    ///   refusal.
    /// State: none
    /// Concurrency: none
    #[test]
    fn text_that_is_not_toml_is_a_toml_error() {
        assert!(matches!(
            admit::<Body>("schema_version = = 3"),
            Err(DecisionReadError::Toml(_))
        ));
    }
}
