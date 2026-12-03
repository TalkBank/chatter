//! The model a lenient whole-file parse built, which nothing edits.
//!
//! # Why a parse's model is read-only
//!
//! A lenient parse never loses the model: a document that needed recovery
//! still comes back whole, so its healthy rest can be read, highlighted,
//! reported and validated. But a recovered model is not the file, and there is
//! no legitimate editor of one. Repairing invalid CHAT is a change to the
//! source text followed by a fresh parse; an edit of the recovered model can
//! only drop or move what the parser recorded about the damage (a whole
//! unreadable line, a recovered header, a tainted tier) and leave a model that
//! looks clean.
//!
//! So the parse's product is a [`LenientChatFile`]: the [`ChatFile`] it built,
//! behind read-only access. It derefs to [`ReadOnlyChatFile`], a view with
//! read accessors only (no `Clone`, no `Serialize`, no construction check, no
//! rebuild), never to `&ChatFile`, and it has no route to an owned
//! [`ChatFile`] except [`LenientChatFile::into_editable`], which refuses any
//! model that records a recovery. Every record is on the lines, the
//! file-level one too (a [`crate::Line::Record`]), so a copy of all the
//! lines carries every record, and construction and JSON admission refuse
//! it. Readers that take either kind of file use [`ReadChatFile`] or
//! [`ChatFileRef`].
//!
//! Made only by [`crate::ParseFindings::parse`], the one whole-file parse
//! funnel both backends run, after its sweep has recorded every reported
//! error on the model.
//!
//! # Residual
//!
//! Content copied out of a recovered model (`file.lines().to_vec()` into
//! [`ChatFile::new`], or a clone of a line) is new construction: copies keep
//! their own line and tier records, the file-level record line among them,
//! which construction admission refuses, but a copy that leaves a recovered
//! line or the record line behind is a new file built from the readable
//! rest, as deliberate as leaving out an unreadable line. No type
//! distinguishes a copied line from an authored one.

use std::ops::Deref;

use super::{ChatFile, FileRecovery};
use crate::model::TranscriptName;
use crate::parser_api::{DocumentLines, DocumentOmissionContext};
use crate::validation::ReportCoverage;
use crate::{ErrorSink, InternalFailure, ParseError, RecoveredContent};

/// The model a lenient whole-file parse built: readable, reportable, never
/// edited. See the module documentation.
///
/// Guards: a parse's model gives no mutable access to its lines, so a recovered line
///   cannot be dropped from it in place.
/// Kind: contract
/// Not a type: this compiler control pins the read-only surface against a future
///   `DerefMut` or `lines_mut` forwarder.
/// State: an isolated caller compiled with an owned parse product.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0596
/// fn drop_lines(mut file: talkbank_model::LenientChatFile) {
///     file.lines_mut().retain(|_| false);
/// }
/// ```
///
/// Guards: a parse's model cannot be unwrapped into an editable file without the
///   recovery check.
/// Kind: contract
/// Not a type: this compiler control pins the private field against a future
///   visibility change.
/// State: an isolated caller compiled with an owned parse product.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0616
/// fn unwrap(file: talkbank_model::LenientChatFile) -> talkbank_model::ChatFile {
///     file.file
/// }
/// ```
#[derive(Debug, PartialEq)]
pub struct LenientChatFile {
    file: ReadOnlyChatFile,
    omissions: DocumentOmissionContext,
}

impl LenientChatFile {
    /// The funnel's product, after its sweep recorded every reported error
    /// on `file`'s lines, those no line holds as a record line
    /// ([`crate::Line::Record`]).
    pub(crate) fn recorded(lines: DocumentLines, reported: crate::ReportedParseErrors) -> Self {
        let (mut file, omissions) = lines.finish();
        reported.record_on_file(&mut file);
        Self {
            file: ReadOnlyChatFile(file),
            omissions,
        }
    }

    /// The parser's file-level record, if it made one: the one record line's
    /// (a parse inserts at most one).
    #[must_use]
    pub fn file_recovery(&self) -> Option<FileRecovery> {
        self.file
            .0
            .lines()
            .iter()
            .filter_map(|line| match line {
                crate::Line::Record(record) => Some(record.recovery()),
                crate::Line::Header(_) | crate::Line::Utterance(_) | crate::Line::Unreadable(_) => {
                    None
                }
            })
            .reduce(|joined, recovery| FileRecovery::joined(Some(joined), recovery))
    }

    /// The place of the model a refusal names: a recorded tool failure if
    /// there is one anywhere (it outranks every recovered line), else the
    /// first place that did not parse, in line order; a file-level record
    /// is a line ([`crate::Line::Record`]) among them.
    #[must_use]
    pub fn first_recovery(&self) -> Option<RecoveredContent> {
        crate::parser_api::first_recovery(&self.file.0)
    }

    /// The parsed model, read-only: a [`ReadOnlyChatFile`], which has read
    /// accessors and nothing that copies, serializes or edits the file.
    #[must_use]
    pub const fn document(&self) -> &ReadOnlyChatFile {
        &self.file
    }

    /// The parsed model as an editable file, when it records no recovery: no
    /// unreadable line, no recovered header or tier, no file-level record line.
    ///
    /// A parse records a recovery for every error it reports, so a model with
    /// none is one whose parse reported no error. The file keeps the parse
    /// provenance its producer observed, as it stood after the parse.
    ///
    /// # Errors
    ///
    /// [`RecoveredParse`], holding this same read-only model and the first
    /// place that did not parse, when any recovery is recorded.
    pub fn into_editable(self) -> Result<ChatFile, RecoveredParse> {
        match self.first_recovery() {
            Some(recovered) => Err(RecoveredParse {
                file: Box::new(self),
                recovered,
            }),
            None => Ok(self.file.0),
        }
    }

    /// The model, for an owner that has already admitted it (parse
    /// admission refused every recovery). Crate-private: in public hands this
    /// is the unchecked unwrap.
    pub(crate) fn into_admitted(self) -> ChatFile {
        self.file.0
    }

    /// The model of a whole-file parse a fragment lowering ran over its
    /// fragment, recovered or not. Crate-private, for
    /// [`crate::SingleUtterance`] only: what it takes from the model stays
    /// bound to the fragment admission, whose recorder holds the error
    /// behind every recovery and so refuses anything taken from a recovered
    /// model.
    pub(crate) fn into_fragment_parts(self) -> (ChatFile, DocumentOmissionContext) {
        (self.file.0, self.omissions)
    }

    /// The model, for this crate's own readers that take a `&ChatFile`
    /// (parse admission, review, diagnosis). Crate-private: in public hands a
    /// `&ChatFile` is a clone, a JSON writer and a construction check away
    /// from a file without this parse's file-level record.
    pub(crate) const fn as_chat_file(&self) -> &ChatFile {
        &self.file.0
    }

    /// Report every diagnostic under `coverage`, as [`ChatFile::report`].
    ///
    /// The `&mut` lends the model to the report, which computes and stores
    /// derived alignment results on its utterances; it is not editing
    /// authority. Nothing reachable from a `&mut LenientChatFile` changes the
    /// model's content.
    pub fn report(
        &mut self,
        coverage: ReportCoverage,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) {
        self.file.0.report(coverage, errors, name);
    }

    /// Withdraw a report's derived computations; the content is unchanged.
    pub(crate) fn forget_validation_metadata(&mut self) {
        self.file.0.forget_validation_metadata();
    }

    /// [`Self::report`] with the source's exact end.
    pub(crate) fn report_with_end(
        &mut self,
        coverage: ReportCoverage,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
        end: usize,
    ) {
        self.file.0.report_with_end(coverage, errors, name, end);
    }
}

/// Read access to the parsed model, through the read-only view. There is
/// deliberately no `DerefMut`, and the target is not [`ChatFile`].
impl Deref for LenientChatFile {
    type Target = ReadOnlyChatFile;

    fn deref(&self) -> &ReadOnlyChatFile {
        &self.file
    }
}

/// A copy is the same read-only parse, its records on its lines.
impl Clone for LenientChatFile {
    fn clone(&self) -> Self {
        Self {
            file: ReadOnlyChatFile(self.file.0.clone()),
            omissions: self.omissions,
        }
    }
}

/// The model's JSON with its records, the file-level one a record line, so
/// a recovered parse can be inspected as model JSON (whose import refuses
/// it).
impl serde::Serialize for LenientChatFile {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.file.0.serialize(serializer)
    }
}

/// Moving a parse's locations (a fragment's origin, an edit before it) moves
/// where its content points, never what it holds.
impl crate::SpanShift for LenientChatFile {
    fn try_map_spans<E>(
        self,
        map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(Self {
            file: ReadOnlyChatFile(self.file.0.try_map_spans(map)?),
            omissions: self.omissions,
        })
    }
}

impl crate::model::SemanticEq for LenientChatFile {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.file.0.semantic_eq(&other.file.0)
    }
}

impl crate::model::SemanticDiff for LenientChatFile {
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut crate::model::SemanticPath,
        report: &mut crate::model::SemanticDiffReport,
        ctx: &mut crate::model::SemanticDiffContext,
    ) {
        self.file
            .0
            .semantic_diff_into(&other.file.0, path, report, ctx);
    }
}

/// A parse's model, read-only: the target of [`LenientChatFile`]'s `Deref`.
///
/// It has the read accessors of [`ChatFile`] and no `Clone`, no `Serialize`,
/// no construction check (which copies the file), no rebuild that drops
/// lines. Its lines can be read and copied, and they carry every record,
/// the file-level one as a [`crate::Line::Record`].
///
/// Residual: a new file built from a selection of copied lines that leaves
/// a recovered line or the record line out is new construction, as
/// deliberate as leaving out an unreadable line.
///
/// Guards: the view of a parse cannot be copied into a second file without its record.
/// Kind: contract
/// Not a type: this compiler control pins the absence of `Clone` against a future derive.
/// State: an isolated caller compiled with a borrowed parse product.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0308
/// fn copy(file: &talkbank_model::LenientChatFile) -> talkbank_model::ReadOnlyChatFile {
///     file.document().clone()
/// }
/// ```
///
/// Guards: the view of a parse cannot be serialized to JSON without its record.
/// Kind: contract
/// Not a type: this compiler control pins the absence of `Serialize` against a future derive.
/// State: an isolated caller compiled with a borrowed parse product.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0277
/// fn json(file: &talkbank_model::LenientChatFile) -> String {
///     serde_json::to_string(file.document()).unwrap_or_default()
/// }
/// ```
///
/// Guards: the view of a parse offers no construction check, which would copy it.
/// Kind: contract
/// Not a type: this compiler control pins the absence of a forwarder against a future addition.
/// State: an isolated caller compiled with a borrowed parse product.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0599
/// fn admit(file: &talkbank_model::LenientChatFile) {
///     let _ = file.validate_construction(
///         talkbank_model::RuleSelection::new(),
///         &talkbank_model::NullErrorSink,
///     );
/// }
/// ```
#[derive(Debug, PartialEq)]
pub struct ReadOnlyChatFile(ChatFile);

/// Generate the read API of a file from one list of [`ChatFile`]'s read
/// accessors: inherent forwarders on [`ReadOnlyChatFile`], and
/// [`ReadChatFile`], implemented by every owner a reader may be handed (an
/// editable file, a parse's view and the parse itself, an admitted file).
/// Only accessors that lend parts belong in the list: never the whole file,
/// and nothing that copies or builds one.
macro_rules! read_accessors {
    ($(
        $(#[doc = $doc:literal])*
        fn $name:ident(&self $(, $arg:ident: $ty:ty)*) -> $ret:ty;
    )*) => {
        impl ReadOnlyChatFile {
            $(
                $(#[doc = $doc])*
                #[doc = concat!("\n\nAs [`ChatFile::", stringify!($name), "`].")]
                #[must_use]
                pub fn $name(&self $(, $arg: $ty)*) -> $ret {
                    self.0.$name($($arg),*)
                }
            )*
        }

        /// Read access to a file's contents, for code that reads any file it
        /// is handed: an editable [`ChatFile`], a parse ([`LenientChatFile`]
        /// or its [`ReadOnlyChatFile`] view), or an admitted file
        /// ([`crate::ErrorFreeChatFile`]). It lends parts only, so taking
        /// `&impl ReadChatFile` grants no copy, no serialization and no edit
        /// of a whole file.
        pub trait ReadChatFile {
            $(
                $(#[doc = $doc])*
                fn $name(&self $(, $arg: $ty)*) -> $ret;
            )*
        }

        impl ReadChatFile for ChatFile {
            $(
                fn $name(&self $(, $arg: $ty)*) -> $ret {
                    ChatFile::$name(self $(, $arg)*)
                }
            )*
        }

        impl ReadChatFile for ReadOnlyChatFile {
            $(
                fn $name(&self $(, $arg: $ty)*) -> $ret {
                    self.0.$name($($arg),*)
                }
            )*
        }

        impl ReadChatFile for LenientChatFile {
            $(
                fn $name(&self $(, $arg: $ty)*) -> $ret {
                    self.file.0.$name($($arg),*)
                }
            )*
        }

        impl ReadChatFile for ChatFileRef<'_> {
            $(
                fn $name(&self $(, $arg: $ty)*) -> $ret {
                    self.chat_file().$name($($arg),*)
                }
            )*
        }

        impl<Document: crate::AdmittedDocument> ReadChatFile for crate::ErrorFreeChatFile<Document> {
            $(
                fn $name(&self $(, $arg: $ty)*) -> $ret {
                    self.document().$name($($arg),*)
                }
            )*
        }
    };
}

read_accessors! {
    /// The file's lines, in order.
    fn lines(&self) -> &crate::model::ChatFileLines;
    /// Header lines in file order.
    fn headers(&self) -> impl Iterator<Item = &crate::Header>;
    /// Header lines with their locations, in file order.
    fn headers_with_locations(&self) -> impl Iterator<Item = (&crate::Header, crate::Location)>;
    /// The `@ID` headers in file order.
    fn id_headers(&self) -> impl Iterator<Item = &crate::model::header::IDHeader>;
    /// The last `@Options` header's flags.
    fn option_flags(&self) -> impl Iterator<Item = &crate::model::ChatOptionFlag>;
    /// The first `@Media` header.
    fn media_header(&self) -> Option<&crate::model::MediaHeader>;
    /// The utterances in file order.
    fn utterances(&self) -> impl DoubleEndedIterator<Item = &crate::model::Utterance>;
    /// The utterance whose extent holds `offset`.
    fn utterance_containing(&self, offset: usize) -> Option<&crate::model::Utterance>;
    /// The number of header lines.
    fn header_count(&self) -> usize;
    /// The number of utterances.
    fn utterance_count(&self) -> usize;
    /// The speakers of the utterances, each once.
    fn unique_utterance_speakers(&self) -> Vec<crate::SpeakerCode>;
    /// The participant with code `code`.
    fn get_participant(&self, code: &str) -> Option<crate::model::ParticipantView<'_>>;
    /// Every declared participant.
    fn all_participants(&self) -> Vec<crate::model::ParticipantView<'_>>;
    /// Every declared speaker.
    fn declared_speakers(&self) -> impl Iterator<Item = crate::model::DeclaredSpeaker<'_>>;
    /// The speakers declared as `Target_Child`.
    fn target_children(&self) -> impl Iterator<Item = crate::model::DeclaredSpeaker<'_>>;
    /// The `@Participants` entries.
    fn participant_entries(&self) -> Option<&crate::model::ParticipantEntries>;
    /// The number of declared participants.
    fn participant_count(&self) -> usize;
    /// The `@Languages` declaration.
    fn language_declaration(&self) -> Result<
        crate::model::DeclaredLanguagesRef<'_>,
        crate::model::LanguageDeclarationError,
    >;
    /// Observed timing presence.
    fn timing_evidence(&self) -> crate::model::TranscriptTimingEvidence<'_>;
    /// Every speaker timing violation, in file order: the findings behind
    /// the E701, E704 and E362 document order diagnostics.
    fn speaker_timing_findings(&self) -> impl Iterator<Item = crate::validation::SpeakerTimingFinding>;
    /// The language analysis of every utterance, which lends no document.
    fn analyze_languages(&self) -> crate::model::DocumentLanguages<'_>;
    /// Whether the model's serialization is exactly `source`.
    fn reproduces(&self, source: &str) -> bool;
    /// The text of the model's lines for a person diagnosing it, typed as
    /// unvalidated. A view of a parse offers it because it lends no new
    /// capability (every line is already lent, and each renders itself) and
    /// a recovered parse is the model a person most needs to see; the result
    /// is not CHAT that any writer or reader of valid CHAT accepts.
    fn unvalidated_text(&self) -> crate::model::UnvalidatedChatText<'_>;
    /// The `@Participants` declaration, or why it is missing or malformed.
    fn participant_declaration(&self) -> Result<
        &crate::model::ParticipantEntries,
        crate::model::ParticipantDeclarationError,
    >;
    /// Header-only validation context and findings.
    fn validate_headers_only(
        &self,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>
    ) -> crate::validation::ValidationContext;
}

/// A borrowed file of either standing, for a reader that is handed both
/// editable files and parses (a language server's documents, a renderer):
/// it reads through [`ReadChatFile`] and lends parts only.
#[derive(Clone, Copy, Debug)]
pub enum ChatFileRef<'file> {
    /// An editable or admitted file.
    Editable(&'file ChatFile),
    /// A parse's read-only model.
    Parse(&'file ReadOnlyChatFile),
}

impl<'file> ChatFileRef<'file> {
    /// The file, for the forwarders above; private, so the borrow never
    /// becomes a `&ChatFile` in a caller's hands.
    const fn chat_file(self) -> &'file ChatFile {
        match self {
            Self::Editable(file) => file,
            Self::Parse(view) => &view.0,
        }
    }

    /// The file's lines, borrowed for the file's own lifetime (`'file`),
    /// not for the borrow of this value as the [`ReadChatFile`] forwarder
    /// lends them, so a reader whose result outlives the value (a cursor
    /// holding an utterance) can keep it. Method lookup takes this by-value
    /// form first.
    #[must_use]
    pub const fn lines(self) -> &'file crate::model::ChatFileLines {
        self.chat_file().lines()
    }

    /// The utterances in file order, borrowed for `'file` (see
    /// [`Self::lines`]).
    pub fn utterances(self) -> impl DoubleEndedIterator<Item = &'file crate::model::Utterance> {
        self.chat_file().utterances()
    }

    /// The utterance whose extent holds `offset`, borrowed for `'file` (see
    /// [`Self::lines`]).
    #[must_use]
    pub fn utterance_containing(self, offset: usize) -> Option<&'file crate::model::Utterance> {
        self.chat_file().utterance_containing(offset)
    }
}

impl<'file> From<&'file ChatFile> for ChatFileRef<'file> {
    fn from(file: &'file ChatFile) -> Self {
        Self::Editable(file)
    }
}

impl<'file> From<&'file ReadOnlyChatFile> for ChatFileRef<'file> {
    fn from(view: &'file ReadOnlyChatFile) -> Self {
        Self::Parse(view)
    }
}

impl<'file> From<&'file LenientChatFile> for ChatFileRef<'file> {
    fn from(file: &'file LenientChatFile) -> Self {
        Self::Parse(&file.file)
    }
}

/// Two parses' views compare by their models' meaning, as files do.
impl crate::model::SemanticEq for ReadOnlyChatFile {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.0.semantic_eq(&other.0)
    }
}

impl crate::model::SemanticDiff for ReadOnlyChatFile {
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut crate::model::SemanticPath,
        report: &mut crate::model::SemanticDiffReport,
        ctx: &mut crate::model::SemanticDiffContext,
    ) {
        self.0.semantic_diff_into(&other.0, path, report, ctx);
    }
}

/// A parse whose model records a recovery, refused editing access. Holds the
/// model, still read-only, and the first place that did not parse.
#[derive(Debug, Clone, thiserror::Error)]
#[error("the parsed model cannot be edited: {recovered}")]
pub struct RecoveredParse {
    file: Box<LenientChatFile>,
    recovered: RecoveredContent,
}

impl RecoveredParse {
    /// The refused model, read-only.
    #[must_use]
    pub fn file(&self) -> &LenientChatFile {
        &self.file
    }

    /// The first place of the model that did not parse.
    #[must_use]
    pub const fn recovered(&self) -> &RecoveredContent {
        &self.recovered
    }

    /// The refused model, still read-only.
    #[must_use]
    pub fn into_file(self) -> LenientChatFile {
        *self.file
    }

    /// The tool-failure evidence, for a caller whose parse reported no
    /// error: a recovery recorded without one is the parser's defect, never
    /// a finding about the CHAT. `warnings` are that parse's own findings.
    #[must_use]
    pub fn into_unreported_failure(self, warnings: Vec<ParseError>) -> InternalFailure {
        let mut diagnostics = warnings;
        diagnostics.push(self.recovered.unreported_diagnostic());
        InternalFailure::of_failed_batch(diagnostics)
    }
}
