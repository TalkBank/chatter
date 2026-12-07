//! Typed code wrappers used by CHAT header payloads.
//!
//! These types provide domain-specific wrappers around frequently reused tokens
//! (`SpeakerCode`, `LanguageCode`, participant roles/names, and related header
//! string fields) so parser/validator code does not pass raw strings around.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Languages_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#ID_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Date_Header>

// Submodules
mod age;
mod date;
mod header_strings;
mod id_language_list;
pub(crate) mod iso639;
mod language;
mod multiple_languages;
mod page_number;
mod participant;
mod participant_role;
mod relabel;
mod ses;
mod speaker;
pub(crate) mod time_values;

// Re-export all public types
pub use age::{AgeComponents, AgeDayPart, AgeMonthPart, AgePrecision, AgeProblem, AgeValue};
pub use date::{
    ChatDate, ChatYear, CheckedChatDate, DateDigitProblem, DateRefusal, DayOfMonth, DayProblem,
    InvalidChatDate, Month, MonthProblem,
};
pub use header_strings::*;
pub use id_language_list::{EmptyItemList, IdLanguageItem, IdLanguageItems, IdLanguages};
pub use language::{LanguageCode, LanguageCodeError, RegisteredLanguageCode};
pub use multiple_languages::{MultipleLanguageCodes, TooFewLanguageCodes};
pub use page_number::{InvalidPageNumber, PageNumber};
pub use participant::{
    NotOneParticipantWord, ParticipantDetails, ParticipantEntry, ParticipantName,
    ParticipantOverflow, ParticipantWord, ParticipantWords, TooFewForOverflow,
};
pub use participant_role::{ParticipantRole, StandardRole};
pub(crate) use relabel::{MergeAction, RelabelOutcome};
pub use relabel::{Relabel, SameCode};
pub use ses::{Ethnicity, SesCode, SesValue};
pub use speaker::SpeakerCode;
pub(crate) use time_values::{InvalidTimeDuration, InvalidTimeStart};
pub use time_values::{TimeDurationValue, TimeSegment, TimeStartValue, TimeValue};
