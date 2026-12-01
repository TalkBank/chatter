//! Tier discriminator for `%pho` vs `%mod`.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology>

use super::WriteChat;

/// Type of phonological tier.
///
/// Different tier types serve different purposes while using the same
/// phonetic transcription format.
///
/// # Tier Types
///
/// - **%pho**: Actual pronunciation - what was actually said
/// - **%mod**: Model/target pronunciation - what should have been said
///
/// # Use Cases
///
/// Use **%pho** alone when documenting pronunciation is sufficient:
/// ```text
/// *CHI: hello there .
/// %pho: həˈloʊ ðɛɹ .
/// ```
///
/// Use **%pho + %mod** together when documenting speech errors or developmental patterns:
/// ```text
/// *CHI: I want three cookies .
/// %pho: aɪ wɑnt fwi kʊkiz .
/// %mod: aɪ wɑnt θri kʊkiz .
/// ```
///
/// # CHAT Format Examples
///
/// Actual pronunciation only:
/// ```text
/// %pho: həˈloʊ wɜrld .
/// ```
///
/// With model/target pronunciation:
/// ```text
/// %pho: fwi kʊkiz .
/// %mod: θri kʊkiz .
/// ```
///
/// # References
///
/// - [Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
/// - [Model Phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology)
/// - [IPA Usage](https://talkbank.org/0info/manuals/CHAT.html#IPA)
///
/// The enclosing `DependentTier` variant owns a tier's identity; this type is
/// never part of the JSON form. It names the identity where code needs to
/// speak of it: a borrowed role, a prefix, a parse-health domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoTierType {
    /// Actual pronunciation tier (%pho).
    ///
    /// Records what the speaker actually said, using phonetic notation
    /// (typically IPA or UNIBET).
    ///
    /// See: [Phonology](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
    Pho,

    /// Target/model pronunciation tier (%mod).
    ///
    /// Records the standard or intended pronunciation when the speaker's
    /// actual pronunciation (%pho) differs from the target form.
    ///
    /// See: [Model Phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology)
    Mod,
}

impl PhoTierType {
    /// The canonical CHAT prefix, including the percent sign. The one place
    /// the two spellings are written.
    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Pho => "%pho",
            Self::Mod => "%mod",
        }
    }

    /// This tier as a member of the closed set of standard tiers.
    #[must_use]
    pub const fn standard_kind(
        self,
    ) -> crate::generated::dependent_tier_labels::StandardDependentTierKind {
        use crate::generated::dependent_tier_labels::StandardDependentTierKind as Kind;
        match self {
            Self::Pho => Kind::Pho,
            Self::Mod => Kind::Mod,
        }
    }

    /// The message both parser backends give when they retain this tier's
    /// line because its body cannot be read as phonology words and groups.
    /// The wording is owned by the standard tier kind, which words every
    /// structured tier's unreadable body the same way.
    #[must_use]
    pub fn unreadable_body_message(self) -> String {
        self.standard_kind().unreadable_body_message()
    }

    /// The parse-health domain that says whether this tier was recovered.
    #[must_use]
    pub const fn health_tier(self) -> crate::model::ParseHealthTier {
        match self {
            Self::Pho => crate::model::ParseHealthTier::Pho,
            Self::Mod => crate::model::ParseHealthTier::Mod,
        }
    }
}

impl WriteChat for PhoTierType {
    /// Write tier type prefix to CHAT format
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(self.prefix())
    }
}
