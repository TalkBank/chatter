//! Canonical domain model for CHAT format
//!
//! This module defines the data structures representing parsed CHAT transcripts.
//!
//! # Module Organization
//!
//! - `file/` - Document-level structures (`ChatFile`, Line, Utterance)
//! - `header/` - @ header lines (Header, `IDHeader`, `MediaHeader`)
//! - `content/` - Main tier content (Word, Pause, Event, Action, etc.)
//! - `annotation/` - Square bracket annotations `[*]`, `[: word]`, etc.
//! - `dependent_tier/` - % dependent tiers (MOR, GRA, PHO, etc.)
//!
//! CHAT references:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//!
//! # Design Principles
//!
//! - **Type-safe**: Use enums and structs to encode CHAT semantics
//! - **Pure data**: Model contains only data, validation is separate
//! - **Serializable**: All types are JSON-serializable via serde
//! - **Composable**: Granular types that can be parsed independently
//!
//! # Data Contract Rules
//!
//! - Avoid dummy/sentinel values in data structures; unknown states should be explicit in types
//! - Prefer explicit domain enums over `Option` when `None` would carry ambiguous meaning
//! - Use explicit state enums for runtime metadata (e.g., `Uncomputed` vs `Computed`)
//! - Keep parse provenance with the model and completed language analysis in immutable borrowed owners
//! - Any new field added for parser recovery must have clear semantics and tests

// Core trait for CHAT serialization
mod chat_writer;
pub use chat_writer::{ChatByteLen, ChatString, ChatWriter};

mod write_chat;
pub use write_chat::WriteChat;

// Semantic equality trait for roundtrip testing
mod semantic_eq;
pub use semantic_eq::SemanticEq;
mod semantic_diff;
pub use semantic_diff::{
    DEFAULT_MAX_DIFFS, PathSegment, SemanticDiff, SemanticDiffContext, SemanticDiffKind,
    SemanticDiffReport, SemanticDifference, SemanticPath,
};
mod validation_tag;
pub use validation_tag::{ValidationTag, ValidationTagged};

// Shared macros used across model modules
mod macros;

// Organized submodules
pub mod annotation;
pub mod content;
pub mod dependent_tier;
pub mod file;
pub mod header;
pub mod overlaps;
// Standalone modules
mod alignment_set;
mod ascii_lowercase;
mod intern;
mod language_metadata;
mod line_break;
mod non_empty_string;
mod non_empty_vec;
pub mod participant;
mod provenance;
pub(crate) mod required_field;
mod tier_whitespace;
mod time;
pub(crate) mod unsupported_spelling;

pub use ascii_lowercase::{AsciiLowercase, AsciiLowercaseText};
pub use line_break::canonical_line_breaks;
// Re-export RecoveryText
pub use non_empty_string::{EmptyText, NonEmptyLiteral, NonEmptyStr, NonEmptyString, RecoveryText};
pub use non_empty_vec::{EmptyCollection, NonEmptyVec};
pub use tier_whitespace::TierWhitespace;
pub use time::{MediaTiming, NonPositiveTiming, WrittenTiming};
pub use unsupported_spelling::{KnownVocabulary, NotInVocabulary, UnsupportedSpelling};

// Re-export provenance types
pub use provenance::{
    AsrWordsJson, LanguageId, Morphosyntax, NlpResponse, NlpResponseJson, NlpTokens, Provenance,
    RawChatText, TierDomainMarker, TokenizedWords, TranscriptJson,
};

// Re-export interning functions
pub use intern::{pos_interner, speaker_interner, stem_interner};

// Re-export file types
pub use file::{
    BulletSlot, ChatFile, ChatFileLines, ChatFileRef, DeclaredLanguage, DeclaredLanguages,
    DeclaredLanguagesRef, DeclaredRole, DependentLowering, DocumentLanguages, FileRecordLine,
    FileRecovery, FileStem, FileStemError, HeaderLine, HeaderRecovery, InForceLanguage,
    LanguageDeclarationError, LanguageSwitchRewrite, LenientChatFile, Line, LineStart,
    LoweredTiers, OpeningHeader, OwnedFileStem, OwnedTranscriptName, ParseHealth, ParseHealthState,
    ParseHealthTier, PromotedLanguages, Promotion, ReadChatFile, ReadOnlyChatFile,
    RecordedTranscriptTiming, RecoveredParse, RecoveryFault, RecoveryRecord, RelabelPlan,
    RelabelledHeaders, ResolvedUtteranceLanguages, SelectedMedia, SelectedMediaBullet,
    SelectedMediaTiming, ShortcutImpact, SwitchLanguage, TranscriptName, TranscriptTimingEvidence,
    UnheldRecovery, UnplaceableHeader, UnreadableBytes, UnreadableLine, UnvalidatedChatText,
    Utterance, UtteranceDeclarationImpact, UtteranceLanguage, UtteranceTiers, WordLanguageMark,
    select_media_bullet,
};
pub(crate) use file::{TierRecord, UnheldRegions};

// Re-export participant type
pub use participant::{
    DeclaredSpeaker, Participant, ParticipantDeclarationError, ParticipantRoster, ParticipantView,
    SpeakerMembership,
};

// Re-export header types
pub use header::{
    ActivitiesDescription,
    ActivityType,
    AgeComponents,
    AgeDayPart,
    AgeMonthPart,
    AgePrecision,
    AgeProblem,
    AgeValue,
    BackgroundDescription,
    BirthplaceDescription,
    BlankContent,
    CaOptionEffect,
    ChatDate,
    ChatOptionFlag,
    ChatOptionFlags,
    ChatYear,
    CheckedChatDate,
    ColorWordList,
    CommentContent,
    CommentTextError,
    CorpusName,
    CustomIdField,
    DayOfMonth,
    DesignType,
    EducationDescription,
    EmptyHeader,
    EmptyItemList,
    Ethnicity,
    FixedKind,
    FontSpec,
    GemBegin,
    GemEndFailure,
    GemEvent,
    GemKind,
    GemLabel,
    GemPair,
    GemState,
    GroupName,
    GroupType,
    Header,
    HeaderContent,
    HeaderKind,
    HeaderPrefix,
    HeaderText,
    IDHeader,
    IdFieldValue,
    IdFieldsRead,
    IdLanguageItem,
    IdLanguageItems,
    IdLanguages,
    InvalidPageNumber,
    InvalidTypesField,
    KnownChatOptionFlag,
    KnownMediaStatus,
    KnownMediaType,
    KnownNumber,
    KnownRecordingQuality,
    KnownTranscription,
    LanguageCode,
    LanguageCodeError,
    LanguageCodes,
    LanguageHeaderFailure,
    LanguageName,
    LocationDescription,
    MALFORMED_HEADER_CONTENT,
    MalformedOptionList,
    MediaFilename,
    MediaFilenameError,
    MediaFilenameProblem,
    MediaHeader,
    MediaStatus,
    MediaType,
    Month,
    MultipleLanguageCodes,
    NotOneParticipantWord,
    Number,
    PageNumber,
    ParticipantDetails,
    ParticipantEntries,
    ParticipantEntry,
    ParticipantGap,
    ParticipantListGap,
    ParticipantName,
    ParticipantOverflow,
    ParticipantRole,
    ParticipantSpacing,
    ParticipantWord,
    ParticipantWords,
    PidValue,
    PlainKind,
    QualifiedKind,
    RecordingQuality,
    RegisteredLanguageCode,
    Relabel,
    RequiredIdField,
    RoomLayoutDescription,
    SameCode,
    SesCode,
    SesValue,
    Sex,
    SituationDescription,
    SpeakerCode,
    StandardRole,
    StructuredKind,
    TDescription,
    TapeLocationDescription,
    TextKind,
    TimeDurationValue,
    TimeSegment,
    TimeStartValue,
    TimeValue,
    TooFewForOverflow,
    TooFewLanguageCodes,
    TranscriberName,
    Transcription,
    // @Types header components
    TypesHeader,
    UnclosedGem,
    UnparsedIDHeader,
    UnparsedLanguageHeader,
    UnparsedParticipantHeader,
    VideoSpec,
    WarningText,
    WindowGeometry,
    WrittenIdField,
    WrittenSeparator,
};

// Re-export content types
// Crate-internal: see `content::structure` for why this is not public API.
pub use content::{
    Action,
    AdjacentRunLeaves,
    AuthoredWordRole,
    BeyondProjectionSpelling,
    BracketedContent,
    BracketedItem,
    BracketedItems,
    Bullet,
    BulletSource,
    BulletState,
    CADelimiter,
    CADelimiterType,
    CAElement,
    CAElementType,
    CaOmissionNotOneSpan,
    ConflictingWordSuffixes,
    CountingPolicy,
    Event,
    EventType,
    FormLabel,
    FormMarkerPayload,
    FormType,
    Freecode,
    GlueFreeContents,
    Group,
    IndexDigitAfterPoint,
    InvalidEventType,
    InvalidFormLabel,
    InvalidOverlapIndex,
    InvalidScopedLabel,
    InvalidTimedPauseSpelling,
    InvalidWordPosTag,
    LanguagePrecode,
    LanguageSlot,
    LanguageSlotRefusal,
    LeadingText,
    LeafRun,
    LexicalKey,
    LexicalSpelling,
    Linker,
    LinkerKind,
    LongFeatureBegin,
    LongFeatureEnd,
    // Labels and markers
    LongFeatureLabel,
    // Main tier structure
    MainTier,
    MainTierBullet,
    MainTierLocations,
    NoLexicalKey,
    NonvocalBegin,
    NonvocalEnd,
    NonvocalLabel,
    NonvocalSimple,
    OmissionKind,
    OrphanAnnotation,
    OtherSpokenEvent,
    OverlapIndex,
    OverlapPoint,
    OverlapPointKind,
    OverlapSpelling,
    // Content items
    ParsedPauseDuration,
    Pause,
    PauseDuration,
    PauseLength,
    PauseLengthBeyondProjection,
    PauseTimedDuration,
    PhoGroup,
    Postcode,
    PrecodeReexpression,
    PrefixCategory,
    Quotation,
    RecoveredWordRole,
    ReplacementCounting,
    Retrace,
    RetraceContent,
    RetraceCounting,
    RetraceKind,
    SaidWord,
    Separator,
    ShorteningItem,
    ShorteningMarker,
    SinGroup,
    SpokenItem,
    SpokenReading,
    SpokenWords,
    TerminatedEnding,
    Terminator,
    TerminatorSpacing,
    TierContent,
    TierContentItems,
    TierEnding,
    TimedPause,
    UnderlineMarker,
    UnparsedBullet,
    UnreadableContent,
    UnreadableLastLine,
    UnreadableStretch,
    UnspannedSwitchTarget,
    UntranscribedStatus,
    UntranscribedStretch,
    UtteranceContent,
    UtteranceLanguageWrite,
    VocalizationKind,
    // Word types
    Word,
    WordCategory,
    WordCliticBoundary,
    WordCompoundMarker,
    WordContent,
    WordContents,
    WordInclusion,
    WordLanguageMarker,
    WordLengthening,
    WordLinkageMarker,
    WordMaterial,
    WordPhonetic,
    WordPosTag,
    WordRecoveryKind,
    WordShortening,
    WordStressMarker,
    WordStressMarkerType,
    WordSuffix,
    WordSyllablePause,
    WordText,
    WordTextLiteral,
    WordTextRefusal,
    WrittenWordRefusal,
    is_overlap_index_digit,
};
pub use content::{
    AngleAnnotations, AngleRef, ContainerMut, ContentNesting, ContentStructure, Descend, GroupKind,
    GroupMut, GroupRef, LeafContent, LeafRef, QuotationRef, RetraceRef, WordRef,
};
pub use content::{
    EmptyWordPart, Join, Linkage, PartIndex, PartMaterial, WordComposition, WordPart, WordParts,
    WordPartsRefusal,
};

// Re-export annotation types
// `AnnotatedContentAnnotations` rides with `Annotated` deliberately: it is the
// argument type of the public `Annotated::new`, so a caller who can name the
// wrapper must be able to name the proof its constructor demands. It was
// omitted when the non-empty invariant landed, which left the only route to a
// legal `Annotated` running through a module path nothing else here uses.
pub use annotation::{
    Annotated, AnnotatedContentAnnotations, CodeSwitchSpan, ContentAnnotation,
    InvalidOverlapMarkerIndex, NoScopedAnnotations, OverlapMarkerIndex, ReplacedWord, Replacement,
    ScopedAlternative, ScopedError, ScopedExplanation, ScopedOverlapFollows, ScopedOverlapPrecedes,
    ScopedParalinguistic, ScopedPercentComment, ScopedText, ScopedTextRefusal, ScopedUnknown,
};

// Re-export dependent tier types
pub use dependent_tier::{
    // ACT/COD
    ActTier,
    // Text tiers
    AddTier,
    // Bullet content
    BulletContent,
    BulletContentBullet,
    BulletContentPicture,
    BulletContentSegment,
    BulletContentText,
    BulletTextLiteral,
    BulletTextSlice,
    CodTier,
    CodingCode,
    CodingItem,
    ComTier,
    // Dependent tier enum
    DependentTier,
    // Dependent-tier line wrapper (tier + separator)
    DependentTierEntry,
    DependentTierKey,
    ExpTier,
    FlatFeature,
    FlatFeatureRefusal,
    // %flo read as the utterance it rewrites
    FlowReading,
    FreeTextBody,
    GpxTier,
    GraFieldRejection,
    GraLowering,
    GraNumberFields,
    GraTier,
    GraTierType,
    // GRA
    GrammaticalRelation,
    GrammaticalRelationType,
    IntTier,
    InvalidBulletText,
    InvalidGrammaticalRelationType,
    InvalidPictureFilename,
    InvalidUserDefinedDependentTierLabel,
    KeyedFeature,
    KeyedFeatureRefusal,
    LexedMorRefusal,
    // MOR
    Mor,
    MorAnalysis,
    MorChunk,
    MorChunkKind,
    MorChunkPosition,
    MorFeature,
    MorFeatureRef,
    MorFeatureRefusal,
    MorFeatures,
    MorFeaturesRefusal,
    MorStem,
    MorStemRefusal,
    MorTier,
    MorTierType,
    MorWord,
    PhoItem,
    PhoTier,
    PhoTierType,
    // PHO
    PhoWord,
    PhoWordError,
    PhoWordForbidden,
    // Public fallible-parse error types (every public constructor's
    // error type must be nameable downstream; see BUG-3 2026-07-08)
    PhoalnParseError,
    PhointParseError,
    PictureFilename,
    PosCategory,
    PosCategoryLiteral,
    PosCategoryRefusal,
    PosHead,
    PosSubcategory,
    RecordedWorTiming,
    // SIN
    SinGroupGestures,
    SinItem,
    SinTier,
    SinToken,
    SitTier,
    SpaTier,
    TextTier,
    UnparsedStructuredTier,
    UnparsedTier,
    UnparsedTierError,
    UnreadableTextTier,
    UnsupportedDependentTier,
    UserDefinedDependentTier,
    UserDefinedDependentTierLabel,
    WorTier,
    WorTimingEvidence,
    admit_lexed,
    unlexed_mor_item,
    unterminated_mor_body,
};

// Re-export alignment metadata
pub use alignment_set::{AlignmentSet, AlignmentUnit, AlignmentUnitSequence, AlignmentUnits};

// Re-export language metadata
pub use language_metadata::{
    LanguageMetadata,
    LanguageSource,
    WordLanguageInfo,
    WordLanguageInfos,
    // `WordLanguages` is the type of a public field
    // (`WordLanguageInfo::languages`), so it was public by leak and unnameable;
    // a parse-backed test comparing that field needs the name.
    WordLanguages,
};

pub(crate) use file::{
    AlignedUtterances, DocumentEnd, PhoalnSlots, PhoalnWordBinding, PhonBindingTrust,
    PrecodeEffect, RecoveredPhonTier, RecoveredTier, SourceSlotCount, UtteranceBaseline,
    UtteranceCoverage, align_for_admission, recovered_tiers_warning,
};

#[cfg(test)]
mod tests {
    use super::*;
    /// Existing model enums with `Unsupported` get `Warning` tag via derive.
    /// Guards: Real header models distinguish known values from unsupported recovery values.
    /// Kind: policy
    /// Not a type: Actual model enums retain unsupported input as explicit variants with generated
    ///   health tags. Recording quality media type and number parse routes must feed their current
    ///   observable health policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_existing_enums_validation_tagged() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            RecordingQuality::try_new("1")
                .map_err(|error| format!("nonblank: {error:?}"))?
                .validation_tag(),
            ValidationTag::Clean
        );
        assert!(
            RecordingQuality::try_new("unknown")
                .map_err(|error| format!("nonblank: {error:?}"))?
                .has_validation_issue()
        );
        assert_eq!(
            MediaType::try_new("audio")
                .map_err(|error| format!("nonblank: {error:?}"))?
                .validation_tag(),
            ValidationTag::Clean
        );
        assert!(
            MediaType::try_new("unknown")
                .map_err(|error| format!("nonblank: {error:?}"))?
                .has_validation_issue()
        );
        assert_eq!(
            Number::try_new("1")
                .map_err(|error| format!("nonblank: {error:?}"))?
                .validation_tag(),
            ValidationTag::Clean
        );
        assert!(
            Number::try_new("unknown")
                .map_err(|error| format!("nonblank: {error:?}"))?
                .has_validation_issue()
        );
        Ok(())
    }
}
