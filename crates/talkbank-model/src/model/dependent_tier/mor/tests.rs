//! `%mor` ITEM behavior: chunk counting and serialization shape.
//!
//! The four TIER tests that used to sit below (`count_chunks`, the chunk
//! sequence, `chunk_at`, `item_index_of_chunk`) built a `MorTier` around a
//! `Terminator::Period { location: crate::Location::Unlocated }`; they are
//! `talkbank-parser-tests/tests/integration/mor_tier_from_source.rs` now,
//! over a tier parsed from the text they named. What stays builds items, not
//! tiers, and pins the writer's output, which no parse can pin.

use super::*;
use crate::WriteChat;

/// Serializes a `%mor` item with inflectional features.
/// Guards: A plural noun item writes its POS lemma and feature separators.
/// Kind: wire
/// Not a type: Owned typed POS stem and ordered feature payloads define morphology item
///   composition. The noun dog Plur inputs must serialize exactly noun-pipe-dog-hyphen-Plur.
/// State: none
/// Concurrency: none
#[test]
fn test_mor_write_chat() -> Result<(), Box<dyn std::error::Error>> {
    let word = MorWord::new(
        PosCategory::from(crate::pos_category!("noun")),
        MorStem::new("dog")?,
    )
    .with_features(MorFeatures::from_written(["Plur"])?);
    let mor = Mor::new(word);
    assert_eq!(mor.to_chat_string(), "noun|dog-Plur");
    Ok(())
}

/// Serializes `%mor` item plus post-clitic in CHAT format.
/// Guards: Post-clitic morphology preserves feature order and tilde attachment.
/// Kind: wire
/// Not a type: Owned typed POS stem and ordered feature payloads define morphology item
///   composition. The pronoun and auxiliary payloads must emit their complete ordered feature
///   strings with one tilde.
/// State: none
/// Concurrency: none
#[test]
fn test_mor_write_chat_with_post_clitic() -> Result<(), Box<dyn std::error::Error>> {
    let main = MorWord::new(
        PosCategory::from(crate::pos_category!("pron")),
        MorStem::new("she")?,
    )
    .with_features(MorFeatures::from_written(["Prs", "Nom", "S3"])?);
    let post = MorWord::new(
        PosCategory::from(crate::pos_category!("aux")),
        MorStem::new("be")?,
    )
    .with_features(MorFeatures::from_written(["Fin", "Ind", "Pres", "S3"])?);
    let mor = Mor::new(main).with_post_clitic(post);
    assert_eq!(
        mor.to_chat_string(),
        "pron|she-Prs-Nom-S3~aux|be-Fin-Ind-Pres-S3"
    );
    Ok(())
}
