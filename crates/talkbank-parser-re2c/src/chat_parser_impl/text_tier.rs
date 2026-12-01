//! Source admission and rebasing for typed re2c text-tier APIs.

use crate::source_text::SourceText;
use talkbank_model::model::{
    ActTier, AddTier, BulletContent, CodTier, ComTier, ExpTier, GpxTier, IntTier, SitTier, SpaTier,
};
use talkbank_model::{ErrorSink, FragmentSource, Location, ParseOutcome, SpanShift};

/// A model tier selects the grammar for its own fragment body.
pub(super) trait TextTierFragment: SpanShift + Sized {
    fn from_content(location: Location, content: BulletContent) -> Self;

    fn parse_content(input: &str, errors: &impl ErrorSink) -> ParseOutcome<BulletContent> {
        crate::parser::parse_text_tier_with_errors(input, errors)
    }
}

macro_rules! text_tier_fragments {
    ($($tier:ty),+ $(,)?) => {
        $(
            impl TextTierFragment for $tier {
                fn from_content(location: Location, content: BulletContent) -> Self {
                    Self::new(location, content)
                }
            }
        )+
    };
}

text_tier_fragments!(
    ActTier, AddTier, CodTier, ExpTier, GpxTier, IntTier, SitTier, SpaTier
);

impl TextTierFragment for ComTier {
    fn from_content(location: Location, content: BulletContent) -> Self {
        Self::new(location, content)
    }

    // Comments use their own lexer condition so picture nodes survive.
    fn parse_content(input: &str, errors: &impl ErrorSink) -> ParseOutcome<BulletContent> {
        crate::parser::parse_com_tier_with_errors(input, errors)
    }
}

pub(super) fn parse<T: TextTierFragment>(
    input: &str,
    offset: usize,
    errors: &impl ErrorSink,
) -> ParseOutcome<T> {
    FragmentSource::admit(input, offset, errors).and_then(|source| {
        let input = source.input();
        let diagnostics = source.error_sink(errors);
        T::parse_content(input, &diagnostics).and_then(|content| {
            let location = Location::Located(SourceText::new(input).whole());
            source.rebase_reporting(T::from_content(location, content), errors)
        })
    })
}
