//! Admission for identity-preserving speaker renames, without role remapping.
use crate::speaker_token::{SpeakerToken, SpeakerTokenError};
use talkbank_model::SpeakerCode;

/// A rename admitted against the caller's complete speaker inventory.
///
/// The caller must establish source completeness and bind edits to that source.
/// Unlike `apply_mapping`, this operation neither drops turns nor changes roles.
#[derive(Debug)]
pub struct SpeakerRename {
    original: SpeakerCode,
    replacement: SpeakerToken,
}

/// An explicit no-op or an admitted change of spelling.
#[derive(Debug)]
pub enum SpeakerRenameDecision {
    /// The requested identity is already spelled this way.
    Unchanged,
    /// The replacement is valid and does not merge identities.
    Rename(SpeakerRename),
}

/// Why an identity-preserving rename cannot be admitted.
#[derive(Debug, thiserror::Error)]
pub enum SpeakerRenameError {
    /// The replacement is not a speaker token: it is unspellable at some
    /// reference site, or longer than a main tier can carry.
    #[error("replacement {0}")]
    InvalidReplacement(SpeakerTokenError),
    /// The inventory does not contain the identity being renamed.
    #[error("original speaker does not occur in the supplied inventory")]
    MissingOriginal,
    /// Another identity already has the requested spelling.
    #[error("replacement is already used by another speaker")]
    Collision,
}

impl SpeakerRename {
    /// Admit a rename against all observed speaker codes, including references
    /// without declarations. Matching is exact and case-sensitive.
    pub fn admit<'a>(
        original: &str,
        replacement: &str,
        observed: impl IntoIterator<Item = &'a str>,
    ) -> Result<SpeakerRenameDecision, SpeakerRenameError> {
        let codes: std::collections::HashSet<_> = observed.into_iter().collect();
        if original.is_empty() || !codes.contains(original) {
            return Err(SpeakerRenameError::MissingOriginal);
        }
        if original == replacement {
            return Ok(SpeakerRenameDecision::Unchanged);
        }
        let admitted = SpeakerToken::admit(SpeakerCode::new(replacement))
            .map_err(SpeakerRenameError::InvalidReplacement)?;
        if codes.contains(replacement) {
            return Err(SpeakerRenameError::Collision);
        }
        Ok(SpeakerRenameDecision::Rename(Self {
            original: SpeakerCode::new(original),
            replacement: admitted,
        }))
    }

    /// Identity whose source occurrences may be replaced.
    pub fn original(&self) -> &str {
        self.original.as_str()
    }

    /// Valid, unused replacement spelling.
    pub fn replacement(&self) -> &str {
        self.replacement.as_code().as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::validation::SpeakerTooLongForAMainTier;

    /// Guards: Speaker rename admission enforces token grammar original identity and collision
    ///   policy.
    /// Kind: boundary
    /// Not a type: SpeakerRename privately retains an admitted original/replacement pair and its
    ///   closed decision distinguishes unchanged from actual rename. Only admission can construct
    ///   the transformation capability. The supplied forbidden and allowed byte spellings plus
    ///   missing/colliding/unchanged identities must produce their precise outcomes; an
    ///   eight-character code (CHILDREN) is an ordinary target and a ninth character is refused,
    ///   as no main tier can carry it.
    /// State: none
    /// Concurrency: none
    #[test]
    fn rename_admission_preserves_identity_and_token_boundaries() {
        for target in [
            "", "A B", "CH:I", "A|B", "\n@End", "\u{15}", "🦀", "A.B", "A\"B",
        ] {
            assert!(
                SpeakerRename::admit("CHI", target, ["CHI", "MOT"]).is_err(),
                "{target:?}"
            );
        }
        for target in [
            "KID", "A_B", "A+B", "A-B", "A'B", "kid", "123", "ABC1234", "CHILDREN",
        ] {
            let SpeakerRenameDecision::Rename(rename) =
                SpeakerRename::admit("CHI", target, ["CHI", "MOT"]).unwrap()
            else {
                panic!("expected rename")
            };
            assert_eq!(rename.original(), "CHI");
            assert_eq!(rename.replacement(), target);
        }
        assert!(matches!(
            SpeakerRename::admit("CHI", "CHILDREN2", ["CHI", "MOT"]),
            Err(SpeakerRenameError::InvalidReplacement(
                SpeakerTokenError::TooLong(SpeakerTooLongForAMainTier { length: 9 })
            ))
        ));
        assert!(matches!(
            SpeakerRename::admit("CHI", "MOT", ["CHI", "MOT"]),
            Err(SpeakerRenameError::Collision)
        ));
        assert!(matches!(
            SpeakerRename::admit("CHI", "CHI", ["CHI"]),
            Ok(SpeakerRenameDecision::Unchanged)
        ));
        assert!(matches!(
            SpeakerRename::admit("CHI", "CHI", ["MOT"]),
            Err(SpeakerRenameError::MissingOriginal)
        ));
    }
}
