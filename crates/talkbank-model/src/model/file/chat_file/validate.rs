//! ChatFile-level validation entry points and orchestration.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Media_Header>

use super::ChatFile;
use super::transcript_name::TranscriptName;
use crate::validation::{
    RuleSelection, Validate, ValidationContext, header::preamble::ObservedHeaders,
};
use crate::{ErrorSink, UtteranceIdx};
use crate::{Header, Line};

// File-level header, media and cross-header consistency checks.
mod declarations;
mod media_name;
mod media_timing;
use declarations::{LanguageMembership, TierLanguageScan, check_id_consistency};
use media_timing::{MediaHeaders, MediaLinkage, report_missing_media_timing};

use crate::validation::temporal::SpeakerTimingFindings;

/// What the check sequence does with the file's timing requirements, and what
/// it hands back for them: a linked-media declaration with no timing evidence
/// (the E544 condition) and the speaker timing findings (E362 document order,
/// E701, E704).
///
/// The phase is a type, so each caller receives exactly what its phase
/// produces, and a finding is either reported or handed back, never both and
/// never neither:
///
/// | phase | E544 condition | untimed `unlinked` | speaker timing findings | returns |
/// | --- | --- | --- | --- | --- |
/// | [`CompleteTiming`] | reported | consistent | reported | nothing |
/// | [`RegeneratingTiming`] | handed back | consistent | reported | the declaration |
/// | [`DeferringTiming`] | handed back | handed back (linkage pending) | handed back | all, as [`DeferredTiming`] |
///
/// [`DeferredTiming`]: crate::validation::DeferredTiming
trait TimingPhase {
    /// What the check sequence returns under this phase.
    type Outcome;
    /// Settle the file's timing observations. `media` is the media linkage
    /// disposition (its contradictions, E552 and E752, are reported by every
    /// phase); `speaker_timing` is the one walk's findings; `precodes`
    /// reports the precode findings at their fixed place in the sequence.
    /// `errors` is the sequence's own sink, so a finding cannot go anywhere
    /// else.
    fn settle(
        self,
        media: MediaLinkage<'_>,
        speaker_timing: SpeakerTimingFindings,
        errors: &impl ErrorSink,
        precodes: impl FnOnce(),
    ) -> Self::Outcome;
}

/// Complete admission: every timing requirement is a finding.
struct CompleteTiming;

impl TimingPhase for CompleteTiming {
    type Outcome = ();
    fn settle(
        self,
        media: MediaLinkage<'_>,
        speaker_timing: SpeakerTimingFindings,
        errors: &impl ErrorSink,
        precodes: impl FnOnce(),
    ) {
        speaker_timing.report(errors, || {
            if let Some(location) = media.untimed_declaration(errors) {
                report_missing_media_timing(location, errors);
            }
            precodes();
        });
    }
}

/// Timing regeneration: the declaration is an obligation, not an error.
/// Speaker timing is reported, since regeneration does not touch it.
struct RegeneratingTiming;

impl TimingPhase for RegeneratingTiming {
    type Outcome = Option<crate::Location>;
    fn settle(
        self,
        media: MediaLinkage<'_>,
        speaker_timing: SpeakerTimingFindings,
        errors: &impl ErrorSink,
        precodes: impl FnOnce(),
    ) -> Option<crate::Location> {
        speaker_timing.report(errors, || {
            let untimed = media.untimed_declaration(errors);
            precodes();
            untimed
        })
    }
}

/// Deferral to a successor transform (a structural merge): the untimed
/// declaration (linked, or `unlinked` with its linkage pending) and every
/// speaker timing finding are obligations the successor discharges before
/// its own complete validation.
struct DeferringTiming;

impl TimingPhase for DeferringTiming {
    type Outcome = crate::validation::DeferredTiming;
    fn settle(
        self,
        media: MediaLinkage<'_>,
        speaker_timing: SpeakerTimingFindings,
        errors: &impl ErrorSink,
        precodes: impl FnOnce(),
    ) -> crate::validation::DeferredTiming {
        let media = media.deferred_media(errors);
        precodes();
        crate::validation::DeferredTiming::new(media, speaker_timing.into_findings())
    }
}

/// An original input boundary or a report over a detached model.
#[derive(Clone, Copy, Debug)]
pub(crate) enum DocumentEnd {
    Source(usize),
    Detached,
}

impl DocumentEnd {
    /// Hold a model's text to the lexical rule (E315), once. A model read
    /// from source was admitted before parsing, which is what
    /// [`Self::Source`] records; a detached model (imported from JSON, built
    /// or edited) never had source text checked, so the text it writes is
    /// scanned here. Until 2026-11-27 it was not, and a lenient parse that
    /// reported a control character imported from its JSON as valid CHAT.
    pub(crate) fn admit_text(self, file: &ChatFile, errors: &impl ErrorSink) {
        match self {
            Self::Source(_) => {}
            Self::Detached => crate::validation::report_written_control_characters(file, errors),
        }
    }

    fn offset(self, file: &ChatFile) -> usize {
        match self {
            Self::Source(end) => end,
            Self::Detached => file
                .lines()
                .iter()
                .rev()
                .find_map(|line| line.location().span())
                .map_or(0, |span| span.end()),
        }
    }
}

/// The producing document, its located headers and the context they establish.
struct FileValidation<'source> {
    file: &'source ChatFile,
    end: DocumentEnd,
    headers: ObservedHeaders<'source>,
    media: MediaHeaders<'source>,
    participants: crate::model::participant::join::ParticipantHeaders<'source>,
    context: ValidationContext,
    language_membership: Option<LanguageMembership<'source>>,
}

/// Completed header reporting with the same document and declaration facts.
struct ReportedHeaders<'source> {
    file: &'source ChatFile,
    media: MediaHeaders<'source>,
    context: ValidationContext,
    language_membership: Option<LanguageMembership<'source>>,
}

impl<'source> FileValidation<'source> {
    fn from_file(file: &'source ChatFile, rules: RuleSelection, end: DocumentEnd) -> Self {
        use super::languages::LanguageDeclarationScan;
        use crate::model::participant::join::ParticipantHeaderScan;
        use crate::validation::ConversationMode;

        let mut participants = ParticipantHeaderScan::new();
        let mut languages = LanguageDeclarationScan::new();
        let mut mode = ConversationMode::Standard;
        let mut media = MediaHeaders::default();
        let headers = ObservedHeaders::from_file(file, |header, location| {
            participants.record(header, location);
            languages.record(header);
            media.observe(header, location);
            if let Header::Options { options } = header {
                mode = mode.with_flags(options.iter());
            }
        });
        let participants = participants.finish();
        let languages = languages.finish();
        let context = ValidationContext::builder()
            .with_participant_roster(crate::model::ParticipantRoster::from_declaration(
                participants.declaration(),
            ))
            .with_languages(languages.map(crate::model::DeclaredLanguagesRef::to_owned))
            .with_conversation_mode(mode)
            .with_rules(rules)
            .build();
        Self {
            file,
            end,
            headers,
            media,
            participants,
            context,
            language_membership: languages.ok().map(LanguageMembership::of),
        }
    }
}

/// Shared check sequence run by every complete-document validation.
///
/// Callers differ only in which [`RuleSelection`] built the `context` and in
/// `utterances`, how each utterance is validated; there is one place to add a
/// file-level check, so no two entry points can run different checks.
fn run_validation_checks<P: TimingPhase>(
    scope: FileValidation<'_>,
    errors: &impl crate::ErrorSink,
    name: TranscriptName<'_>,
    timing: P,
    utterances: UtterancePass,
) -> P::Outcome {
    use crate::validation::cross_utterance;

    let mut consistency_findings = crate::ErrorVec::new();
    let scope = scope.report_headers(errors, name, |reference, membership| {
        check_id_consistency(reference, membership, &mut consistency_findings);
    });
    let file = scope.file;
    let context = &scope.context;
    errors.report_vec(consistency_findings);

    // Validate utterances, each in one step of the pass.
    utterances.validate_utterances(file, context, errors);

    // Validate cross-utterance patterns.
    // The file itself: the checks build their own proved sequence from it, so
    // no caller can hand them one assembled some other way.
    cross_utterance::check_cross_utterance_patterns(file, context, errors);

    scope.finish_document_checks(timing, errors)
}

impl ReportedHeaders<'_> {
    /// Consume the header scope to settle the remaining document-wide rules.
    fn finish_document_checks<P: TimingPhase>(
        self,
        timing: P,
        errors: &impl ErrorSink,
    ) -> P::Outcome {
        // Bind each independent rule to this file's header and turn evidence,
        // all observed in the one speaker timing walk. The phase settles the
        // media linkage and speaker timing observations, reporting precodes
        // at their fixed place.
        let mut media = self.media.timing_scan();
        let mut precodes = self.language_membership.as_ref().map(TierLanguageScan::new);
        let speaker_timing =
            crate::validation::temporal::observe_temporal_constraints(self.file, |utterance| {
                media.observe(utterance);
                if let Some(precodes) = &mut precodes {
                    precodes.observe(utterance);
                }
            });
        timing.settle(media.finish(), speaker_timing, errors, || {
            if let Some(precodes) = precodes {
                precodes.report(errors);
            }
        })
    }
}

/// How the check sequence validates the utterances of a file: as they
/// stand, or with the alignment phase's evidence.
///
/// A closed set, matched once. The aligned pass is why validation reads the
/// file only: the alignment phase ([`align_utterances`]) wrote every
/// utterance's derived metadata beforehand and kept each one's Phon findings,
/// which this pass reports with the utterance they belong to.
enum UtterancePass {
    /// Validate the utterances as they stand. Derived alignment metadata is
    /// neither computed nor required; each utterance admits its own Phon
    /// companion tiers.
    AsTheyStand,
    /// Report each utterance with the findings its alignment computed.
    Aligned(AlignedPhon),
}

impl UtterancePass {
    /// Validate every utterance of `file` under `context`.
    fn validate_utterances(
        self,
        file: &ChatFile,
        context: &ValidationContext,
        errors: &impl ErrorSink,
    ) {
        match self {
            Self::AsTheyStand => {
                for utterance in file.utterances() {
                    utterance.validate(context, errors);
                }
            }
            Self::Aligned(phon) => phon.validate(file, context, errors),
        }
    }
}

/// Whether the aligned utterances have enough parse provenance for admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UtteranceCoverage {
    Complete,
    Incomplete,
}

/// The facts observed during one alignment of the file: parse coverage and
/// per-utterance Phon findings in source order. Only this alignment pass can
/// construct them, and the file stays unchanged until validation consumes them.
#[derive(Debug)]
pub(crate) struct AlignedUtterances {
    phon: AlignedPhon,
    coverage: UtteranceCoverage,
}

impl AlignedUtterances {
    pub(crate) const fn coverage(&self) -> UtteranceCoverage {
        self.coverage
    }
}

/// Nonempty results from the alignment pass, in utterance order. An absent
/// position represents a completed Phon admission with no findings.
#[derive(Debug)]
struct AlignedPhon(Vec<(UtteranceIdx, crate::validation::utterance::PhonFindings)>);

impl AlignedPhon {
    fn validate(self, file: &ChatFile, context: &ValidationContext, errors: &impl ErrorSink) {
        let mut pending = self.0.into_iter().peekable();
        for (index, utterance) in file.utterances().enumerate() {
            let position = UtteranceIdx::new(index);
            let findings = pending
                .next_if(|(index, _)| *index == position)
                .map(|(_, findings)| findings);
            utterance.validate_aligned(findings, context, errors);
        }
    }
}

/// Observe parse coverage during alignment when the consumer will issue a verdict.
pub(crate) fn align_for_admission(file: &mut ChatFile) -> AlignedUtterances {
    let mut coverage = UtteranceCoverage::Complete;
    let phon = align_utterances(file, |health| {
        if coverage == UtteranceCoverage::Complete && !health.permits_validation() {
            coverage = UtteranceCoverage::Incomplete;
        }
    });
    AlignedUtterances { phon, coverage }
}

fn align_utterances(
    file: &mut ChatFile,
    mut observe: impl FnMut(crate::model::ParseHealthState),
) -> AlignedPhon {
    let mut phon = Vec::new();
    let mut count = 0;
    for line in file.lines_mut() {
        let Line::Utterance(utterance) = line else {
            continue;
        };
        let (health, findings) = utterance.compute_alignments_carrying();
        observe(health);
        if let Some(findings) = findings {
            phon.push((UtteranceIdx::new(count), findings));
        }
        count += 1;
    }
    tracing::debug!("Computed tier alignments for {count} utterances");
    AlignedPhon(phon)
}

impl<'source> FileValidation<'source> {
    /// Report structural, payload and transcript-name findings before the
    /// complete validation path proceeds to cross-header and utterance rules.
    fn report_headers(
        self,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
        mut on_id: impl FnMut(
            &crate::model::participant::join::IdReference<'source>,
            Option<&LanguageMembership<'source>>,
        ),
    ) -> ReportedHeaders<'source> {
        use crate::validation::header;
        let Self {
            file,
            end,
            headers,
            media,
            participants,
            context,
            language_membership,
        } = self;

        // A source-aware report retains the real EOF even after recovery
        // dropped a tail. Detached edit/JSON models know only their locations.
        header::structure::check_headers(
            &headers,
            errors,
            end.offset(file),
            participants,
            |reference| on_id(reference, language_membership.as_ref()),
        );

        // Validate individual headers.
        let headers = headers.into_locations();
        for (header, location) in &headers {
            header::check_header(header, header::HeaderCheckSite::Document(*location), errors);
        }

        // E531: the `@Media` filename must match the transcript's own name. Runs
        // only when the caller says the transcript HAS a name; `Anonymous` is a
        // deliberate answer, not a missing one (see `transcript_name`).
        if let Some(stem) = name.stem() {
            media.check_filename(stem.as_str(), errors);
        }

        ReportedHeaders {
            file,
            media,
            context,
            language_membership,
        }
    }
}

impl ChatFile {
    /// Run header-only validation and return the derived context.
    ///
    /// The header half of [`Self::report`] (`FileValidation::report_headers`) and nothing
    /// else, so a header rule a report shows is one this shows, plus the
    /// header-derived context that utterance-level checks would read. A
    /// report of the headers, never a verdict. (No in-tree caller but tests.)
    pub fn validate_headers_only(
        &self,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> crate::validation::ValidationContext {
        let report = FileValidation::from_file(self, RuleSelection::new(), DocumentEnd::Detached)
            .report_headers(errors, name, |_, _| {});
        report.context
    }

    /// The complete-document validation of the file as it stands, under a
    /// rule selection.
    fn validate_selected(
        &self,
        rules: RuleSelection,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        end: DocumentEnd,
    ) {
        run_validation_checks(
            FileValidation::from_file(self, rules, end),
            errors,
            name,
            CompleteTiming,
            UtterancePass::AsTheyStand,
        );
    }

    /// The complete-document validation of a file the alignment phase has
    /// just aligned, reporting each utterance with its carried Phon findings,
    /// under a rule selection and a media-timing phase. The one validation
    /// behind every validity proof, and behind every alignment report.
    fn validate_aligned<P: TimingPhase>(
        &self,
        phon: AlignedPhon,
        rules: RuleSelection,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        timing: P,
        end: DocumentEnd,
    ) -> P::Outcome {
        run_validation_checks(
            FileValidation::from_file(self, rules, end),
            errors,
            name,
            timing,
            UtterancePass::Aligned(phon),
        )
    }

    /// Align, then validate the aligned file: the report of a complete
    /// validation, for callers that hold a raw model and want diagnostics,
    /// not a proof.
    fn report_aligned(
        &mut self,
        rules: RuleSelection,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        end: DocumentEnd,
    ) {
        let phon = align_utterances(self, |_| {});
        self.validate_aligned(phon, rules, errors, name, CompleteTiming, end);
    }

    /// Complete validation of an aligned file for a validity proof.
    pub(crate) fn validate_complete(
        &self,
        phon: AlignedUtterances,
        rules: RuleSelection,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        end: DocumentEnd,
    ) {
        self.validate_aligned(phon.phon, rules, errors, name, CompleteTiming, end);
    }

    /// Report every diagnostic under a [`ReportCoverage`](crate::validation::ReportCoverage):
    /// its rules, at its alignment coverage.
    ///
    /// The one public report on a raw model, for a caller that wants
    /// diagnostics and holds no proof (a file with parse errors, a model
    /// mid-repair, `chatter validate --skip-alignment`). A report, never a
    /// verdict: it returns nothing, and a validity proof comes only from
    /// validating an aligned model (`AlignedChatFile`). The entry points it
    /// dispatches to are crate-private, so no caller assembles a second report.
    pub fn report(
        &mut self,
        coverage: crate::validation::ReportCoverage,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
    ) {
        self.report_for(coverage, errors, name, DocumentEnd::Detached);
    }

    pub(crate) fn report_with_end(
        &mut self,
        coverage: crate::validation::ReportCoverage,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        end: usize,
    ) {
        self.report_for(coverage, errors, name, DocumentEnd::Source(end));
    }

    fn report_for(
        &mut self,
        coverage: crate::validation::ReportCoverage,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        end: DocumentEnd,
    ) {
        match coverage.alignment() {
            crate::validation::AlignmentValidation::Structure => {
                self.validate_selected(coverage.rules(), errors, name, end);
            }
            crate::validation::AlignmentValidation::IncludeTierAlignment => {
                self.report_aligned(coverage.rules(), errors, name, end);
            }
        }
    }

    /// The regeneration phase runs the complete default rule set over an
    /// aligned file, but returns an outstanding timing requirement instead of
    /// claiming that linked media without timing is a complete document.
    pub(crate) fn validate_regenerating_timing(
        &self,
        phon: AlignedUtterances,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        end: DocumentEnd,
    ) -> Option<crate::Location> {
        self.validate_aligned(
            phon.phon,
            RuleSelection::new(),
            errors,
            name,
            RegeneratingTiming,
            end,
        )
    }

    /// The deferral phase runs the complete rule set over an aligned file,
    /// but returns its timing requirements (an untimed linked-media
    /// declaration, the speaker timing findings) as obligations for a
    /// successor transform instead of reporting them.
    pub(crate) fn validate_deferring_timing(
        &self,
        phon: AlignedUtterances,
        rules: RuleSelection,
        errors: &impl crate::ErrorSink,
        name: TranscriptName<'_>,
        end: DocumentEnd,
    ) -> crate::validation::DeferredTiming {
        self.validate_aligned(phon.phon, rules, errors, name, DeferringTiming, end)
    }
}
