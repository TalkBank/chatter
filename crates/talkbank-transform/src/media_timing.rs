//! Reconcile an edit's timing evidence with its `@Media` declaration.
//!
//! A timing-producing transform edits a transcript and ends in one of two
//! explicit states: the document still has no timing, or it has timing and
//! exactly one usable, linked media declaration. The timed state is the only
//! route that removes `unlinked`, so callers cannot serialize fresh timings
//! while forgetting the header transition.
//!
//! # Why the transition consumes the edit
//!
//! The document a timing transform hands over cannot be validated first:
//! fresh timing beside a declaration that still says `unlinked` is exactly
//! the contradiction this transition exists to remove. So its input is the
//! edit in progress, a [`ChatFileEdit`], which only an admitted owner opens
//! (`into_editable()` or `edit_copy()` on a parse, a valid transcript or a
//! pending-timing snapshot). A recovered parse cannot open one, and a raw
//! model reaches one only by validating first. That does not make an edit
//! recovery-free: it lends `&mut ChatFile` (`DerefMut`, `document_mut()`),
//! so a mutation can leave a line that did not parse, and an edit reopened
//! from a refused one already holds such a line. The edit's admission
//! refuses it at run time, which is why this transition can fail with
//! [`MediaTimingError::UnreadableContent`].
//!
//! The transition completes the edit itself: it decides the state, rewrites
//! the declaration when timing exists, and passes the result through the
//! edit's own admission ([`ChatFileEdit::admit`]). Each state therefore holds
//! the completed edit that construction validation consumes next, and reaches
//! the writer only through [`MediaTimingState::validate`].

use talkbank_model::model::{
    ChatFile, KnownMediaStatus, KnownMediaType, MediaHeader, MediaStatus, MediaType,
    TranscriptName, WorTimingEvidence,
};
use talkbank_model::validation::{ValidChatFile, ValidationFailure};
use talkbank_model::{
    ChatFileEdit, EditedChatFile, ErrorFreeChatFile, ErrorSink, RecoveredContent, RuleSelection,
};

/// The completed edit each reconciled state owns: recovery-free structure
/// awaiting construction validation.
type CompletedEdit = ErrorFreeChatFile<EditedChatFile>;

/// A document proved to contain no main-tier or `%wor` timing bullets.
#[derive(Debug)]
pub struct UntimedChatFile(CompletedEdit);

impl UntimedChatFile {
    /// Borrow the proved untimed document.
    pub fn as_chat_file(&self) -> &ChatFile {
        self.0.document()
    }
}

/// A timed document whose sole media declaration is usable and linked.
#[derive(Debug)]
pub struct LinkedMediaChatFile(CompletedEdit);

impl LinkedMediaChatFile {
    /// Borrow the proved timed, media-linked document.
    pub fn as_chat_file(&self) -> &ChatFile {
        self.0.document()
    }
}

/// The two document states that can leave timing reconciliation.
#[derive(Debug)]
pub enum MediaTimingState {
    /// The transform produced no timing evidence, so the media declaration is
    /// preserved exactly as received.
    Untimed(UntimedChatFile),
    /// Timing exists and the media declaration now records linkage.
    Timed(LinkedMediaChatFile),
}

impl MediaTimingState {
    /// Borrow the reconciled document without erasing which state owns it.
    pub fn as_chat_file(&self) -> &ChatFile {
        match self {
            Self::Untimed(file) => file.as_chat_file(),
            Self::Timed(file) => file.as_chat_file(),
        }
    }

    /// Validate the reconciled document under `rules` and `name`: the only
    /// route from either state to a transcript that may be written.
    ///
    /// The state holds a completed edit, so this is the edit's own
    /// construction validation: recovery was refused once, when the
    /// transition completed the edit, and is not looked for again.
    ///
    /// # Errors
    /// The reconciled model failed validation; nothing may be written.
    pub fn validate(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<ValidChatFile, ValidationFailure> {
        let completed = match self {
            Self::Untimed(UntimedChatFile(completed))
            | Self::Timed(LinkedMediaChatFile(completed)) => completed,
        };
        completed.validate(rules, errors, name)
    }
}

/// Why a timed document's `@Media` declaration cannot be linked: the
/// declaration refusals of [`reconcile_media_timing`], shared with the
/// structural merge's `MergeDraft::settle_media`, which links a draft's
/// declaration by the same rule.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MediaLinkError {
    /// Timing bullets have no media timeline to index.
    #[error("timed CHAT has no @Media declaration")]
    MissingMedia,
    /// More than one declaration makes the target timeline ambiguous.
    #[error("timed CHAT has {count} @Media declarations; expected exactly one")]
    MultipleMedia {
        /// Number of media headers found.
        count: usize,
    },
    /// The media type itself says no usable recording exists.
    #[error("timed CHAT declares unusable media type {media_type:?}")]
    UnusableMediaType {
        /// Typed media declaration that cannot name a usable timeline.
        media_type: MediaType,
    },
    /// A status other than `unlinked` contradicts successful timing.
    #[error("timed CHAT declares incompatible media status {status:?}")]
    IncompatibleMediaStatus {
        /// Typed status that contradicts successful timing.
        status: MediaStatus,
    },
}

/// Each declaration refusal is the reconciliation refusal of the same name.
/// Total: every variant has one, and none skips an invariant.
impl From<MediaLinkError> for MediaTimingError {
    fn from(error: MediaLinkError) -> Self {
        match error {
            MediaLinkError::MissingMedia => Self::MissingMedia,
            MediaLinkError::MultipleMedia { count } => Self::MultipleMedia { count },
            MediaLinkError::UnusableMediaType { media_type } => {
                Self::UnusableMediaType { media_type }
            }
            MediaLinkError::IncompatibleMediaStatus { status } => {
                Self::IncompatibleMediaStatus { status }
            }
        }
    }
}

/// Why an edit could not leave timing reconciliation. The refused candidate
/// is not retained: a refusal means the transform's result is not written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MediaTimingError {
    /// Timing bullets have no media timeline to index.
    #[error("timed CHAT has no @Media declaration")]
    MissingMedia,
    /// More than one declaration makes the target timeline ambiguous.
    #[error("timed CHAT has {count} @Media declarations; expected exactly one")]
    MultipleMedia {
        /// Number of media headers found.
        count: usize,
    },
    /// The media type itself says no usable recording exists.
    #[error("timed CHAT declares unusable media type {media_type:?}")]
    UnusableMediaType {
        /// Typed media declaration that cannot name a usable timeline.
        media_type: MediaType,
    },
    /// A status other than `unlinked` contradicts successful timing.
    #[error("timed CHAT declares incompatible media status {status:?}")]
    IncompatibleMediaStatus {
        /// Typed status that contradicts successful timing.
        status: MediaStatus,
    },
    /// The edit left a line that did not parse, so it cannot be completed.
    #[error("the edited CHAT holds content that did not parse: {0}")]
    UnreadableContent(RecoveredContent),
}

/// Consume a timing transform's edit, reconcile its media/timing state and
/// complete the edit.
///
/// An untimed document keeps its declaration exactly as received. A timed
/// document must have exactly one audio or video declaration. Its `unlinked`
/// status is consumed by this transition; an already-linked declaration
/// remains linked, while contradictory statuses are refused with a typed
/// error.
///
/// # Errors
/// [`MediaTimingError`] when a timed document's declaration cannot be linked,
/// or when the edit left a line that did not parse.
pub fn reconcile_media_timing(
    mut edit: ChatFileEdit,
) -> Result<MediaTimingState, MediaTimingError> {
    if !has_timing_evidence(edit.document()) {
        return complete(edit)
            .map(|completed| MediaTimingState::Untimed(UntimedChatFile(completed)));
    }
    link_sole_declaration(edit.document_mut()).map_err(MediaTimingError::from)?;
    complete(edit).map(|completed| MediaTimingState::Timed(LinkedMediaChatFile(completed)))
}

/// The edit's own admission, the one place this transition refuses recovery.
fn complete(edit: ChatFileEdit) -> Result<CompletedEdit, MediaTimingError> {
    edit.admit()
        .map_err(|refused| MediaTimingError::UnreadableContent(refused.recovered().clone()))
}

/// The linkage a usable `@Media` declaration states: no status (linked) or
/// `unlinked`. The other statuses state no linkage a timed document can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaLinkage {
    /// No status: the transcript is linked to the media.
    Linked,
    /// `unlinked`: the media exists but the transcript is not linked to it.
    Unlinked,
}

/// Make a timed document's one usable `@Media` declaration linked: an
/// `unlinked` status is removed, a linked one stays, and every other state
/// is refused. Returns the linkage the declaration stated before.
pub(crate) fn link_sole_declaration(file: &mut ChatFile) -> Result<MediaLinkage, MediaLinkError> {
    // Retain the actual exclusive borrow while establishing uniqueness: a
    // separate count must not stand in for the declaration it purportedly proves.
    let media = sole_declaration(file.media_headers_mut())?;
    let before = stated_linkage(media)?;
    media.status = None;
    Ok(before)
}

/// The linkage an untimed document's one usable `@Media` declaration
/// states, by the rule [`link_sole_declaration`] applies, without changing
/// it: exactly one audio or video declaration, linked or `unlinked`.
pub(crate) fn sole_declaration_linkage(file: &ChatFile) -> Result<MediaLinkage, MediaLinkError> {
    let media = sole_declaration(file.media_headers())?;
    stated_linkage(media)
}

/// The one usable declaration among a document's `@Media` declarations:
/// exactly one, of a media type that names a timeline. Shared by linking
/// and reading, so both hold one rule.
fn sole_declaration<Media: std::ops::Deref<Target = MediaHeader>>(
    mut declarations: impl Iterator<Item = Media>,
) -> Result<Media, MediaLinkError> {
    let Some(media) = declarations.next() else {
        return Err(MediaLinkError::MissingMedia);
    };
    let additional = declarations.count();
    if additional != 0 {
        return Err(MediaLinkError::MultipleMedia {
            count: additional + 1,
        });
    }
    match &media.media_type {
        MediaType::Known(KnownMediaType::Audio) | MediaType::Known(KnownMediaType::Video) => {
            Ok(media)
        }
        MediaType::Unsupported(_) => Err(MediaLinkError::UnusableMediaType {
            media_type: media.media_type.clone(),
        }),
    }
}

/// The linkage a usable declaration states: no status (linked) or
/// `unlinked`. Every other status states no linkage and is refused.
fn stated_linkage(media: &MediaHeader) -> Result<MediaLinkage, MediaLinkError> {
    match media.status.as_ref() {
        None => Ok(MediaLinkage::Linked),
        Some(MediaStatus::Known(KnownMediaStatus::Unlinked)) => Ok(MediaLinkage::Unlinked),
        Some(
            status @ (MediaStatus::Known(KnownMediaStatus::Missing)
            | MediaStatus::Known(KnownMediaStatus::Notrans)
            | MediaStatus::Unsupported(_)),
        ) => Err(MediaLinkError::IncompatibleMediaStatus {
            status: status.clone(),
        }),
    }
}

fn has_timing_evidence(file: &ChatFile) -> bool {
    use std::ops::ControlFlow;
    use talkbank_model::alignment::helpers::{ContentItem, try_walk_content};

    file.utterances().any(|utterance| {
        let content = &utterance.main.content;
        content.bullet.is_some()
            || try_walk_content(&content.content, None, &mut |item| {
                if let ContentItem::InternalBullet(_) = item {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            })
            .is_break()
            || utterance.wor_tier().is_some_and(|tier| {
                matches!(tier.timing_evidence(), WorTimingEvidence::Recorded(_))
            })
    })
}
