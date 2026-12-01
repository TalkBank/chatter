//! Source-order association: an untimed word can receive exactly one bullet.
use crate::parser::tree_parsing::main_tier::word::UntimedWord;
use talkbank_model::model::dependent_tier::wor::{WorItem, WorSeparator};
use talkbank_model::{Bullet, Location};

/// Completed items are never searched or mutated. The pending word is consumed
/// before timing is attached, so a later bullet cannot replace earlier timing.
pub(super) struct WorLowering {
    items: Vec<WorItem>,
    pending: Option<UntimedWord>,
}

/// The owner retains raw source instead of a partial tier. Diagnostics precede
/// rejection; this marker does not describe a producer or grammar failure.
pub(super) struct WorItemRejected;

impl WorLowering {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            items: Vec::with_capacity(capacity),
            pending: None,
        }
    }
    pub(super) fn push_word(mut self, word: UntimedWord) -> Self {
        self.flush();
        self.pending = Some(word);
        self
    }
    pub(super) fn push_separator(mut self, marker: WorSeparator, location: Location) -> Self {
        self.flush();
        self.items.push(WorItem::Separator { marker, location });
        self
    }
    pub(super) fn attach(mut self, bullet: Bullet) -> Result<Self, WorItemRejected> {
        let word = self.pending.take().ok_or(WorItemRejected)?;
        self.items
            .push(WorItem::from_word(word.with_bullet(bullet)));
        Ok(self)
    }
    fn flush(&mut self) {
        if let Some(word) = self.pending.take() {
            self.items.push(WorItem::from_word(word.into_word()));
        }
    }
    pub(super) fn finish(mut self) -> Vec<WorItem> {
        self.flush();
        self.items
    }
}
