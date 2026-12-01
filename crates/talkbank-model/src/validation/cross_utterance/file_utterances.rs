//! The complete utterance sequence borrowed from the file under validation.

use crate::model::{ChatFile, Utterance};

/// The cross-utterance passes share the file's immutable order. The view
/// can walk either direction without collecting a second sequence of pointers.
pub(crate) struct FileUtterances<'a>(&'a ChatFile);

impl<'a> FileUtterances<'a> {
    pub(super) const fn of(file: &'a ChatFile) -> Self {
        Self(file)
    }

    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = &'a Utterance> + '_ {
        self.0.utterances()
    }
}
