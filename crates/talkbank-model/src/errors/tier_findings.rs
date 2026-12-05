//! The one severity fact a parser keeps about lowering a single tier.
//!
//! Both parser backends lower a tier while reporting diagnostics into the
//! caller's sink. Parse health needs only one fact from that stream: did the
//! tier's lowering report an error? [`TierFindings`] forwards every diagnostic
//! unchanged, in order, and records that fact; [`TierParse`] is the result,
//! which a tier's `record_parse` turns into its recovery record. Sharing the
//! recorder means the two backends cannot disagree about what makes a tier
//! damaged, so the health of a model cannot depend on which backend built it.
//!
//! A recorded recovery and its error finding are one fact:
//! every route that taints parse health takes a [`RecoveryFinding`], and a
//! parser can make one only by reporting an error-severity diagnostic,
//! through [`RecoveryFinding::report`] or through a [`TierFindings`]
//! recorder. Inside this module, the [`ParseFindings`] sweep makes one for
//! each error it has already forwarded, and a unit-test constructor exists
//! under `cfg(test)`. So a parser cannot record a recovery it did not report.

use std::sync::atomic::{AtomicBool, Ordering};

use super::{ErrorSink, ParseError, Severity};

/// Proof that an error-severity diagnostic was reported for a parser's
/// recovery: what every parse-health taint takes.
///
/// Made only by reporting an error, through [`Self::report`] or a
/// [`TierFindings`] recorder, so a recovery recorded with no error finding
/// is unrepresentable. The proof is that the error reached a sink, not that
/// a particular product kept it: parse admission still refuses a product
/// whose model records a recovery while its diagnostics hold no error
/// ([`crate::ParseRefusal::UnreportedRecovery`]), which is how a
/// hand-assembled product with its diagnostics dropped is caught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct RecoveryFinding(());

impl RecoveryFinding {
    /// Report `error` into `errors`. Returns the proof when the diagnostic is
    /// an error; a warning is not a recovery, so it gives none.
    pub fn report<S: ErrorSink + ?Sized>(errors: &S, error: ParseError) -> Option<Self> {
        let finding = error.is_error().then_some(Self(()));
        errors.report(error);
        finding
    }

    /// Report a tool failure at `location` (a parser's own defect, such as
    /// a line it could neither keep nor report): an
    /// [`super::ErrorCode::InternalError`], which is always an error, so the
    /// proof always comes back.
    pub fn report_tool_failure<S: ErrorSink + ?Sized>(
        errors: &S,
        location: impl Into<crate::Location>,
        message: impl Into<String>,
    ) -> Self {
        let location = location.into();
        errors.report(ParseError::at_location(
            super::ErrorCode::InternalError,
            location,
            message,
        ));
        Self(())
    }

    /// Report `error` as the reason a parser refused a value (a line it
    /// keeps no tier for), and return the proof the refusal carries.
    ///
    /// A refusal is a recovery, so its reason must be an error. Should
    /// `error` be a warning, the parser refused a value on a warning, which
    /// is its own defect: the warning is reported as given and a tool
    /// failure beside it, at the warning's location, so the refusal still
    /// carries a reported error.
    pub fn report_refusal<S: ErrorSink + ?Sized>(errors: &S, error: ParseError) -> Self {
        let location = error.location;
        match Self::report(errors, error) {
            Some(finding) => finding,
            None => {
                errors.report(ParseError::at_location(
                    super::ErrorCode::InternalError,
                    location,
                    "a parser refused a value on a warning, with no error reported",
                ));
                Self(())
            }
        }
    }

    /// A finding for the model crate's own unit tests of the taint algebra,
    /// which report nothing.
    #[cfg(test)]
    pub(crate) const fn for_unit_test() -> Self {
        Self(())
    }
}

/// Whether lowering one tier reported an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum TierParse {
    /// No error-severity diagnostic came from this tier's lowering.
    Clean,
    /// The tier's lowering reported at least one error: the proof a taint
    /// takes.
    Damaged(RecoveryFinding),
}

impl TierParse {
    /// The error finding a damaged tier carries.
    #[must_use]
    pub const fn finding(self) -> Option<RecoveryFinding> {
        match self {
            Self::Damaged(finding) => Some(finding),
            Self::Clean => None,
        }
    }

    /// The no-cascade rule, in one place for every fragment refusal on both
    /// backends: run `report` (a diagnostic only a later check knows, such
    /// as a fragment's shape or its recovery nodes) only when this parse
    /// reported no error. After an error, what the later check would find
    /// is that error's consequence, and a second diagnostic would be a
    /// cascade.
    ///
    /// Only for consequences: a distinct caller defect (two utterances
    /// given where one is expected) is reported whatever the parse
    /// reported, never through this.
    pub fn report_consequence(self, report: impl FnOnce()) {
        match self {
            Self::Clean => report(),
            Self::Damaged(_) => {}
        }
    }
}

/// Forward a tier's diagnostics to the caller's sink while recording whether
/// any was an error. Lowering owns the recorder until [`TierFindings::finish`].
pub struct TierFindings<'sink, S: ?Sized> {
    errors: &'sink S,
    // Atomic because `ErrorSink::report` takes `&self` and sinks are `Sync`.
    damaged: AtomicBool,
}

impl<'sink, S: ?Sized> TierFindings<'sink, S> {
    /// Start recording one tier's lowering into `errors`.
    pub const fn new(errors: &'sink S) -> Self {
        Self {
            errors,
            damaged: AtomicBool::new(false),
        }
    }

    fn record(&self, severity: Severity) {
        match severity {
            Severity::Error => self.damaged.store(true, Ordering::Relaxed),
            Severity::Warning => {}
        }
    }

    /// What the lowering has reported so far, while it goes on.
    fn so_far(&self) -> TierParse {
        if self.damaged.load(Ordering::Relaxed) {
            TierParse::Damaged(RecoveryFinding(()))
        } else {
            TierParse::Clean
        }
    }

    /// End the tier's lowering and return what it reported.
    pub fn finish(self) -> TierParse {
        if self.damaged.into_inner() {
            TierParse::Damaged(RecoveryFinding(()))
        } else {
            TierParse::Clean
        }
    }
}

impl<S: ErrorSink + ?Sized> TierFindings<'_, S> {
    /// The proof a refusal carries, for a lowering that keeps no value at
    /// `location` after a step that reported its reason into this recorder
    /// and returned nothing to carry it (a rejected body, a missing node).
    ///
    /// When the recorder has seen an error, that error is the reason. When it
    /// has seen none, the lowering refused a value with nothing reported,
    /// its own defect: a tool failure saying so (`message`) is reported now,
    /// so a refused line never leaves silently.
    pub fn refusal(
        &self,
        location: impl Into<crate::Location>,
        message: impl Into<String>,
    ) -> RecoveryFinding {
        if self.damaged.load(Ordering::Relaxed) {
            RecoveryFinding(())
        } else {
            RecoveryFinding::report_tool_failure(self, location, message)
        }
    }
}

impl<S: ErrorSink + ?Sized> ErrorSink for TierFindings<'_, S> {
    fn report(&self, error: ParseError) {
        self.record(error.severity());
        self.errors.report(error);
    }

    fn report_ref(&self, error: &ParseError) {
        self.record(error.severity());
        self.errors.report_ref(error);
    }
}

/// The sink a parser backend lowers one fragment into (a header, a main
/// tier, a dependent tier, a word): the caller's sink, behind a recorder of
/// whether any reported diagnostic was an error.
///
/// There is no public constructor. The only maker is
/// `FragmentFindings::admit`, which [`crate::ChatParser`] runs around
/// every fragment lowering of every backend ([`crate::ParserBackend`]), so a
/// backend never holds the caller's own sink while it lowers a fragment, and
/// what it returns is judged by what it reported, not by what it says. A
/// lowering that recovered and reported nothing is not caught here; the
/// lowerings report every diagnostic, and the one recovery a lowering can
/// receive from elsewhere, a wrapped whole-file parse's, is checked by
/// [`Self::single_utterance`].
///
/// A fragment has no enclosing model to hold a recovery record (unlike a
/// whole-file parse, whose read-only [`crate::LenientChatFile`] does), so a
/// fragment whose lowering reported an error has no honest clean form: the
/// admission refuses it, and the error itself has already reached the
/// caller's sink.
pub struct FragmentFindings<'sink, S: ?Sized>(TierFindings<'sink, S>);

impl<'sink, S: ErrorSink + ?Sized> FragmentFindings<'sink, S> {
    /// Lower one fragment with `errors` as its sink, then admit the value:
    /// a value is handed back only when the lowering reported no
    /// error-severity diagnostic. A value lowered past a reported error is
    /// recovered content and is refused; its errors are in `errors` already,
    /// so the refusal reports nothing more. Warnings do not refuse.
    pub(crate) fn admit<T>(
        errors: &'sink S,
        lower: impl FnOnce(&Self) -> crate::ParseOutcome<T>,
    ) -> crate::ParseOutcome<T> {
        let findings = Self(TierFindings::new(errors));
        let outcome = lower(&findings);
        match (findings.0.finish(), outcome) {
            (TierParse::Clean, outcome) => outcome,
            (TierParse::Damaged(_), _) => crate::ParseOutcome::Rejected,
        }
    }

    /// The one utterance of a whole-file parse this lowering ran over its
    /// fragment, whether or not the parse recovered.
    ///
    /// A recovered parse needs no refusal here: the parse reported the error
    /// behind each recovery into this admission, which therefore refuses
    /// whatever the lowering returns. Should a parse hold a recovery it
    /// reported nowhere, a tool failure is reported here, so the admission
    /// refuses it all the same; the utterance never reaches the caller.
    ///
    /// # Errors
    ///
    /// [`crate::UtteranceCardinalityError`] when the parse holds no
    /// utterance, or more than one.
    pub fn single_utterance(
        &self,
        file: crate::LenientChatFile,
    ) -> Result<crate::SingleUtterance<'_>, crate::UtteranceCardinalityError> {
        if file.first_recovery().is_some() && !self.0.damaged.load(Ordering::Relaxed) {
            let _ = RecoveryFinding::report_tool_failure(
                self,
                crate::Location::Unlocated,
                "A fragment parse holds a recovery it reported no error for",
            );
        }
        crate::SingleUtterance::from_fragment_parse(file, std::marker::PhantomData)
    }
}

impl<S: ErrorSink + ?Sized> FragmentFindings<'_, S> {
    /// Refuse the fragment for a reason only this lowering knows (its shape:
    /// no utterance, two tiers, a value the grammar would not read).
    ///
    /// `reason` is reported only when the lowering has reported no error:
    /// after one, the shape is that error's consequence and a second
    /// diagnostic would be a cascade. Either way the caller's sink holds an
    /// error for the refusal. `reason` is in `source`'s coordinates and is
    /// placed in the caller's by `source`, into this admission: the sink is
    /// derived from the admission itself, so no refusal can be reported
    /// somewhere the admission does not see.
    pub fn refuse<T>(
        &self,
        source: crate::FragmentSource<'_>,
        reason: ParseError,
    ) -> crate::ParseOutcome<T> {
        self.0.so_far().report_consequence(|| {
            let _ = RecoveryFinding::report_refusal(&source.error_sink(self), reason);
        });
        crate::ParseOutcome::Rejected
    }
}

impl<S: ErrorSink + ?Sized> ErrorSink for FragmentFindings<'_, S> {
    fn report(&self, error: ParseError) {
        self.0.report(error);
    }

    fn report_ref(&self, error: &ParseError) {
        self.0.report_ref(error);
    }
}

/// Forward a whole-file parse's diagnostics to the caller's sink while
/// keeping where each error stands, so that no reported error is left
/// without a recovery record in the model.
///
/// A parser reports an error and keeps the model lenient; the model is the
/// only thing that crosses JSON, so an error the model does not record is
/// one JSON import cannot see, and the file imports as valid CHAT. Each
/// backend records its own recoveries where it makes them (a tainted tier,
/// a recorded header, an unreadable line); this recorder is the backstop
/// for every error neither placed.
///
/// There is no public constructor: a backend gets a recorder only through
/// [`ParseFindings::parse`], which runs the whole parse against it and
/// records every reported error on the product before returning it, so no
/// backend can record later or never. Opening one takes the backend's
/// [`crate::ParserBackend::FunnelKey`], which only that backend's crate can
/// make, so a caller of a backend cannot open that backend's parse and mint
/// parsed provenance ([`ParseFunnel`]) for tiers it assembled. This is not a
/// seal: [`crate::ParserBackend`] is a public trait, and Rust has no friend
/// crates, so no seal could admit the two backend crates and refuse a third.
/// A crate that writes a whole backend of its own, with any key (`()`
/// included), can open a parse; that is deliberate misuse in plain view, an
/// accepted residual. Each
/// backend's entry functions (the Tree-sitter line lowering, re2c's file
/// parse and model conversion) take `&ParseFindings<'_, S>`, so the closure
/// cannot hand them the caller's outer sink in its place.
pub struct ParseFindings<'sink, S: ?Sized> {
    errors: &'sink S,
    // A mutex because `ErrorSink` requires `Sync` (sinks are shared with
    // parallel validation), so a non-`Sync` cell cannot implement it. The
    // lock is uncontended: one parse reports from one thread.
    reported: std::sync::Mutex<Vec<ReportedError>>,
}

/// What one reported error-severity diagnostic says about where it stands.
#[derive(Clone, Copy, Debug)]
enum ReportedError {
    /// An invalidity at a source range: recorded on the line it overlaps.
    Located(crate::Span),
    /// An invalidity the parser could not place: recorded on the file.
    Unlocated,
    /// The tool failed (a diagnostic of kind
    /// [`super::DiagnosticKind::InternalFailure`]): a file-level record of
    /// a tool failure, never damage in the line the position happens to
    /// name. The position, if any, only places the record among the lines.
    ToolFailure(Option<crate::Span>),
}

/// A product of a whole-file parse that can hold the parse's records: the
/// document lines, a parse outcome holding them, or lines beside the parser's
/// own residue (a producing tree, a decided plan).
///
/// The funnel hands each back as its [`Self::Lenient`] form, in which the
/// model is a read-only [`crate::LenientChatFile`]: the raw model exists only
/// inside the parse closure, so nothing outside a parse edits one.
pub trait ParseProduct: sealed::Sealed {
    /// The product as the funnel returns it, its model read-only.
    type Lenient;

    /// Finish document interpretation and bind the parse's recorded findings
    /// before releasing the read-only model.
    #[doc(hidden)]
    fn into_lenient(self, reported: ReportedParseErrors) -> Self::Lenient;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for crate::DocumentLines {}
    impl Sealed for crate::ParseOutcome<crate::DocumentLines> {}
    impl<T: super::ParseResidue> Sealed for (crate::DocumentLines, T) {}
}

/// What a backend's whole-file parse hands back beside the model: its own
/// residue (a producing syntax tree, a decided tier plan), meant never to
/// hold a model.
///
/// A backend implements it for its own residue types. The orphan rule keeps
/// every type this crate defines out of the slot directly (a
/// [`crate::ChatFile`], a [`crate::LenientChatFile`], a [`crate::Line`], an
/// utterance), and with it a standard container of one (`Vec<ChatFile>`,
/// `Option<Line>`), since neither the trait nor those types belong to the
/// backend; this crate implements it only for `()`, `Option` and pairs of
/// residue. That keeps the plain mistake out, and no more: a backend's own
/// residue type can hold a model in a field, and the parse closure can carry
/// one out through a capture. Neither is checked; keeping the raw model
/// inside the parse is the backends' discipline, in their own code.
pub trait ParseResidue {}

impl ParseResidue for () {}
impl<A: ParseResidue> ParseResidue for Option<A> {}
impl<A: ParseResidue, B: ParseResidue> ParseResidue for (A, B) {}

impl ParseProduct for crate::DocumentLines {
    type Lenient = crate::LenientChatFile;

    fn into_lenient(self, reported: ReportedParseErrors) -> Self::Lenient {
        crate::LenientChatFile::recorded(self, reported)
    }
}

impl ParseProduct for crate::ParseOutcome<crate::DocumentLines> {
    type Lenient = crate::ParseOutcome<crate::LenientChatFile>;

    fn into_lenient(self, reported: ReportedParseErrors) -> Self::Lenient {
        self.map(|lines| lines.into_lenient(reported))
    }
}

impl<T: ParseResidue> ParseProduct for (crate::DocumentLines, T) {
    type Lenient = (crate::LenientChatFile, T);

    fn into_lenient(self, reported: ReportedParseErrors) -> Self::Lenient {
        (self.0.into_lenient(reported), self.1)
    }
}

impl<'sink, S: ErrorSink + ?Sized> ParseFindings<'sink, S> {
    /// Run one whole-file parse of backend `B` with `errors` as its sink,
    /// then record every error it reported on the model it produced: the
    /// only route to a recorder, and the only maker of a
    /// [`crate::LenientChatFile`], which is what the model leaves the parse
    /// as. See [`ReportedParseErrors`] for the placement rules.
    ///
    /// `key` is the backend's [`crate::ParserBackend::FunnelKey`], which only
    /// the backend's own crate can make: opening a parse is the backend's
    /// act, and a caller of the backend cannot. A crate that implements a
    /// whole backend of its own picks its own key, so this is not a seal
    /// against a third backend (see [`ParseFindings`]).
    pub fn parse<B: crate::ParserBackend + ?Sized, P: ParseProduct>(
        key: B::FunnelKey,
        errors: &'sink S,
        parse: impl FnOnce(&Self) -> P,
    ) -> P::Lenient {
        let _: B::FunnelKey = key;
        Self::run(errors, parse)
    }

    /// [`Self::parse`] for this crate's own unit tests, which have no
    /// backend to hold a key.
    #[cfg(test)]
    pub(crate) fn parse_for_unit_test<P: ParseProduct>(
        errors: &'sink S,
        parse: impl FnOnce(&Self) -> P,
    ) -> P::Lenient {
        Self::run(errors, parse)
    }

    fn run<P: ParseProduct>(errors: &'sink S, parse: impl FnOnce(&Self) -> P) -> P::Lenient {
        let findings = Self {
            errors,
            reported: std::sync::Mutex::new(Vec::new()),
        };
        let product = parse(&findings);
        let reported = ReportedParseErrors(
            findings
                .reported
                .into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        product.into_lenient(reported)
    }

    fn record(&self, error: &ParseError) {
        let entry = match (super::kind_of(error.code), error.location.span()) {
            (super::DiagnosticKind::InternalFailure, span) => ReportedError::ToolFailure(span),
            (
                super::DiagnosticKind::Invalidity
                | super::DiagnosticKind::Unmodeled
                | super::DiagnosticKind::Deprecation
                | super::DiagnosticKind::Style,
                span,
            ) => match error.severity() {
                Severity::Warning => return,
                Severity::Error => span.map_or(ReportedError::Unlocated, ReportedError::Located),
            },
        };
        self.reported
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(entry);
    }
}

/// Proof that its holder lowers inside a whole-file parse
/// ([`ParseFindings::parse`]): the one thing a parser needs to mark an
/// utterance it built as parsed ([`Self::finish_utterance`]), so parsed
/// provenance, `Clean` above all, is never minted on tiers no parse lowered.
///
/// Made only from a [`ParseFindings`] ([`FunnelSink::funnel`]) and bound to
/// its borrow, so a proof cannot outlive the parse whose sweep records every
/// error it reported on the product. A tier lowered apart from its
/// utterance (a deferred word tier) joins it inside the parse, before the
/// utterance is finished, so no tier leaves a parse to be placed after it.
///
/// [`ParseFindings::parse`] takes the backend's
/// [`crate::ParserBackend::FunnelKey`], which only the backend's crate can
/// make, so outside the two backends no code can hold a funnel, and so none
/// can finish an utterance as parsed or append a tier to one.
#[derive(Clone, Copy, Debug)]
pub struct ParseFunnel<'parse>(std::marker::PhantomData<&'parse ()>);

impl ParseFunnel<'_> {
    /// Finish a parser's utterance: its tiers carry what lowering them
    /// recorded, and the utterance is observed as parsed. Takes the
    /// parser-side [`crate::model::LoweredTiers`], whose dependent tiers
    /// only the one attach policy adds, never authored tiers.
    #[must_use]
    pub fn finish_utterance(self, tiers: crate::model::LoweredTiers) -> crate::model::Utterance {
        let mut utterance = crate::model::Utterance::from(tiers.into_tiers());
        utterance.finish_parse();
        utterance
    }

    /// Append one dependent tier this parse lowered to an utterance it
    /// finished (a recovered tier adjacent to it): the one route that adds
    /// a tier to a finished utterance. A parsed utterance is observed as
    /// parsed again, with the tier; any other provenance is withdrawn, so
    /// unknown or constructed provenance is never upgraded to a parse and a
    /// construction check never vouches for a tier it did not see.
    #[must_use]
    pub fn append_parsed_tier(
        self,
        utterance: Box<crate::model::Utterance>,
        entry: crate::model::DependentTierEntry,
    ) -> Box<crate::model::Utterance> {
        utterance.append_parsed_tier(entry)
    }

    /// A proof for the model crate's own unit tests of provenance, which
    /// run no parse.
    #[cfg(test)]
    pub(crate) const fn for_unit_test() -> ParseFunnel<'static> {
        ParseFunnel(std::marker::PhantomData)
    }
}

/// A sink that is a whole-file parse's [`ParseFindings`], or forwards to
/// one: the bound a lowering takes when it finishes utterances, so it can
/// do so only inside the parse.
pub trait FunnelSink: ErrorSink {
    /// The proof that this sink's parse is in progress.
    fn funnel(&self) -> ParseFunnel<'_>;
}

impl<S: ErrorSink + ?Sized> FunnelSink for ParseFindings<'_, S> {
    fn funnel(&self) -> ParseFunnel<'_> {
        ParseFunnel(std::marker::PhantomData)
    }
}

impl<S: FunnelSink + ?Sized> FunnelSink for TierFindings<'_, S> {
    fn funnel(&self) -> ParseFunnel<'_> {
        self.errors.funnel()
    }
}

impl<S: ErrorSink + ?Sized> ErrorSink for ParseFindings<'_, S> {
    fn report(&self, error: ParseError) {
        self.record(&error);
        self.errors.report(error);
    }

    fn report_ref(&self, error: &ParseError) {
        self.record(error);
        self.errors.report_ref(error);
    }
}

/// Where each error a whole-file parse reported stands: made only inside
/// [`ParseFindings::parse`], so every entry is an error that reached a sink,
/// which is what lets the sweep make the [`RecoveryFinding`] each record
/// takes.
///
/// Placement, in `ReportedParseErrors::record_on_file`:
/// - a tool failure is a file-level record of a tool failure
///   ([`crate::model::FileRecovery::ToolFailure`]);
/// - an unlocated invalidity, or a located one in a file with no located
///   line, is a file-level record of an unplaced error
///   ([`crate::model::FileRecovery::UnplacedError`]);
/// - a located one is recorded on every line whose source extent it
///   overlaps (half-open; a zero-width error is a point, inside a line
///   from its start through its end, and a point at one line's end and the
///   next one's start is the ending line's); one that overlaps no line
///   (between two lines, or after `@End`) is recorded on the line before
///   it, or the first line.
///
/// Recording only joins: a recorded header or an unreadable line keeps its
/// own record, and an utterance adds the error to the tiers it lies in
/// whatever they record already. Within an utterance the same rules place
/// the error (by its `Placement`): one overlapping a dependent tier records a
/// recovery in each tier it overlaps (its domain, or no domain for a
/// free-text or custom tier); one overlapping the main tier taints the main
/// tier as well; one in no kept tier but inside a region the parser
/// recorded as unheld (a dropped tier, an unrecognized stretch, adjacent
/// recovery) stands on that record, in that record's domains; and one in
/// no tier and no recorded region taints the main tier.
#[must_use]
pub struct ReportedParseErrors(Vec<ReportedError>);

impl ReportedParseErrors {
    /// Record every error on the lines it lies in, and those no line holds
    /// as one file-level record line ([`crate::Line::Record`]): placed
    /// before the first line a located tool failure lies in or after, else
    /// first, and never after `@End`, so it travels with the lines.
    ///
    /// The record is a line of the model with no source line, so on a parse
    /// that records one, every model line after it sits one index later
    /// than its source line's position among the lines: model line indices
    /// (and the `lines[i]` paths of refusals) count the record.
    pub(crate) fn record_on_file(self, file: &mut crate::ChatFile) {
        use crate::model::FileRecovery;
        if self.0.is_empty() {
            return;
        }
        // The located lines, by start: (extent, index into `lines`). Lines
        // of one file do not overlap, so the order by start is also the
        // order by end, which the binary searches below rely on.
        let mut located: Vec<(crate::Span, usize)> = file
            .lines()
            .iter()
            .enumerate()
            .filter_map(|(index, line)| line_extent(line).map(|extent| (extent, index)))
            .collect();
        located.sort_by_key(|(extent, _)| extent.start());
        // The file-level record, and the line it goes before.
        let mut record: Option<(FileRecovery, usize)> = None;
        let mut join = |recovery: FileRecovery, at: Option<usize>| {
            record = Some(match record {
                Some((recorded, position)) => (
                    FileRecovery::joined(Some(recorded), recovery),
                    at.map_or(position, |at| at.min(position)),
                ),
                None => (recovery, at.unwrap_or(0)),
            });
        };
        for entry in self.0 {
            let span = match entry {
                ReportedError::ToolFailure(span) => {
                    let at = span.map(|span| {
                        located
                            .iter()
                            .find(|(extent, _)| extent.end() >= span.start())
                            .map_or(file.lines().len(), |(_, index)| *index)
                    });
                    join(FileRecovery::ToolFailure, at);
                    continue;
                }
                ReportedError::Unlocated => {
                    join(FileRecovery::UnplacedError, None);
                    continue;
                }
                ReportedError::Located(span) => span,
            };
            let hits = overlapping(&located, span);
            if hits.is_empty() {
                // Between lines or after the last: the line before it, or
                // the first line; no line at all leaves a file record.
                let before = located
                    .partition_point(|(extent, _)| extent.start() <= span.start())
                    .checked_sub(1)
                    .or_else(|| (!located.is_empty()).then_some(0))
                    .map(|position| located[position].1);
                match before {
                    Some(index) => {
                        record_on_line(&mut file.lines_mut().as_mut_slice()[index], span)
                    }
                    None => join(FileRecovery::UnplacedError, None),
                }
                continue;
            }
            for (_, index) in hits {
                record_on_line(&mut file.lines_mut().as_mut_slice()[*index], span);
            }
        }
        if let Some((recovery, position)) = record {
            // Never after `@End`: a line past it, or a failure at the end of
            // the input, puts the record just before `@End`, so the file's
            // closing header stays last.
            let end = file.lines().iter().rposition(|line| {
                matches!(line, crate::Line::Header(header) if matches!(header.header(), crate::Header::End))
            });
            let position = end.map_or(position, |end| position.min(end));
            file.lines_mut().insert(
                position,
                crate::Line::Record(crate::model::FileRecordLine::new(recovery)),
            );
        }
    }
}

/// Whether `extent` holds `span`. A zero-width span is a point, which lies
/// in an extent from its start through its end inclusive, so a point at a
/// tier's or line's end is inside it. A nonempty span overlaps half-open,
/// with a zero-width extent counted as the one byte at its offset.
fn holds(extent: crate::Span, span: crate::Span) -> bool {
    match span.is_empty() {
        true => extent.start() <= span.start() && span.start() <= extent.end(),
        false => one_byte_at_least(extent).overlaps(span),
    }
}

/// The entries of `located` (sorted by start, not overlapping, so also by
/// end) that hold `span`, found by binary search for the first candidate.
/// A point that is one entry's end and the next one's start is the ending
/// entry's only.
fn overlapping(located: &[(crate::Span, usize)], span: crate::Span) -> &[(crate::Span, usize)] {
    // Entries wholly before the span: monotone over the sorted entries.
    let wholly_before = |extent: crate::Span| match span.is_empty() {
        true => extent.end() < span.start(),
        false => one_byte_at_least(extent).end() <= span.start(),
    };
    let first = located.partition_point(|(extent, _)| wholly_before(*extent));
    let mut last = first;
    while let Some(&(extent, _)) = located.get(last) {
        if !holds(extent, span) {
            break;
        }
        last += 1;
        if span.is_empty() && extent.end() == span.start() {
            break;
        }
    }
    &located[first..last]
}

/// `span`, widened to one byte when it is empty, so an empty extent still
/// occupies its offset.
fn one_byte_at_least(span: crate::Span) -> crate::Span {
    crate::Span::new(span.start(), span.end().max(span.start().saturating_add(1)))
}

/// The source extent of a line: an utterance from its main tier's start to
/// the end of its last tier.
fn line_extent(line: &crate::Line) -> Option<crate::Span> {
    match line {
        crate::Line::Utterance(utterance) => {
            let main = utterance.main.location.span()?;
            let end = utterance
                .dependent_tiers
                .iter()
                .filter_map(|entry| entry.location().span())
                .map(|span| span.end())
                .fold(main.end(), usize::max);
            Some(crate::Span::new(main.start(), end))
        }
        crate::Line::Header(header) => header.location().span(),
        crate::Line::Unreadable(line) => line.location().span(),
        crate::Line::Record(_) => None,
    }
}

/// Where one reported error lies within an utterance, which decides what
/// records it. Closed, so every case says what it taints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// Inside the main tier (and in any dependent tier it straddles into):
    /// the main tier records it, and so does each such tier.
    InMain,
    /// Inside one or more kept dependent tiers and not the main tier: each
    /// records it in its own domain.
    InTiers,
    /// In no kept tier, inside a region the parser recorded as a recovery
    /// no kept tier holds ([`crate::model::UnheldRecovery`]): that record
    /// stands for it, in its own domains, and nothing more is tainted. A
    /// dropped tier's error taints only the dropped tier's domain.
    InUnheld,
    /// In no kept tier and no recorded region: between the utterance's
    /// tiers, or after them. The main tier records it, since nothing says
    /// which domain the damage belongs to.
    BetweenTiers,
}

impl Placement {
    /// Where the error at `span` lies in `utterance`. A kept tier comes
    /// first: a region recorded as unheld stands for an error only where no
    /// kept tier holds it.
    fn of(utterance: &crate::model::Utterance, span: crate::Span) -> Self {
        let in_tier =
            |location: crate::Location| location.span().is_some_and(|tier| holds(tier, span));
        match (
            in_tier(utterance.main.location),
            utterance
                .dependent_tiers
                .iter()
                .any(|entry| in_tier(entry.location())),
            utterance.main.unheld_holds(|region| holds(*region, span)),
        ) {
            (true, _, _) => Self::InMain,
            (false, true, _) => Self::InTiers,
            (false, false, true) => Self::InUnheld,
            (false, false, false) => Self::BetweenTiers,
        }
    }

    /// Whether the dependent tiers the error at `span` lies in record it.
    const fn reaches_dependents(self, span: crate::Span) -> bool {
        match self {
            // An error inside the main tier records on a dependent tier
            // only when it straddles into one: a point there (one at the
            // main tier's end above all) is the main tier's alone.
            Self::InMain => !span.is_empty(),
            Self::InTiers => true,
            Self::InUnheld | Self::BetweenTiers => false,
        }
    }

    /// Whether the main tier records the error.
    const fn taints_main(self) -> bool {
        match self {
            Self::InMain | Self::BetweenTiers => true,
            Self::InTiers | Self::InUnheld => false,
        }
    }
}

/// Record one reported error at `span` on `line`. An utterance records it
/// where it lies ([`Placement`]); a header or unreadable line that records
/// a recovery already stands as it is.
fn record_on_line(line: &mut crate::Line, span: crate::Span) {
    let found = RecoveryFinding(());
    match line {
        crate::Line::Utterance(utterance) => {
            // Recording only joins, so an error is recorded even when a
            // tier of the utterance holds a record already: a main-tier
            // error beside a recovered `%mor` still taints the main tier.
            let placement = Placement::of(utterance, span);
            if placement.reaches_dependents(span) {
                utterance.record_dependent_recovery(found, |entry| {
                    entry
                        .location()
                        .span()
                        .is_some_and(|tier| holds(tier, span))
                });
            }
            if placement.taints_main() {
                utterance.record_main_recovery(found);
            }
        }
        crate::Line::Header(header) => header.record(found),
        // Refused whole already: the line is its own record.
        crate::Line::Unreadable(_) | crate::Line::Record(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::ReportedParseErrors;
    use crate::model::{ChatFile, FileRecovery, Header, Line, TranscriptName};
    use crate::{ErrorCode, ErrorSink, ParseError, ParseFindings, Span};

    /// Guards: a parse whose errors no line holds (one located tool failure, one unlocated
    ///   error) records them as a file-level record line, and that record survives every
    ///   whole-file route: editing access and parse admission refuse the parse, its JSON is
    ///   refused on import, and a copy of all its lines is refused by JSON import and by
    ///   construction validation. Copying the lines once left the record behind and rebuilt a
    ///   clean file.
    /// Kind: contract
    /// Not a type: the record is a line, so a copy of the lines carries it by construction;
    ///   what remains is that the sweep places the record among the lines and that every
    ///   admission refuses a file holding one, which only running each route shows.
    /// State: none, a hand-built model of two located headers run through the funnel.
    /// Concurrency: none, the parse owns its sink and model.
    #[test]
    fn a_file_level_record_travels_with_the_lines() {
        let errors = crate::ErrorCollector::new();
        let lines = [
            Line::header(Span::new(0, 6), Header::Utf8),
            Line::header(Span::new(6, 13), Header::Begin),
            Line::header(Span::new(13, 18), Header::End),
        ];
        let parsed = ParseFindings::parse_for_unit_test(&errors, |findings| {
            findings.report(ParseError::internal("a tool fault", Span::new(8, 9)));
            findings.report(ParseError::at_location(
                ErrorCode::UnparsableContent,
                crate::DiagnosticLocation::Unlocated,
                "an error with no position",
            ));
            lines.into_iter().collect::<crate::DocumentLines>()
        });
        // One record, placed before the line the tool failure lies in, and
        // naming the tool failure (which outranks the unplaced error).
        assert_eq!(parsed.lines().len(), 4);
        assert!(matches!(
            &parsed.lines()[1],
            Line::Record(record) if record.recovery() == FileRecovery::ToolFailure
        ));
        assert_eq!(parsed.file_recovery(), Some(FileRecovery::ToolFailure));

        let name = TranscriptName::Anonymous;
        let json = serde_json::to_string(&parsed).map_err(|e| e.to_string());
        assert!(json.as_ref().is_ok_and(|json| {
            matches!(
                crate::validation::ValidChatFile::from_json(json, name),
                Err(crate::validation::JsonImportRefusal::Recovered(_))
            )
        }));
        let copy = ChatFile::new(parsed.lines().to_vec());
        let copied_json = serde_json::to_string(&copy).map_err(|e| e.to_string());
        assert!(copied_json.as_ref().is_ok_and(|json| {
            matches!(
                crate::validation::ValidChatFile::from_json(json, name),
                Err(crate::validation::JsonImportRefusal::Recovered(_))
            )
        }));
        assert!(
            copy.validate_construction(
                crate::validation::RuleSelection::new(),
                &crate::NullErrorSink,
                name
            )
            .is_err()
        );
        assert!(
            crate::ErrorFreeChatFile::admit(crate::ParseProduct::Built {
                file: parsed.clone(),
                diagnostics: errors.into_vec(),
            })
            .is_err()
        );
        assert!(parsed.into_editable().is_err());
    }

    /// Guards: a file-level record line is never placed after `@End`: a tool failure past the
    ///   last line (at the end of the input) puts the record just before `@End`, so the closing
    ///   header stays last and the model still writes as a file that ends where CHAT ends. The
    ///   placement once put such a record after the last line.
    /// Kind: policy
    /// Not a type: where the record goes depends on the located failure's run-time span against
    ///   the lines' extents; a closing slot type would still need this placement.
    /// State: none, a hand-built model of three located headers run through the funnel.
    /// Concurrency: none, one test-local collector and model, nothing shared.
    #[test]
    fn a_file_level_record_stays_before_the_closing_end() {
        let errors = crate::ErrorCollector::new();
        let parsed = ParseFindings::parse_for_unit_test(&errors, |findings| {
            findings.report(ParseError::internal(
                "a fault at the end",
                Span::new(18, 18),
            ));
            [
                Line::header(Span::new(0, 6), Header::Utf8),
                Line::header(Span::new(6, 13), Header::Begin),
                Line::header(Span::new(13, 17), Header::End),
            ]
            .into_iter()
            .collect::<crate::DocumentLines>()
        });
        let kinds: Vec<_> = parsed
            .lines()
            .iter()
            .map(|line| match line {
                Line::Header(header) => Some(header.header().clone()),
                Line::Record(_) | Line::Utterance(_) | Line::Unreadable(_) => None,
            })
            .collect();
        assert_eq!(
            kinds,
            [
                Some(Header::Utf8),
                Some(Header::Begin),
                None,
                Some(Header::End)
            ]
        );
        assert!(matches!(
            &parsed.lines()[2],
            Line::Record(record) if record.recovery() == FileRecovery::ToolFailure
        ));
    }

    /// Guards: a fragment parse whose wrapped whole-file model holds a recovery that no error
    ///   reached the fragment admission for is still refused, with a tool failure reported, so
    ///   the one utterance taken from it never reaches the caller. Both backends' utterance
    ///   fragments used to refuse a recovered parse themselves; that check now lives only here.
    /// Kind: policy
    /// Not a type: a recovery record and the admission's error flag are two facts joined only
    ///   at run time (the parse that made the record reported into some sink); a test of the
    ///   join is what remains.
    /// State: none, a hand-built recorded utterance file and an in-memory collector.
    /// Concurrency: none.
    #[test]
    fn an_unreported_recovery_in_a_fragment_parse_is_refused() {
        let errors = crate::ErrorCollector::new();
        let outcome = admit_single_utterance(&errors, one_utterance_parse(true), None);
        assert!(matches!(outcome, crate::ParseOutcome::Rejected));
        assert!(
            errors
                .into_vec()
                .iter()
                .any(|error| error.code == ErrorCode::InternalError)
        );
    }

    /// A one-utterance parse, its main tier recorded as recovered when
    /// `recovered` is set.
    fn one_utterance_parse(recovered: bool) -> crate::LenientChatFile {
        use crate::model::{MainTier, MainTierLocations, Terminator, Utterance};
        let mut utterance = Utterance::new(MainTier::new(
            MainTierLocations::UNLOCATED,
            "CHI",
            vec![],
            Terminator::Period {
                location: crate::Location::Unlocated,
            },
        ));
        if recovered {
            utterance.record_main_recovery(crate::RecoveryFinding::for_unit_test());
        }
        crate::LenientChatFile::recorded(
            [Line::Utterance(Box::new(utterance))].into_iter().collect(),
            ReportedParseErrors(Vec::new()),
        )
    }

    /// A fragment lowering as both backends write one: report what the
    /// wrapped parse reported (`reported`), then take its one utterance.
    fn admit_single_utterance(
        errors: &crate::ErrorCollector,
        file: crate::LenientChatFile,
        reported: Option<ParseError>,
    ) -> crate::ParseOutcome<crate::model::Utterance> {
        super::FragmentFindings::admit(errors, |findings| {
            if let Some(error) = reported {
                findings.report(error);
            }
            match findings.single_utterance(file) {
                Ok(single) => single
                    .interpret_omissions(&crate::FragmentSemanticContext::new())
                    .map_or(crate::ParseOutcome::Rejected, crate::ParseOutcome::Parsed),
                Err(_) => crate::ParseOutcome::Rejected,
            }
        })
    }

    /// Guards: a fragment parse with no recovery hands its one utterance to the caller with
    ///   nothing reported, and a recovered parse whose error the lowering reported is refused
    ///   on that error alone, with no tool failure beside it. The tool-failure backstop in
    ///   `single_utterance` must not fire for a recovery that was reported, or every recovered
    ///   utterance fragment would also blame the tool.
    /// Kind: policy
    /// Not a type: the backstop joins a recovery record with the admission's run-time error
    ///   flag; which of the two cases a parse is in is known only after it ran.
    /// State: none, hand-built one-utterance files and in-memory collectors.
    /// Concurrency: none.
    #[test]
    fn a_reported_or_absent_recovery_adds_no_tool_failure() {
        let errors = crate::ErrorCollector::new();
        let outcome = admit_single_utterance(&errors, one_utterance_parse(false), None);
        assert!(matches!(outcome, crate::ParseOutcome::Parsed(_)));
        assert!(errors.into_vec().is_empty());

        let errors = crate::ErrorCollector::new();
        let reported = ParseError::at_location(
            ErrorCode::UnparsableContent,
            crate::Location::Unlocated,
            "the wrapped parse's error",
        );
        let outcome = admit_single_utterance(&errors, one_utterance_parse(true), Some(reported));
        assert!(matches!(outcome, crate::ParseOutcome::Rejected));
        let codes: Vec<_> = errors.into_vec().into_iter().map(|e| e.code).collect();
        assert_eq!(codes, [ErrorCode::UnparsableContent]);
    }

    /// Guards: a fragment whose lowering reported only warnings is admitted, and each warning
    ///   reaches the caller's sink; a lowering that reported an error is refused. Tree-sitter's
    ///   tier wrapper, header and utterance lowerings once refused a fragment on any diagnostic.
    /// Kind: policy
    /// Not a type: severity is a property of the reported code, read at run time; whether it
    ///   refuses is this admission's policy over that value.
    /// State: none, two in-memory collectors built by the test.
    /// Concurrency: none.
    #[test]
    fn warnings_never_refuse_a_fragment_and_reach_the_caller() {
        let warning = || {
            ParseError::at_location(
                ErrorCode::RedundantExplicitWordLanguage,
                crate::Location::Unlocated,
                "a warning",
            )
        };
        let errors = crate::ErrorCollector::new();
        let outcome = super::FragmentFindings::admit(&errors, |findings| {
            findings.report(warning());
            crate::ParseOutcome::Parsed(())
        });
        assert!(matches!(outcome, crate::ParseOutcome::Parsed(())));
        let reported: Vec<_> = errors.into_vec().into_iter().map(|e| e.code).collect();
        assert_eq!(reported, [ErrorCode::RedundantExplicitWordLanguage]);

        let errors = crate::ErrorCollector::new();
        let outcome = super::FragmentFindings::admit(&errors, |findings| {
            findings.report(warning());
            findings.report(ParseError::at_location(
                ErrorCode::InternalError,
                crate::Location::Unlocated,
                "an error",
            ));
            crate::ParseOutcome::Parsed(())
        });
        assert!(matches!(outcome, crate::ParseOutcome::Rejected));
    }

    /// Guards: a recorded tool failure outranks a recovered line before it when a refusal is
    ///   classified, so the refusal says the tool failed (an internal error) rather than blaming
    ///   the transcript. Recovery classification once ran in line order, and an earlier
    ///   recovered header hid the file-level tool failure behind it.
    /// Kind: policy
    /// Not a type: which of several records a refusal names is this ranking, not a shape.
    /// State: none, a hand-built file of a recorded header followed by a tool-failure record.
    /// Concurrency: none.
    #[test]
    fn a_tool_failure_outranks_an_earlier_recovered_line() {
        use crate::model::{FileRecordLine, HeaderLine};
        let recorded = HeaderLine::parsed(crate::Location::Unlocated, Header::Begin)
            .recorded(crate::RecoveryFinding::for_unit_test());
        let file = crate::LenientChatFile::recorded(
            [
                Line::Header(recorded),
                Line::Record(FileRecordLine::new(FileRecovery::ToolFailure)),
            ]
            .into_iter()
            .collect(),
            ReportedParseErrors(Vec::new()),
        );
        let recovered = file.first_recovery();
        assert_eq!(
            recovered.as_ref().map(crate::RecoveredContent::fault),
            Some(crate::model::RecoveryFault::Tool)
        );
        assert!(recovered.is_some_and(|recovered| {
            recovered.unparsed_line_diagnostic().code == ErrorCode::InternalError
        }));
    }
}
