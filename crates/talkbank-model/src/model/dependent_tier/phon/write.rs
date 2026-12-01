//! Phon tier rendering without fallible `Display` callbacks.

use super::{
    AlignmentPair, PhoalnTier, PhointGroup, PhointText, PhointTier, PhoneInterval, SylTier,
    WordAlignment,
};
use crate::generated::phon_tier_labels::PhonTierKind;
use crate::model::{ChatWriter, WriteChat};

fn separated<T: WriteChat, W: ChatWriter>(
    items: &[T],
    separator: &str,
    w: &mut W,
) -> Result<(), W::Error> {
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            w.write_str(separator)?;
        }
        item.write_chat(w)?;
    }
    Ok(())
}

impl<R: super::SyllabifiedRelation> SylTier<R> {
    /// Writes syllable content without an identity or tier prefix.
    pub fn write_content<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        separated(self.words.items(), " ", w)
    }
}

/// The whole line, its prefix read from the relation `R`.
impl<R: super::SyllabifiedRelation> WriteChat for SylTier<R> {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(R::KIND.prefix())?;
        w.write_str(":\t")?;
        self.write_content(w)
    }
}

impl WriteChat for AlignmentPair {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self.source() {
            Some(source) => w.write_str(source.as_str())?,
            None => w.write_str("∅")?,
        }
        w.write_char('↔')?;
        match self.target() {
            Some(target) => w.write_str(target.as_str()),
            None => w.write_str("∅"),
        }
    }
}

impl WriteChat for WordAlignment {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        separated(&self.pairs, ",", w)
    }
}

impl PhoalnTier {
    fn write_content<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        separated(self.words.items(), " ", w)
    }
}

impl WriteChat for PhoalnTier {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(PhonTierKind::Phoaln.prefix())?;
        w.write_str(":\t")?;
        self.write_content(w)
    }
}

impl WriteChat for PhoneInterval {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(self.phone.as_str())?;
        w.write_char(' ')?;
        self.bullet.write_chat(w)
    }
}

impl WriteChat for PhointGroup {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        separated(&self.phones, " ", w)
    }
}

impl PhointTier {
    fn write_content<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        // Groups are divided by the separator token, itself one token among
        // tokens: a space on each side of it. `PhointText` owns the token,
        // which is also what the parser splits on.
        for (index, group) in self.groups.items().iter().enumerate() {
            if index > 0 {
                w.write_char(' ')?;
                w.write_str(PhointText::GROUP_SEPARATOR)?;
                w.write_char(' ')?;
            }
            group.write_chat(w)?;
        }
        Ok(())
    }
}

impl WriteChat for PhointTier {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(PhonTierKind::Phoint.prefix())?;
        w.write_str(":\t")?;
        self.write_content(w)
    }
}

// Tier Display is content-only; enclosing identity selects syllable prefixes.
macro_rules! content_display {
    ($($ty:ty),+ $(,)?) => {$(
        impl std::fmt::Display for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.write_content(f)
            }
        }
    )+};
}
content_display!(
    SylTier<super::ModsylRelation>,
    SylTier<super::PhosylRelation>,
    PhoalnTier,
    PhointTier
);

macro_rules! chat_display {
    ($($ty:ty),+ $(,)?) => {$(
        impl std::fmt::Display for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.write_chat(f)
            }
        }
    )+};
}
chat_display!(AlignmentPair, WordAlignment, PhoneInterval, PhointGroup);
