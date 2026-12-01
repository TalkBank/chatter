//! Sink-specific failure for CHAT rendering, without fallible `Display` callbacks.

use std::convert::Infallible;

/// Destination for CHAT text. Only the destination can introduce a write error.
///
/// Renderers write text and characters directly; arbitrary `Display` formatting
/// is deliberately absent because it can fail independently of the destination.
/// Existing `std::fmt::Write` destinations are supported by the blanket adapter.
///
/// A generic renderer cannot introduce an independently fallible formatter:
///
/// ```compile_fail
/// use talkbank_model::model::ChatWriter;
/// fn render<W: ChatWriter>(sink: &mut W, value: &impl std::fmt::Display)
///     -> Result<(), W::Error>
/// {
///     write!(sink, "{value}")
/// }
/// ```
pub trait ChatWriter {
    /// Failure reported by this destination.
    type Error;

    /// Append a UTF-8 text fragment, or return the destination's error.
    fn write_str(&mut self, text: &str) -> Result<(), Self::Error>;

    /// Append one Unicode scalar value.
    fn write_char(&mut self, value: char) -> Result<(), Self::Error> {
        self.write_str(value.encode_utf8(&mut [0; 4]))
    }

    /// Write an unsigned decimal integer without allocation or `Display`.
    fn write_decimal(&mut self, mut value: u64) -> Result<(), Self::Error> {
        let mut digits = [0_u8; 20];
        let mut start = digits.len();
        loop {
            start -= 1;
            digits[start] = (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        for digit in &digits[start..] {
            self.write_char(char::from(b'0' + digit))?;
        }
        Ok(())
    }
}

impl<W: std::fmt::Write + ?Sized> ChatWriter for W {
    type Error = std::fmt::Error;

    fn write_str(&mut self, text: &str) -> Result<(), Self::Error> {
        std::fmt::Write::write_str(self, text)
    }

    fn write_char(&mut self, value: char) -> Result<(), Self::Error> {
        std::fmt::Write::write_char(self, value)
    }
}

/// An owned-string destination whose write error is uninhabited.
///
/// This deliberately does not implement `std::fmt::Write`: using that trait
/// would erase the evidence that these writes cannot return a formatting error.
#[talkbank_derive::chat_model(infrastructure)]
pub struct ChatString(String);

impl ChatString {
    /// Render a complete owned string. There is no discarded error or partial
    /// success path: the closure's error type has no values.
    pub fn render(render: impl FnOnce(&mut Self) -> Result<(), Infallible>) -> String {
        Self::render_with_capacity(0, render)
    }

    /// Render into an owned string with a byte-capacity estimate.
    pub fn render_with_capacity(
        capacity: usize,
        render: impl FnOnce(&mut Self) -> Result<(), Infallible>,
    ) -> String {
        let mut sink = Self(String::with_capacity(capacity));
        match render(&mut sink) {
            Ok(()) => sink.0,
            Err(impossible) => match impossible {},
        }
    }
}

impl ChatWriter for ChatString {
    type Error = Infallible;

    fn write_str(&mut self, text: &str) -> Result<(), Self::Error> {
        self.0.push_str(text);
        Ok(())
    }

    fn write_char(&mut self, value: char) -> Result<(), Self::Error> {
        self.0.push(value);
        Ok(())
    }
}

/// A destination that counts the UTF-8 bytes written to it and keeps none.
///
/// For a caller that needs the written length of a value (an editor mapping
/// a cursor offset onto the items of a tier) and not its text: measuring
/// through this sink allocates nothing, where rendering a `String` to take
/// its `len()` allocates one per item.
#[talkbank_derive::chat_model(infrastructure)]
pub struct ChatByteLen(usize);

impl ChatByteLen {
    /// The number of UTF-8 bytes `item` writes as CHAT text.
    pub fn of(item: &(impl crate::model::WriteChat + ?Sized)) -> usize {
        let mut sink = Self(0);
        match item.write_chat(&mut sink) {
            Ok(()) => sink.0,
            Err(impossible) => match impossible {},
        }
    }
}

impl ChatWriter for ChatByteLen {
    type Error = Infallible;

    fn write_str(&mut self, text: &str) -> Result<(), Self::Error> {
        self.0 += text.len();
        Ok(())
    }

    fn write_char(&mut self, value: char) -> Result<(), Self::Error> {
        self.0 += value.len_utf8();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{ChatByteLen, ChatString, ChatWriter};
    use crate::model::{MorStem, MorWord, PosCategory, WriteChat};

    /// Guards: Owned rendering preserves multibyte text and all decimal boundary digits.
    /// Kind: wire
    /// Not a type: Destination-associated errors preserve infallibility or the exact refusal type
    ///   through all model writes. Real Unicode characters and zero through u64-MAX decimal
    ///   conversion require correct emitted bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn owned_destination_preserves_unicode_and_decimal_extremes() {
        let values = [0, 9, 10, 99, 100, u64::from(u32::MAX), u64::MAX];
        for value in values {
            let rendered = ChatString::render(|sink| {
                sink.write_str("ɪ↔ɛ")?;
                sink.write_char('🦜')?;
                sink.write_decimal(value)
            });
            assert_eq!(rendered, format!("ɪ↔ɛ🦜{value}"));
        }
    }

    /// Guards: Allocation-free length measurement agrees with emitted UTF8 byte length.
    /// Kind: contract
    /// Not a type: Destination-associated errors preserve infallibility or the exact refusal type
    ///   through all model writes. The independent counting adapter must measure a morphology value
    ///   containing IPA and a four-byte character.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_counting_destination_measures_what_the_string_destination_holds()
    -> Result<(), Box<dyn std::error::Error>> {
        let word = MorWord::new(
            PosCategory::from(crate::pos_category!("n")),
            MorStem::new("ɪ↔ɛ🦜")?,
        );
        assert_eq!(ChatByteLen::of(&word), word.to_chat_string().len());
        Ok(())
    }

    #[derive(Debug, PartialEq)]
    struct Refused;

    struct RefusingSink;

    impl ChatWriter for RefusingSink {
        type Error = Refused;

        fn write_str(&mut self, _: &str) -> Result<(), Self::Error> {
            Err(Refused)
        }
    }

    /// Guards: Model serialization propagates a rejecting destination's exact error.
    /// Kind: contract
    /// Not a type: `ChatWriter` carries the destination error as an associated type through recursive
    ///   model serialization. The typed `RefusingSink` must actually refuse a write while the
    ///   owned-string route emits n-pipe-dog.
    /// State: A pure typed `RefusingSink` supplies the write effect and its Refused outcome. No real
    ///   IO resource is required.
    /// Concurrency: Each invocation owns its zero-sized sink and owned string. No shared mutable
    ///   state is used.
    #[test]
    fn model_preserves_the_destinations_error_type() -> Result<(), Box<dyn std::error::Error>> {
        let word = MorWord::new(
            PosCategory::from(crate::pos_category!("n")),
            MorStem::new("dog")?,
        );
        assert_eq!(word.write_chat(&mut RefusingSink), Err(Refused));
        assert_eq!(word.to_chat_string(), "n|dog");
        Ok(())
    }
}
