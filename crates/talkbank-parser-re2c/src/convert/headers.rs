//! Part of the AST→model conversion (see `mod.rs`); split out for file size.

use crate::source_text::SourceText;
use crate::token::Token;
use talkbank_model::model::*;

/// The model boundaries that can refuse a token's bullet-content payload.
/// Callers retain their complete original header or tier for either refusal.
#[derive(Debug)]
pub(crate) enum BulletContentRefusal {
    Text(talkbank_model::InvalidBulletText),
    Picture(talkbank_model::InvalidPictureFilename),
    /// Text right after a media bullet or picture begins with a tab. The
    /// whitespace after a bullet or picture is its delimiter, spaces only, as
    /// the Tree-sitter grammar reads it (a bullet owns its trailing spaces and
    /// a text segment cannot begin with whitespace); CLAN CHECK rejects the
    /// tab too (its error 132).
    TabAfterDelimiter,
}

impl std::fmt::Display for BulletContentRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(error) => std::fmt::Display::fmt(error, formatter),
            Self::Picture(error) => std::fmt::Display::fmt(error, formatter),
            Self::TabAfterDelimiter => {
                formatter.write_str("a tab right after a media bullet or picture; write a space")
            }
        }
    }
}

/// Whether text right after a media bullet or picture begins with a tab,
/// past any spaces (see [`BulletContentRefusal::TabAfterDelimiter`]). Read
/// over the lexer's tokens, so a bullet is the token the lexer made of it.
pub(crate) fn has_tab_after_delimiter(tokens: &[Token<'_>]) -> bool {
    // Only a text segment can begin with a tab: the lexer reads free text
    // after a bullet or picture as one, leading whitespace included.
    tokens.windows(2).any(|pair| {
        matches!(
            pair,
            [Token::MediaBullet { .. } | Token::InlinePic(_), text @ Token::TextSegment(_)]
                if text.text().trim_start_matches(' ').starts_with('\t')
        )
    })
}

/// Admit a sequence of content tokens as bullet content, preserving typed
/// continuations. A line break or media delimiter cannot become a successful
/// plain-text segment; its caller owns whole-header/tier recovery.
pub(crate) fn tokens_to_bullet_content(
    tokens: &[Token<'_>],
    source: SourceText<'_>,
) -> Result<BulletContent, BulletContentRefusal> {
    if has_tab_after_delimiter(tokens) {
        return Err(BulletContentRefusal::TabAfterDelimiter);
    }
    let mut segments = Vec::new();
    for tok in tokens {
        let segment = if matches!(tok, Token::Continuation(_)) {
            BulletContentSegment::continuation()
        } else if let Token::MediaBullet { bullet } = tok {
            match bullet.times().map(|times| times.pair()) {
                Some((0, 0)) | None => BulletContentSegment::UnparsedBullet(UnparsedBullet::new(
                    super::locate(source, bullet.text()),
                    bullet.text(),
                )),
                Some((start_ms, end_ms)) => BulletContentSegment::bullet(start_ms, end_ms),
            }
        } else if let Token::InlinePic(picture) = tok {
            BulletContentSegment::picture(picture.text()).map_err(BulletContentRefusal::Picture)?
        } else {
            // Plain header and tier text use the same lexical projection.
            BulletContentSegment::text(tok.text()).map_err(BulletContentRefusal::Text)?
        };
        segments.push(segment);
    }
    Ok(BulletContent::new(segments))
}
