//! Lowering of utterance-level text-based dependent tiers
//!
//! One lowering (`lower_document_bullet_tier`) handles the text-based tiers that can contain inline bullets and picture references:
//! - %com (comments) - supports bullets and pictures
//! - %exp (explanation/expansion) - supports bullets
//! - %add (addressee) - supports bullets
//! - %spa (speech act) - supports bullets
//! - %sit (situation) - supports bullets
//! - %gpx (gem/pause extension) - supports bullets
//! - %int (intonation) - supports bullets
//!
//! All these tiers use structured content with text_with_bullets or text_with_bullets_and_pics nodes.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Comment_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Explanation_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Addressee_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Situation_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Intonation_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Speech_Act>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Gems>

// `pub(super)` because `%act` and `%cod` are bullet-capable free-text bodies
// with the same five-state policy, lowered by this one helper.
pub(super) mod helpers;

pub(in crate::parser) use helpers::lower_document_bullet_tier;
