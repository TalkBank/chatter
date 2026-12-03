//! `Header` enum and related helpers for all recognized CHAT file headers.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Languages_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#ID_Header>
//!
//! This module is the canonical typed boundary between parsed header lines and
//! downstream validation/serialization logic. Keeping all known headers in one
//! enum makes it straightforward to preserve file-order roundtrips while still
//! handling unknown/legacy headers explicitly.

mod comment;
mod empty;
mod header;
mod impls;
mod kind;
mod options;
mod participant_list;

pub use comment::{CommentContent, CommentTextError};
pub use empty::{
    BlankContent, EmptyHeader, HeaderContent, HeaderText, MALFORMED_HEADER_CONTENT,
    WrittenSeparator,
};
pub use header::{ChatOptionFlags, Header, LanguageCodes, MalformedOptionList, ParticipantEntries};
pub(crate) use kind::HeaderPlace;
pub use kind::{
    FixedKind, GemKind, HeaderKind, HeaderPrefix, ParticipantGap, ParticipantSpacing, PlainKind,
    QualifiedKind, StructuredKind, TextKind,
};
pub use options::{CaOptionEffect, ChatOptionFlag, KnownChatOptionFlag};
pub use participant_list::ParticipantListGap;
