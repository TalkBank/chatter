//! A timing bullet scopes the utterance material since the previous bullet
//! (or since the utterance began), so it must have some.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::alignment::helpers::{ContentItem, walk_content};
use crate::model::{BulletState, MainTier};
use crate::validation::ValidationContext;
use crate::{ErrorCode, ErrorSink, ParseError};

/// What the next bullet has to time.
///
/// Each bullet times the material since the previous bullet, so a bullet
/// returns the walk to [`ScopeState::AwaitingMaterialSinceBullet`]: in
/// `hello •100_200• . •200_300•` the final bullet times nothing (a ruling
/// of 2026-11-25, for review; CLAN CHECK error 73).
#[derive(Clone, Copy)]
enum ScopeState {
    /// Recovery left the tier's content uncertain: nothing is claimed.
    RecoveryUncertain,
    /// No material yet in the utterance.
    AwaitingMaterial,
    /// A bullet has timed everything so far; nothing has come since.
    AwaitingMaterialSinceBullet,
    /// Material since the start or the last bullet.
    Established,
}

impl ScopeState {
    /// Check `bullet` against what it must time, and give the state after it.
    fn check_bullet(self, bullet: &BulletState, errors: &impl ErrorSink) -> Self {
        let Some(bullet) = bullet.as_parsed() else {
            return self;
        };
        let missing = match self {
            Self::RecoveryUncertain => return self,
            Self::Established => None,
            Self::AwaitingMaterial => Some((
                "Timing bullet has no preceding utterance material",
                "Place the bullet after the material it times; use explicit 0 for a nonverbal utterance",
            )),
            Self::AwaitingMaterialSinceBullet => Some((
                "Timing bullet has no utterance material since the previous bullet",
                "Remove one of the two bullets, or place each after the material it times",
            )),
        };
        if let Some((message, suggestion)) = missing {
            errors.report(
                ParseError::at_location(
                    ErrorCode::TimingBulletBeforeContent,
                    bullet.location,
                    message,
                )
                .with_suggestion(suggestion),
            );
        }
        Self::AwaitingMaterialSinceBullet
    }
}

/// Keep uncertain recovery distinct from proven absence of preceding material.
pub(crate) fn check_leading_bullets(
    main: &MainTier,
    context: &ValidationContext,
    errors: &impl ErrorSink,
) {
    let mut state = match context.main_tier_parse {
        crate::validation::MainTierParse::Recovered => ScopeState::RecoveryUncertain,
        crate::validation::MainTierParse::Read => ScopeState::AwaitingMaterial,
    };
    walk_content(&main.content.content, None, &mut |item| match item {
        ContentItem::Word(_)
        | ContentItem::ReplacedWord(_)
        | ContentItem::Event(_)
        | ContentItem::Action(_)
        | ContentItem::Pause(_)
        | ContentItem::OtherSpokenEvent(_)
        | ContentItem::NonvocalSimple(_) => state = ScopeState::Established,
        ContentItem::InternalBullet(bullet) => state = state.check_bullet(bullet, errors),
        ContentItem::OrphanAnnotation(_)
        | ContentItem::Unreadable(_)
        | ContentItem::Freecode(_)
        | ContentItem::Separator(_)
        | ContentItem::OverlapPoint(_)
        | ContentItem::LongFeatureBegin(_)
        | ContentItem::LongFeatureEnd(_)
        | ContentItem::UnderlineBegin(_)
        | ContentItem::UnderlineEnd(_)
        | ContentItem::NonvocalBegin(_)
        | ContentItem::NonvocalEnd(_) => {}
    });
    if let Some(bullet) = &main.content.bullet {
        state.check_bullet(bullet, errors);
    }
}
