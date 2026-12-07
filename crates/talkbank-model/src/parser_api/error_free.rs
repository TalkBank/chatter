//! A document whose parse produced no Error-severity diagnostic: the only
//! input a writer accepts.
//!
//! # Why writers need their own type
//!
//! Parsing never loses the model (see [`ParseProduct`]): a document that
//! needed recovery still comes back as a [`ChatFile`], so the healthy rest of
//! it can be inspected, highlighted and validated. But a recovered model is
//! not the file. A tier whose body could not be read is held as a marker with
//! no text, a structured tier as its raw line, and one backend could once
//! keep the words before a bad character as if they were the whole tier.
//! Writing such a model out, as CHAT, as JSON, or as a filtered or
//! transformed copy, says the file contains something it does not.
//!
//! [`ErrorFreeChatFile`] is the type that says otherwise. Every CHAT writer
//! takes one, so a recovered model cannot reach a writer: the mistake is a
//! compile error at the call site, not a check each writer must remember.
//! Model JSON asks for more: its writer takes a
//! [`ValidChatFile`](crate::validation::ValidChatFile), and no error-free
//! owner serializes on its own.
//!
//! # The boundary that makes one
//!
//! [`ErrorFreeChatFile::admit`], from a parse. It refuses an internal failure,
//! any Error-severity diagnostic, an unbuildable parse, and a model holding a
//! recovery node (which would be a backend defect, since every recovery node is
//! reported as an error). A recovery node is any of: an unreadable line, a
//! parser's file record, a header or dependent tier that did not parse, a
//! recorded recovery, and on a main tier an unreadable stretch, a media bullet
//! kept as rejected source or a freecode with no code text. It cannot be
//! skipped: there is no constructor from a bare [`ChatFile`].
//!
//! Model JSON does not make one. It enters only as a valid transcript, through
//! [`ValidChatFile::from_json`](crate::validation::ValidChatFile::from_json),
//! which applies the same recovery-node refusal and then validates.
//!
//! # What it does NOT promise
//!
//! It is a fact about parsing, not validity. A file that parses cleanly can
//! still break validation rules, and `normalize` is entitled to canonicalise
//! one. Validation is a separate, stronger proof
//! ([`ValidChatFile`](crate::validation::ValidChatFile)); writers that need
//! it keep requiring it.
//!
//! Admitted owners expose immutable access. Editing consumes admission into
//! [`ChatFileEdit`]. Its completed `admit` transition checks recovery content,
//! withdraws derived metadata and issues the distinct [`EditedChatFile`] payload.
//! Completed edits can regain model validity through construction validation.

use std::{borrow::Borrow, fmt};

use crate::errors::{InternalFailure, ParseError};
use crate::model::{ChatFile, LenientChatFile, Line};

use super::ParseProduct;

mod admission;
mod shared;

/// The read access an admitted owner gives this crate: the document an
/// [`ErrorFreeChatFile`] holds, as a [`ChatFile`].
///
/// Public only because [`ErrorFreeChatFile`]'s methods are generic over it.
/// Its method takes [`InCrate`], which nothing outside this crate can make,
/// so it is not a public route to a `&ChatFile`: a source-bound parse
/// ([`crate::SourceChatFile`]) holds a parse's read-only model, and only once
/// admitted does its document read as a `ChatFile`, through the admitted
/// owner's [`ErrorFreeChatFile::document`].
pub trait AdmittedDocument: admitted_sealed::Sealed {
    /// The document as a `ChatFile`. Callable only inside this crate.
    #[doc(hidden)]
    fn admitted_document(&self, access: InCrate) -> &ChatFile;
}

/// A capability only this crate can make: the argument of
/// [`AdmittedDocument::admitted_document`].
#[derive(Clone, Copy, Debug)]
pub struct InCrate(());

impl InCrate {
    pub(crate) const fn new() -> Self {
        Self(())
    }
}

mod admitted_sealed {
    pub trait Sealed {}
}

/// Implement [`AdmittedDocument`] for an owner whose document it reads.
macro_rules! admitted_document {
    ($($owner:ty => |$this:ident| $read:expr;)*) => {
        $(
            impl admitted_sealed::Sealed for $owner {}
            impl AdmittedDocument for $owner {
                fn admitted_document(&self, _: InCrate) -> &ChatFile {
                    let $this = self;
                    $read
                }
            }
        )*
    };
}

admitted_document! {
    ChatFile => |file| file;
    crate::SourceChatFile => |source| source.lenient().as_chat_file();
    crate::validation::AlignedChatFile => |aligned| aligned.document();
    crate::validation::ValidChatFile => |valid| valid.document();
    crate::validation::ValidationFailure => |failure| failure.document();
    ValidationAttempt => |attempt| attempt.borrow();
    EditedChatFile => |edited| edited.borrow();
}
pub use admission::{
    BuiltParseRefusal, ParseDiagnosticRefusal, ParseErrorDiagnostics, ParseWarnings,
    UnreportedParse,
};
pub use shared::{SharedParsedChatFile, SharedParsedValidation};
mod edit;
mod observation;
mod parsed;
mod read;
pub use edit::{ChatFileEdit, EditedChatFile, RefusedChatEdit};
pub use observation::ValidationAttempt;
pub use parsed::ParsedChatFile;
pub use read::{ErrorFreeChatRef, ErrorFreeDocument, ErrorFreeLine, ErrorFreeLines};

/// A document whose parse produced no Error-severity diagnostic and whose
/// model holds no recovery node.
///
/// The default `ChatFile` payload is admitted from a parser product.
/// Consuming [`Self::validated`] retains `ValidChatFile` as its payload,
/// with read-only access until validation is consumed for editing.
///
/// Guards: downstream callers cannot construct parse admission from a raw model.
/// Kind: contract
/// Not a type: this negative compiler control detects future field visibility changes that would bypass producer admission.
/// State: one downstream caller compiles with a model parameter and no external resources.
/// Concurrency: none, the isolated caller creates no shared state.
///
/// ```compile_fail,E0451
/// # fn forge(document: talkbank_model::ChatFile) {
/// let _ = talkbank_model::ErrorFreeChatFile { document, warnings: Vec::new() };
/// # }
/// ```
///
/// Guards: admitted parse owners expose immutable access until consumed into an edit.
/// Kind: contract
/// Not a type: these downstream compiler controls pin the public method and dereference restrictions against accidental API expansion.
/// State: isolated callers compile with owned parameter types and no parser or external resource.
/// Concurrency: none, each compiler control is independent.
///
/// ```compile_fail,E0599
/// fn edit(mut file: talkbank_model::ErrorFreeChatFile) {
///     let _ = file.document_mut();
/// }
/// ```
///
/// ```compile_fail,E0596
/// fn edit(mut file: talkbank_model::ErrorFreeChatFile) {
///     let _ = &mut *file;
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorFreeChatFile<Document = ChatFile> {
    document: Document,
    /// Warning-severity diagnostics of the admitted parse.
    warnings: Vec<ParseError>,
}

/// Why a parse could not become an [`ErrorFreeChatFile`]. Every variant
/// retains what the parser produced, so the caller can report it.
///
/// Only [`ErrorFreeChatFile::admit`] makes one. The variants are public so a
/// caller can match on the verdict, but their payloads ([`InternalRefusal`],
/// [`RefusedParse`], [`RecoveredContent`]) have private fields and no public
/// constructor, so no caller can assert a verdict the admission did not
/// reach: a `ParseErrors` refusal whose product hides an internal failure,
/// for example, cannot be written.
///
/// Guards: downstream callers cannot fabricate a parse refusal with unchecked producer findings.
/// Kind: contract
/// Not a type: the compiler control checks that private refusal payload construction remains unavailable as the public verdict enum evolves.
/// State: a downstream function compiles against a boxed parse product without executing a parser.
/// Concurrency: none, the compiler checks an isolated caller.
///
/// ```compile_fail,E0451
/// # fn forge(product: Box<talkbank_model::ParseProduct>) {
/// let _ = talkbank_model::ParseRefusal::ParseErrors(talkbank_model::RefusedParse { product });
/// # }
/// ```
#[derive(Debug, thiserror::Error)]
pub enum ParseRefusal {
    /// The tool failed internally; no verdict about the CHAT is implied.
    #[error("{}", .0.failure)]
    Internal(InternalRefusal),
    /// The document has parse errors and must be fixed first.
    #[error("the document has parse errors and must be fixed first")]
    ParseErrors(RefusedParse),
    /// The model holds a recovery node although no error was reported: a
    /// defect of the parser that built it. Retains that model.
    #[error("the parser kept {} without reporting an error", .0.recovery())]
    UnreportedRecovery(UnreportedParse),
}

/// A parse refused because the tool failed internally, whatever the
/// severity of the failing diagnostic. Made only by
/// [`ErrorFreeChatFile::admit`].
#[derive(Debug)]
pub struct InternalRefusal {
    /// The model, when the failed producer built one: read-only.
    document: Option<Box<LenientChatFile>>,
    /// The failed attempt's complete diagnostic batch.
    failure: InternalFailure,
}

impl InternalRefusal {
    /// A model retained by the failed producer, if it built one.
    #[must_use]
    pub fn document(&self) -> Option<&LenientChatFile> {
        self.document.as_deref()
    }

    /// Evidence of the internal failure.
    #[must_use]
    pub const fn failure(&self) -> &InternalFailure {
        &self.failure
    }

    /// Release the model and findings from the failed attempt.
    #[must_use]
    pub fn into_parts(self) -> (Option<Box<LenientChatFile>>, InternalFailure) {
        (self.document, self.failure)
    }
}

/// A parse refused for its parse errors (an unbuildable parse included).
///
/// Made only by [`ErrorFreeChatFile::admit`], after it has ruled out an
/// internal failure. A built product retains an Error-severity finding.
/// An unbuildable product retains its original batch, including empty or
/// warning-only findings. It reads as the [`ParseProduct`] it retains.
#[derive(Debug)]
pub struct RefusedParse {
    product: Box<ParseProduct>,
}

impl RefusedParse {
    fn with_input_errors(document: Option<LenientChatFile>, errors: ParseErrorDiagnostics) -> Self {
        let diagnostics = errors.into_diagnostics();
        let product = match document {
            Some(file) => ParseProduct::Built { file, diagnostics },
            None => ParseProduct::Unbuildable { diagnostics },
        };
        Self {
            product: Box::new(product),
        }
    }

    fn unbuildable(diagnostics: Vec<ParseError>) -> Self {
        Self {
            product: Box::new(ParseProduct::Unbuildable { diagnostics }),
        }
    }

    /// The refused parse, read-only.
    #[must_use]
    pub fn product(&self) -> &ParseProduct {
        &self.product
    }

    /// Take the refused parse.
    #[must_use]
    pub fn into_product(self) -> Box<ParseProduct> {
        self.product
    }
}

/// Read access to the refused parse, as a `Box<ParseProduct>` payload gave
/// before the payload was sealed.
impl std::ops::Deref for RefusedParse {
    type Target = ParseProduct;

    fn deref(&self) -> &ParseProduct {
        &self.product
    }
}

impl ParseRefusal {
    /// The refusal as the diagnostics a caller reports: the attempt's own
    /// diagnostics, or, for a parser that kept a line without reporting it,
    /// one internal error naming that line.
    #[must_use]
    pub fn into_parse_errors(self) -> crate::ParseErrors {
        crate::ParseErrors::from(match self {
            Self::Internal(refusal) => refusal.failure.into_diagnostics(),
            Self::ParseErrors(refused) => (*refused.into_product()).into_diagnostics(),
            Self::UnreportedRecovery(refused) => vec![refused.diagnostic()],
        })
    }

    /// Every diagnostic of the refused attempt, in emission order.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        match self {
            Self::Internal(refusal) => refusal.failure.diagnostics(),
            Self::ParseErrors(refused) => refused.product.diagnostics(),
            Self::UnreportedRecovery(_) => &[],
        }
    }
}

impl From<crate::SourceParseRefusal> for ParseRefusal {
    /// Release source extent for a consumer of the failed parse. Keep the
    /// admission verdict and every model or diagnostic it actually retained.
    fn from(refused: crate::SourceParseRefusal) -> Self {
        use crate::SourceParseRefusal;
        match refused {
            SourceParseRefusal::Built(BuiltParseRefusal::Findings { document, findings }) => {
                match findings {
                    ParseDiagnosticRefusal::Internal(failure) => Self::Internal(InternalRefusal {
                        document: Some(Box::new(document.into_document())),
                        failure,
                    }),
                    ParseDiagnosticRefusal::Errors(errors) => Self::ParseErrors(
                        RefusedParse::with_input_errors(Some(document.into_document()), errors),
                    ),
                }
            }
            SourceParseRefusal::Built(BuiltParseRefusal::Unreported(refused)) => {
                Self::UnreportedRecovery(refused.into_detached())
            }
            SourceParseRefusal::Unbuildable(completed) => {
                Self::ParseErrors(RefusedParse::unbuildable(completed.into_diagnostics()))
            }
            SourceParseRefusal::Internal(failure) => Self::Internal(InternalRefusal {
                document: None,
                failure,
            }),
        }
    }
}

/// Where a document holds a line that did not parse. Crate-private: callers
/// read a [`RecoveredContent`] through its path, label and
/// [`RecoveredContent::fault`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecoveredSlot {
    /// A file-level header line.
    Header,
    /// A header preceding an utterance, by its position among them.
    PrecedingHeader(usize),
    /// A dependent tier of an utterance, by its position among them.
    DependentTier(usize),
    /// The main tier of an utterance, which holds content kept from
    /// recovery: a stretch kept as unreadable content, a media bullet kept as
    /// rejected source, or a freecode with no code text. A part of the line
    /// that did not parse.
    MainTier,
    /// The whole line did not parse and is kept as written.
    UnreadableLine,
    /// The utterance records that its parser recovered from damage (its
    /// serialized `recovered` field), whichever part held it.
    RecordedRecovery,
    /// A file-level header line records that its parser recovered from
    /// damage inside it (its serialized `recovered` field), although
    /// the header itself was read.
    RecordedHeaderRecovery,
    /// The line is a parser's file-level record
    /// ([`crate::model::FileRecordLine`]): an error it placed on no line,
    /// or a tool failure.
    FileRecord(crate::model::FileRecovery),
}

/// The first place of a document that did not parse: its position in the
/// model (as a JSON path) and its label.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{} ({}) did not parse", self.path(), self.label)]
pub struct RecoveredContent {
    /// Index of the line in `ChatFile::lines`.
    line: usize,
    /// Which part of the line.
    slot: RecoveredSlot,
    /// The line's label with its sigil (`%com`, `@ID`), or what the file
    /// record names.
    label: String,
}

impl RecoveredContent {
    const fn in_line(line: usize, slot: RecoveredSlot, label: String) -> Self {
        Self { line, slot, label }
    }

    /// A file-level record at line `line`.
    pub(crate) fn file_record(line: usize, recovery: crate::model::FileRecovery) -> Self {
        let label = match recovery {
            crate::model::FileRecovery::UnplacedError => "an error the parser placed on no line",
            crate::model::FileRecovery::ToolFailure => "a tool failure during the parse",
        };
        Self::in_line(line, RecoveredSlot::FileRecord(recovery), label.to_owned())
    }

    pub(crate) fn unreported_diagnostic(&self) -> ParseError {
        ParseError::at_location(
            crate::ErrorCode::InternalError,
            crate::DiagnosticLocation::Unlocated,
            format!("the parser kept a line it could not read without an error: {self}"),
        )
    }

    /// The refusal of a model built some other way than a parse (a
    /// construction, an edit, an import) that holds this line: the line did
    /// not parse, so no rule can vouch for it. An input finding, unlocated,
    /// since the model knows only the line's place; except a recorded tool
    /// failure, which is no finding about the CHAT and is refused as an
    /// internal failure, so the refusal never blames the transcript.
    pub(crate) fn unparsed_line_diagnostic(&self) -> ParseError {
        let (code, message) = match self.fault() {
            crate::model::RecoveryFault::Tool => (
                crate::ErrorCode::InternalError,
                format!("{self}: the tool failed while parsing; the CHAT was not judged"),
            ),
            crate::model::RecoveryFault::Transcript => (
                crate::ErrorCode::ParseFailed,
                format!("{self}: a model holding a line that did not parse cannot be validated"),
            ),
        };
        ParseError::at_location(code, crate::DiagnosticLocation::Unlocated, message)
    }

    /// Whose fault the recovery is: a recorded tool failure says nothing
    /// about the CHAT; every other place is a part of the transcript that
    /// did not parse.
    #[must_use]
    pub const fn fault(&self) -> crate::model::RecoveryFault {
        match self.slot {
            RecoveredSlot::FileRecord(recovery) => recovery.fault(),
            RecoveredSlot::Header
            | RecoveredSlot::PrecedingHeader(_)
            | RecoveredSlot::DependentTier(_)
            | RecoveredSlot::MainTier
            | RecoveredSlot::UnreadableLine
            | RecoveredSlot::RecordedRecovery
            | RecoveredSlot::RecordedHeaderRecovery => crate::model::RecoveryFault::Transcript,
        }
    }

    /// The location in model JSON, for example `lines[6].dependent_tiers[0]`.
    #[must_use]
    pub const fn path(&self) -> ModelPath<'_> {
        ModelPath(self)
    }

    /// The line's label with its sigil: `%com`, `@ID`.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// The JSON path of a [`RecoveredContent`], rendered by `Display`.
pub struct ModelPath<'a>(&'a RecoveredContent);

impl fmt::Display for ModelPath<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "lines[{}]", self.0.line)?;
        match self.0.slot {
            RecoveredSlot::Header
            | RecoveredSlot::UnreadableLine
            | RecoveredSlot::FileRecord(_) => Ok(()),
            RecoveredSlot::PrecedingHeader(index) => write!(f, ".preceding_headers[{index}]"),
            RecoveredSlot::DependentTier(index) => write!(f, ".dependent_tiers[{index}]"),
            RecoveredSlot::MainTier => write!(f, ".main"),
            RecoveredSlot::RecordedRecovery | RecoveredSlot::RecordedHeaderRecovery => {
                write!(f, ".recovered")
            }
        }
    }
}

/// The recovery a refusal names: a recorded tool failure if there is one
/// anywhere, else the first recovery node of `document`'s lines in document
/// order (a parse's file-level record is one of them, [`Line::Record`]).
pub(crate) fn first_recovery(document: &ChatFile) -> Option<RecoveredContent> {
    // A tool failure anywhere outranks every recovered line: it says the
    // tool did not judge the CHAT, so a refusal must not blame the
    // transcript for a line before it.
    let lines = document.lines().iter().enumerate();
    lines
        .clone()
        .find_map(|(line, entry)| match entry {
            Line::Record(record) => match record.recovery() {
                crate::model::FileRecovery::ToolFailure => {
                    Some(RecoveredContent::file_record(line, record.recovery()))
                }
                crate::model::FileRecovery::UnplacedError => None,
            },
            Line::Header(_) | Line::Utterance(_) | Line::Unreadable(_) => None,
        })
        .or_else(|| {
            lines
                .into_iter()
                .find_map(|(line, entry)| recovery_in_line(line, entry))
        })
}

fn recovery_in_line(line: usize, entry: &Line) -> Option<RecoveredContent> {
    let header_label = |header: &crate::model::Header| format!("@{}", header.kind().label());
    match entry {
        Line::Record(record) => Some(RecoveredContent::file_record(line, record.recovery())),
        Line::Unreadable(_) => Some(RecoveredContent::in_line(
            line,
            RecoveredSlot::UnreadableLine,
            "an unreadable line".to_owned(),
        )),
        Line::Header(line_header) => {
            let (header, recovered) = (line_header.header(), line_header.recovery());
            // The header's own recovery item first, then the parser's record
            // of a recovery the value does not show, as an utterance names
            // its items before its record.
            let slot = match (header.is_parse_recovery(), recovered) {
                (true, _) => Some(RecoveredSlot::Header),
                (false, Some(_)) => Some(RecoveredSlot::RecordedHeaderRecovery),
                (false, None) => None,
            };
            slot.map(|slot| RecoveredContent::in_line(line, slot, header_label(header)))
        }
        Line::Utterance(utterance) => utterance
            .preceding_headers
            .iter()
            .enumerate()
            .find(|(_, header)| header.is_parse_recovery())
            .map(|(index, header)| {
                RecoveredContent::in_line(
                    line,
                    RecoveredSlot::PrecedingHeader(index),
                    header_label(header),
                )
            })
            // A main tier holding content kept from recovery did not parse
            // in part: an unreadable stretch (without this, JSON holding one
            // was admitted and validated as valid CHAT, since no rule
            // reports the item), a bullet kept as rejected source, or a
            // freecode with no code text. The last two were refused only
            // through the parser's own Error report, or later by validation;
            // refusing them here makes every error-free owner free of them
            // structurally, so the indexed source parse meets none.
            .or_else(|| {
                utterance.main.holds_parser_recovery().then(|| {
                    RecoveredContent::in_line(
                        line,
                        RecoveredSlot::MainTier,
                        format!("*{}", utterance.main.speaker.as_str()),
                    )
                })
            })
            .or_else(|| {
                utterance
                    .dependent_tiers
                    .iter()
                    .enumerate()
                    .find(|(_, entry)| entry.tier.is_parse_recovery())
                    .map(|(index, entry)| {
                        RecoveredContent::in_line(
                            line,
                            RecoveredSlot::DependentTier(index),
                            format!("%{}", entry.kind()),
                        )
                    })
            })
            // The parser's own record of recovery, which every damaged sink
            // sets, including one that dropped bytes while its item stayed
            // parsed. The items above name the place when one holds
            // the damage; this names the utterance otherwise.
            .or_else(|| {
                utterance.records_parser_recovery().then(|| {
                    RecoveredContent::in_line(
                        line,
                        RecoveredSlot::RecordedRecovery,
                        format!("*{}", utterance.main.speaker.as_str()),
                    )
                })
            }),
    }
}

impl ErrorFreeChatFile {
    /// Admit a parse: the one check that turns a parser's product into a
    /// document a writer may receive.
    ///
    /// Refuses, in this order: an internal failure (whatever its severity),
    /// any Error-severity diagnostic, an unbuildable parse, and a model that
    /// holds a recovery node although no error was reported. Warnings are
    /// kept with the document.
    ///
    /// # Errors
    /// Returns the retained failed product when findings or structural
    /// recovery refuse admission.
    pub fn admit(product: ParseProduct) -> Result<Self, ParseRefusal> {
        let (document, diagnostics) = match product {
            ParseProduct::Built { file, diagnostics } => (Some(file), diagnostics),
            ParseProduct::Unbuildable { diagnostics } => (None, diagnostics),
        };
        match ParseWarnings::admit(diagnostics) {
            Ok(warnings) => match document {
                Some(file) => warnings
                    .admit_file(file)
                    .map_err(ParseRefusal::UnreportedRecovery),
                None => Err(ParseRefusal::ParseErrors(RefusedParse::unbuildable(
                    warnings.into_diagnostics(),
                ))),
            },
            Err(ParseDiagnosticRefusal::Internal(failure)) => {
                Err(ParseRefusal::Internal(InternalRefusal {
                    document: document.map(Box::new),
                    failure,
                }))
            }
            Err(ParseDiagnosticRefusal::Errors(errors)) => Err(ParseRefusal::ParseErrors(
                RefusedParse::with_input_errors(document, errors),
            )),
        }
    }

    /// Consume parse admission before obtaining mutable editing access.
    #[must_use]
    pub fn into_editable(self) -> ChatFileEdit {
        ChatFileEdit::new(self.document, self.warnings)
    }

    /// Release a mutable model with source and computed runtime evidence withdrawn.
    /// Read-only diagnostic consumers retain this owner or observe validation.
    #[must_use]
    pub fn into_document(self) -> ChatFile {
        self.document.into_unadmitted()
    }

    /// The admitted file's owned lines, in file order, with the same runtime
    /// evidence withdrawn as [`Self::into_document`].
    ///
    /// Admission refused every recovery record, so these lines carry none.
    /// A parse that recovered is a read-only
    /// [`LenientChatFile`](crate::LenientChatFile) and yields no owned lines.
    pub fn into_lines(self) -> std::vec::IntoIter<crate::Line> {
        self.into_document().into_unrecorded_lines().into_iter()
    }

    /// The alignment phase: compute every utterance's intrinsic alignments,
    /// recording each mismatch for validation to report. Total: alignment
    /// never refuses a document. Validation, the only route to a
    /// [`ValidChatFile`](crate::validation::ValidChatFile), starts here, so a
    /// valid file always had its alignment checked.
    #[must_use]
    pub fn align(self) -> ErrorFreeChatFile<crate::validation::AlignedChatFile> {
        ErrorFreeChatFile {
            document: crate::validation::AlignedChatFile::align(self.document),
            warnings: self.warnings,
        }
    }
}

impl ErrorFreeChatFile<crate::SourceChatFile> {
    /// Open this parse for editing, withdrawing its original source extent.
    #[must_use]
    pub fn into_editable(self) -> ChatFileEdit {
        ChatFileEdit::new(self.document.into_admitted_document(), self.warnings)
    }

    /// Compute alignment and retain the exact source boundary for validation.
    #[must_use]
    pub fn align(self) -> ErrorFreeChatFile<crate::validation::AlignedChatFile> {
        let (document, end) = self.document.into_admitted_parts();
        ErrorFreeChatFile {
            document: crate::validation::AlignedChatFile::align_with_end(
                document,
                crate::model::DocumentEnd::Source(end),
            ),
            warnings: self.warnings,
        }
    }
}

impl ErrorFreeChatFile<crate::validation::AlignedChatFile> {
    /// Validate under `rules`, retaining the parse and complete model admission records.
    ///
    /// Guards: accepted validation exposes read-only model access until its proof is consumed for editing.
    /// Kind: contract
    /// Not a type: this downstream compiler contract guards the intended method restriction against future API changes.
    /// State: a downstream caller is compiled without parsing bytes or accessing real resources.
    /// Concurrency: none, the compiler checks one isolated caller.
    ///
    /// ```compile_fail,E0599
    /// use talkbank_model::{ErrorFreeChatFile, NullErrorSink, RuleSelection};
    /// use talkbank_model::model::TranscriptName;
    /// use talkbank_model::validation::ValidationFailure;
    /// fn edit(file: ErrorFreeChatFile) -> Result<(), ValidationFailure> {
    ///     let mut checked =
    ///         file.align().validated(RuleSelection::new(), &NullErrorSink, TranscriptName::Anonymous)?;
    ///     let _ = checked.document_mut();
    ///     Ok(())
    /// }
    /// ```
    ///
    /// # Errors
    /// The validation failure, with the document and every diagnostic.
    pub fn validated(
        self,
        rules: crate::RuleSelection,
        errors: &impl crate::ErrorSink,
        name: crate::model::TranscriptName<'_>,
    ) -> Result<
        ErrorFreeChatFile<crate::validation::ValidChatFile>,
        crate::validation::ValidationFailure,
    > {
        self.observe_validation(rules, errors, name)
            .into_validation_result()
            .map_err(|rejected| rejected.document)
    }

    /// Validate under `rules`, producing the validity proof.
    ///
    /// # Errors
    /// The validation failure, with the document and every diagnostic.
    pub fn validate(
        self,
        rules: crate::RuleSelection,
        errors: &impl crate::ErrorSink,
        name: crate::model::TranscriptName<'_>,
    ) -> Result<crate::validation::ValidChatFile, crate::validation::ValidationFailure> {
        self.document.validate(rules, errors, name)
    }

    /// Validate under `rules` for a successor transform (a structural
    /// merge), keeping the timing requirements as obligations instead of
    /// findings: the parse route to the admission that
    /// [`ChatFile::validate_construction_deferring_timing`] gives a
    /// construction. The same alignment and complete check sequence as
    /// [`Self::validate`]; only the deferred timing requirements are handed
    /// back rather than reported, and every other finding refuses.
    ///
    /// Unlike the construction route, the parse keeps its parser provenance
    /// and, for a source-bound parse, its source's end, exactly as
    /// [`Self::validate`] does.
    ///
    /// # Errors
    /// The validation failure, with the document and every diagnostic.
    pub fn validate_deferring_timing(
        self,
        rules: crate::RuleSelection,
        errors: &impl crate::ErrorSink,
        name: crate::model::TranscriptName<'_>,
    ) -> Result<crate::validation::DeferredTimingChatFile, crate::validation::ValidationFailure>
    {
        self.document.validate_deferring(rules, errors, name)
    }
}

impl<Document: AdmittedDocument> ErrorFreeChatFile<Document> {
    /// The admitted document, read-only.
    pub fn document(&self) -> &ChatFile {
        self.document.admitted_document(InCrate::new())
    }

    /// Copy the model and original parse warnings into a separate edit.
    /// The retained validation record stays with this immutable owner.
    pub fn edit_copy(&self) -> ChatFileEdit {
        ChatFileEdit::new(self.document().clone(), self.warnings.clone())
    }

    /// Warning-severity diagnostics of the admitted parse.
    pub fn warnings(&self) -> &[ParseError] {
        &self.warnings
    }
}

impl ErrorFreeChatFile<crate::validation::ValidChatFile> {
    /// The complete validation record retained with this error-free parse.
    #[must_use]
    pub const fn validation(&self) -> &crate::validation::ValidChatFile {
        &self.document
    }

    /// Release the validation proof and the original parse warnings together.
    #[must_use]
    pub fn into_validation_with_warnings(
        self,
    ) -> (crate::validation::ValidChatFile, Vec<ParseError>) {
        (self.document, self.warnings)
    }

    /// Consume validation admission before returning editing authority.
    #[must_use]
    pub fn into_editable(self) -> ChatFileEdit {
        ChatFileEdit::new(self.document.into_document_for_edit(), self.warnings)
    }
}

/// One utterance of an [`ErrorFreeChatFile`], borrowed with its proof.
///
/// For transforms that work an utterance at a time and whose result is
/// written out (utterance splitting): they take this rather than a bare
/// `&Utterance`, so an utterance of a recovered model cannot reach them.
/// Made only by [`ErrorFreeChatFile::error_free_utterances`].
#[derive(Clone, Copy, Debug)]
pub struct ErrorFreeUtterance<'file>(&'file crate::model::Utterance);

impl<'file> ErrorFreeUtterance<'file> {
    /// The utterance, for the whole lifetime of its document's borrow.
    #[must_use]
    pub const fn utterance(self) -> &'file crate::model::Utterance {
        self.0
    }

    /// Admit the written terminal bullet as a positive interval.
    /// An unoccupied slot has no interval. Structural admission has
    /// already refused rejected bullet source.
    ///
    /// # Errors
    ///
    /// The written interval is empty or backward.
    pub fn terminal_timing(
        self,
    ) -> Result<Option<crate::model::MediaTiming>, crate::model::NonPositiveTiming> {
        self.0
            .main
            .content
            .bullet
            .as_ref()
            .and_then(crate::model::BulletState::as_parsed)
            .map(|bullet| bullet.timing.try_admit())
            .transpose()
    }
}

impl std::ops::Deref for ErrorFreeUtterance<'_> {
    type Target = crate::model::Utterance;

    fn deref(&self) -> &crate::model::Utterance {
        self.0
    }
}

impl<Document: AdmittedDocument> ErrorFreeChatFile<Document> {
    /// The document's utterances, each carrying the document's proof.
    pub fn error_free_utterances(&self) -> impl Iterator<Item = ErrorFreeUtterance<'_>> {
        self.document().utterances().map(ErrorFreeUtterance)
    }
}

/// Access to the admitted document, so a reader can be handed an error-free
/// file wherever it reads a [`ChatFile`].
impl<Document: AdmittedDocument> std::ops::Deref for ErrorFreeChatFile<Document> {
    type Target = ChatFile;

    fn deref(&self) -> &ChatFile {
        self.document()
    }
}

#[cfg(feature = "async")]
impl From<ErrorFreeChatFile> for crate::validation::ValidationInput {
    /// Transfer the unchanged model directly into model-only validation ownership.
    fn from(file: ErrorFreeChatFile) -> Self {
        Self::from(file.document)
    }
}
