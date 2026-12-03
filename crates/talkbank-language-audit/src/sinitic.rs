//! Positive evidence of written Cantonese, the one signal that separates two
//! Sinitic languages the detector cannot.
//!
//! lingua has one Chinese model. A file declaring both `zho` and `yue` gets
//! no help from it: Han text is "Chinese" either way. Written Cantonese,
//! though, uses a handful of characters Standard Written Chinese does not
//! (the possessive 嘅, the negator 唔, the perfective 咗, the copula-locative
//! 喺, "not have" 冇, the plural 啲, "thing" 嘢, and the pronouns 佢 and 哋).
//! A run holding one of them is Cantonese.
//!
//! The rule is one-sided on purpose. Their ABSENCE proves nothing: a short
//! Cantonese utterance often has none of them. So this can turn an
//! undecidable Han run into `yue`, and never into `zho`; everything it does
//! not decide stays undecidable.

use serde::Serialize;

/// The CHAT code the Cantonese rule decides for.
pub(super) const CANTONESE: &str = "yue";

/// Characters written in Cantonese and not in Standard Written Chinese.
const CANTONESE_ONLY: [char; 9] = ['嘅', '唔', '咗', '喺', '冇', '啲', '嘢', '佢', '哋'];

/// A character found in a run that marks it as written Cantonese.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct CantoneseEvidence(char);

impl CantoneseEvidence {
    /// The first Cantonese-only character in `text`, if any.
    #[must_use]
    pub fn find(text: &str) -> Option<Self> {
        text.chars()
            .find(|character| CANTONESE_ONLY.contains(character))
            .map(Self)
    }

    /// The character that decided it.
    #[must_use]
    pub const fn character(self) -> char {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::CantoneseEvidence;

    /// Guards: the Cantonese rule fires on a Cantonese-only character anywhere in a run and stays
    ///   silent on Standard Written Chinese, so a Mandarin run in a `zho, yue` file is never read
    ///   as Cantonese.
    /// Kind: policy
    /// Not a type: which characters mark written Cantonese is a fact about the writing system,
    ///   held in a table; a type cannot say whether 嘅 is in a string.
    /// State: none
    /// Concurrency: none
    #[test]
    fn cantonese_only_characters_decide_and_their_absence_does_not() {
        assert_eq!(
            CantoneseEvidence::find("我哋去咗公園").map(CantoneseEvidence::character),
            Some('哋')
        );
        assert_eq!(
            CantoneseEvidence::find("佢係我嘅朋友").map(CantoneseEvidence::character),
            Some('佢')
        );
        assert_eq!(CantoneseEvidence::find("我们去了公园"), None);
        assert_eq!(CantoneseEvidence::find("他是我的朋友"), None);
    }
}
