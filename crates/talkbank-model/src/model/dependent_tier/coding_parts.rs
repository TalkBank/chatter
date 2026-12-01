use super::{BulletContent, BulletContentBullet, BulletContentPicture, BulletContentSegment};

/// The exact spelling of a dollar-prefixed token on the coding tier.
///
/// Admitted from one physical text run. Its meaning belongs to the research
/// project that supplied it.
#[talkbank_derive::chat_model(construct("Coding_Tier", "cod_dependent_tier"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodingCode<'source>(&'source str);

impl<'source> CodingCode<'source> {
    /// Authored code token, including its dollar prefix.
    #[must_use]
    pub const fn as_str(self) -> &'source str {
        self.0
    }
}

/// One piece of a coding tier in written order.
///
/// Text can include selectors and spaces. Bullets, pictures and continuations
/// keep the same boundaries as on other bullet-aware tiers.
#[talkbank_derive::chat_model(construct("Coding_Tier", "cod_dependent_tier"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodingItem<'source> {
    /// Literal text between coding and inline items, including any separators.
    Text(&'source str),
    /// A nonempty token that starts with `$`.
    Code(CodingCode<'source>),
    /// A parsed media bullet.
    Bullet(&'source BulletContentBullet),
    /// Recovered bullet syntax without admitted numeric timing.
    UnparsedBullet(&'source crate::model::UnparsedBullet),
    /// An inline picture reference.
    Picture(&'source BulletContentPicture),
    /// A continued physical line.
    Continuation,
}

/// The coding view of a `%cod` body in written order.
///
/// Derived from the body on each call rather than stored beside it: the
/// tier owns only its bullet-aware text, so no second record of where the
/// codes are can drift from it, and parsing pays nothing for a view that
/// validation never reads. A code is a whitespace-delimited token of a text
/// run that starts with `$` and has more after it; everything else in the
/// run, separators included, is literal text.
pub(super) fn coding_items(body: &BulletContent) -> impl Iterator<Item = CodingItem<'_>> {
    let mut segments = body.segments.iter();
    // The unread rest of the text run being split, empty between runs.
    let mut text: &str = "";
    std::iter::from_fn(move || {
        loop {
            if !text.is_empty() {
                return Some(split_text_item(&mut text));
            }
            return Some(match segments.next()? {
                BulletContentSegment::Text(run) => {
                    text = run.as_str();
                    continue;
                }
                BulletContentSegment::Bullet(bullet) => CodingItem::Bullet(bullet),
                BulletContentSegment::UnparsedBullet(raw) => CodingItem::UnparsedBullet(raw),
                BulletContentSegment::Picture(picture) => CodingItem::Picture(picture),
                BulletContentSegment::Continuation => CodingItem::Continuation,
            });
        }
    })
}

/// Split the next item off the front of a nonempty text run: the code it
/// starts with, or else the literal text up to the next code or the run's
/// end. A code ends where its token does, so the separator after it begins
/// the next literal.
fn split_text_item<'s>(text: &mut &'s str) -> CodingItem<'s> {
    let mut literal = 0;
    for token_and_separator in text.split_inclusive(char::is_whitespace) {
        let token = token_and_separator.trim_end_matches(char::is_whitespace);
        if token.starts_with('$') && token.len() > 1 {
            if literal == 0 {
                let (code, rest) = text.split_at(token.len());
                *text = rest;
                return CodingItem::Code(CodingCode(code));
            }
            break;
        }
        literal += token_and_separator.len();
    }
    let (prior, rest) = text.split_at(literal);
    *text = rest;
    CodingItem::Text(prior)
}
