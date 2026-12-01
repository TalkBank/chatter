//! Admission for the custom dependent-tier namespace.

use crate::generated::dependent_tier_labels::StandardDependentTierKind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use talkbank_derive::{SemanticEq, SpanShift};

/// The label is not a complete custom-tier name.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("custom tier label must match x[A-Za-z][A-Za-z0-9]*")]
pub struct InvalidUserDefinedDependentTierLabel;

/// A complete custom-tier label, including its leading x but no percent sign.
/// Construction and JSON import admit only the custom namespace and exclude line delimiters.
///
/// Build custom dependent tiers with the full label rather than a separate
/// suffix-only representation:
///
/// ```
/// use talkbank_model::{
///     DependentTier, Location, RecoveryText, UserDefinedDependentTier,
///     UserDefinedDependentTierLabel,
/// };
/// let tier = DependentTier::UserDefined(UserDefinedDependentTier {
///     label: UserDefinedDependentTierLabel::new("xgesture")?,
///     content: Some(RecoveryText::new("points")?),
///     location: Location::Unlocated,
/// });
/// assert_eq!(tier.to_string(), "%xgesture:\tpoints");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "String")]
pub struct UserDefinedDependentTierLabel(UserDefinedLabelMeaning);

/// Classified only at label admission; neither state interprets a payload.
#[derive(Clone, Debug, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
enum UserDefinedLabelMeaning {
    Custom(SmolStr),
    CommentedStandard {
        spelling: SmolStr,
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        standard: StandardDependentTierKind,
    },
}

impl Serialize for UserDefinedDependentTierLabel {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl UserDefinedDependentTierLabel {
    /// Admit the full label once, before it enters the AST.
    pub fn new(text: impl AsRef<str>) -> Result<Self, InvalidUserDefinedDependentTierLabel> {
        let text = text.as_ref();
        let Some(suffix) = text.strip_prefix('x') else {
            return Err(InvalidUserDefinedDependentTierLabel);
        };
        let mut bytes = suffix.bytes();
        if !bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
            || !bytes.all(|byte| byte.is_ascii_alphanumeric())
        {
            return Err(InvalidUserDefinedDependentTierLabel);
        }
        let standard =
            StandardDependentTierKind::shadowed_by(suffix.trim_start_matches(['x', 'X']));
        let spelling = SmolStr::new(text);
        Ok(Self(match standard {
            Some(standard) => UserDefinedLabelMeaning::CommentedStandard { spelling, standard },
            None => UserDefinedLabelMeaning::Custom(spelling),
        }))
    }

    /// Borrow the original admitted spelling.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            UserDefinedLabelMeaning::Custom(spelling)
            | UserDefinedLabelMeaning::CommentedStandard { spelling, .. } => spelling.as_str(),
        }
    }
    /// A standard-looking label, without assigning that tier's interpretation.
    pub(crate) const fn shadowed_standard_tier(&self) -> Option<StandardDependentTierKind> {
        match self.0 {
            UserDefinedLabelMeaning::Custom(_) => None,
            UserDefinedLabelMeaning::CommentedStandard { standard, .. } => Some(standard),
        }
    }
}

impl TryFrom<String> for UserDefinedDependentTierLabel {
    type Error = InvalidUserDefinedDependentTierLabel;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}
impl TryFrom<&str> for UserDefinedDependentTierLabel {
    type Error = InvalidUserDefinedDependentTierLabel;
    fn try_from(text: &str) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}
impl std::ops::Deref for UserDefinedDependentTierLabel {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}
impl AsRef<str> for UserDefinedDependentTierLabel {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
impl std::fmt::Display for UserDefinedDependentTierLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
impl crate::model::WriteChat for UserDefinedDependentTierLabel {
    fn write_chat<W: crate::model::ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        writer.write_str(self.as_str())
    }
}
impl JsonSchema for UserDefinedDependentTierLabel {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "UserDefinedDependentTierLabel".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^x[A-Za-z][A-Za-z0-9]*$",
            "not": { "pattern": "[^A-Za-z0-9]" }
        })
    }
}
