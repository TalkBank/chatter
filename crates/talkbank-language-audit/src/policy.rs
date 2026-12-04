//! The verdict policy: when a detector's answers flag a transcript.
//!
//! # The thresholds, and why they are conservative
//!
//! A false alarm costs a person a review; a reversed file the audit misses
//! is caught by the next run, after the thresholds are tuned against
//! reviewed results. So every threshold leans toward abstaining. The values
//! were set against lingua 1.8.0's measured behaviour on short child-speech
//! phrases (see [`super::text`]), and each is a named constant so a later
//! review changes one line.

use super::detectable::{Detectable, Kinship};
use super::detector::{Confidence, DetectorFamily, LanguageDetector};
use super::findings::{
    DefaultLanguageFinding, FileAbstention, LanguageAudit, ReadingAbstention, RunAbstention,
    RunExample, RunTally, TagFinding, TagMismatch, UndeclaredFinding, Votes,
};
use super::plan::{Detected, FilePlan, PrimaryReading};
use super::runs::{DetectionRun, Provenance, TranscriptRuns};
use super::text::{JudgeableText, LetterMinimum, Refusal, RunText};
use talkbank_model::model::NonEmptyVec;

/// Letters (in alphabetic equivalents) a run needs before it is judged.
///
/// Twelve: about three short words, or four Han characters. Below that,
/// lingua's two-language answers on child speech were often near chance
/// (`ven aca` 0.63, `hocu jos` read as English); at twelve and above the
/// measured runs scored 0.8 or more for the right language.
pub const MIN_RUN_LETTERS: LetterMinimum = LetterMinimum::letters(12);

/// Confidence a default run's best language needs to count as a vote.
///
/// 0.75 between the declared languages only: below it the run abstains as
/// not confident. A vote is one of many, so this can be lower than the
/// single-run tag threshold.
pub const VOTE_CONFIDENCE: Confidence = Confidence::threshold(0.75);

/// Default runs that must be judged before check 1 says anything.
///
/// Eight: a share of three or four votes is one stray utterance away from
/// flipping. A short file below this abstains rather than guessing.
pub const MIN_JUDGED_DEFAULT_RUNS: usize = 8;

/// Share of the votes a declared language needs to hold the unmarked lines
/// clearly.
///
/// Three quarters, for either side. A reversed file's default runs go almost
/// entirely to the other language (`mismatch`), a correctly labelled one's
/// almost entirely to the primary (`consistent`); between the two neither
/// holds them, and the file is `mixed`. Measured 2026-12-02 on the 552
/// corpus files with redundant precodes: files the order screen classed as
/// correctly ordered had a primary share of 0.9 or more in 178 of 202 judged
/// cases, reversed ones under 0.1 in 50 of 163.
pub const MISMATCH_SHARE: f64 = 0.75;

/// Confidence a marked run needs before it is called a mismatch.
///
/// 0.9: one run is the whole claim, and a mark is the transcriber's
/// explicit statement, so overruling it takes a confident detector.
pub const TAG_MISMATCH_CONFIDENCE: Confidence = Confidence::threshold(0.9);

/// Letters of default text the open detector needs.
///
/// 120: a few utterances' worth. Over every enabled language a single
/// clause scores low (`where is it` was 0.20 English), while a paragraph of
/// child speech scored 0.88 to 0.97 for its language.
pub const MIN_OPEN_LETTERS: LetterMinimum = LetterMinimum::letters(120);

/// Characters of default text the open detector reads at most.
///
/// 2,000: well past the length where its answer settles, and it bounds the
/// cost of check 2 on a long transcript to one short detection.
pub const OPEN_TEXT_CAP: usize = 2_000;

/// Combined confidence of an undeclared language family before check 2
/// reports it.
///
/// 0.8 over every enabled language, summed over a family the detector
/// cannot separate (Bosnian and Croatian, which `srp` is read as; Danish
/// and Bokmal).
pub const UNDECLARED_CONFIDENCE: Confidence = Confidence::threshold(0.8);

/// Example runs kept for a default-language mismatch.
pub const MAX_EXAMPLES: usize = 3;

/// One family of languages the open detector scores as one, with its
/// combined score.
struct Family {
    kinship: Kinship,
    best: Detectable,
    total: Confidence,
}

/// One run, read by a detector.
pub(super) enum RunReading {
    /// The detector confidently placed the run.
    Read {
        detected: Detected,
        confidence: Confidence,
    },
    /// The run was not judged.
    Abstained(RunAbstention),
}

/// What the file's detector reads a text as, before any label is asked
/// about: the half of a reading that does not depend on the language the
/// text is labelled with, so a text compared against several labels (one
/// per `@Languages` order, [`super::orders`]) is read once.
pub(super) type Detection = Result<(Detected, Confidence), ReadingAbstention>;

/// Read `text` with `detector`: the text admitted ([`admit_text`]), then
/// read among the declared languages ([`read_among`]).
pub(super) fn detect(
    plan: &FilePlan,
    detector: &dyn LanguageDetector,
    text: &RunText,
) -> Detection {
    let text = admit_text(plan, text)?;
    read_among(plan, detector, &text)
}

/// Judge `detection` against the label `label`, requiring `threshold`: the
/// label admitted ([`FilePlan::admit_label`]) before the detection is
/// looked at, an undecidable reading refused ([`decidable`]), and a weak
/// one not confident. The label's half of every run reading.
pub(super) fn judge(
    plan: &FilePlan,
    label: &talkbank_model::model::LanguageCode,
    detection: &Detection,
    threshold: Confidence,
) -> RunReading {
    // Borrowed throughout: one detection is judged under many labels (one
    // per order), and only a reading that is kept is copied.
    let read = plan.admit_label(label).and_then(|()| {
        let (detected, confidence) = detection.as_ref().map_err(|reason| *reason)?;
        decidable(detected, label)?;
        Ok((detected, *confidence))
    });
    match read {
        Ok((detected, confidence)) => match confidence.reaches(threshold) {
            true => RunReading::Read {
                detected: detected.clone(),
                confidence,
            },
            false => RunReading::Abstained(RunAbstention::NotConfident),
        },
        Err(reason) => RunReading::Abstained(reason.into()),
    }
}

/// Read one run with `detector`, requiring `threshold`.
///
/// The label is admitted first, so a run whose label cannot be judged
/// costs no detection.
fn read_run(
    plan: &FilePlan,
    detector: &dyn LanguageDetector,
    run: &DetectionRun,
    threshold: Confidence,
) -> RunReading {
    let label = &run.label().code;
    let detection = plan
        .admit_label(label)
        .and_then(|()| detect(plan, detector, run.text()));
    judge(plan, label, &detection, threshold)
}

/// The text of a run or an utterance labelled `label`, if a detector can
/// judge it in this file: the first steps of every reading, a run's
/// ([`read_run`]) and an utterance's ([`super::readings`]).
pub(super) fn judgeable<'t>(
    plan: &FilePlan,
    label: &talkbank_model::model::LanguageCode,
    text: &'t RunText,
) -> Result<JudgeableText<'t>, ReadingAbstention> {
    plan.admit_label(label)?;
    admit_text(plan, text)
}

/// `text`, if it is long enough and in a script this file's models read.
fn admit_text<'t>(
    plan: &FilePlan,
    text: &'t RunText,
) -> Result<JudgeableText<'t>, ReadingAbstention> {
    match text.judgeable(MIN_RUN_LETTERS, plan.scripts()) {
        Ok(text) => Ok(text),
        Err(Refusal::TooShort(_)) => Err(ReadingAbstention::TooShort),
        Err(Refusal::Romanized(_)) => Err(ReadingAbstention::Romanized),
    }
}

/// What `detector`, choosing among this file's declared languages, reads
/// `text` as: its best language as the plan interprets it, and its
/// confidence.
pub(super) fn read_among(
    plan: &FilePlan,
    detector: &dyn LanguageDetector,
    text: &JudgeableText<'_>,
) -> Result<(Detected, Confidence), ReadingAbstention> {
    match detector.scores(text) {
        Ok(Some(scores)) => {
            let best = scores.best();
            Ok((
                plan.interpret(best.language.as_read_in(text.letters()), text.as_str()),
                best.confidence,
            ))
        }
        Ok(None) => Err(ReadingAbstention::NoDetection),
        Err(_) => Err(ReadingAbstention::DetectorFault),
    }
}

/// Refuse `detected` when it is several languages the detector cannot
/// separate with `label` among them, which no reading can decide.
pub(super) fn decidable(
    detected: &Detected,
    label: &talkbank_model::model::LanguageCode,
) -> Result<(), ReadingAbstention> {
    match detected {
        Detected::OneOf(languages) if languages.contains(label) => {
            Err(ReadingAbstention::Undecidable)
        }
        Detected::OneOf(_) | Detected::Language(_) | Detected::Outside(_) => Ok(()),
    }
}

/// Audit one transcript's runs.
pub(super) fn audit(runs: TranscriptRuns, detectors: &dyn DetectorFamily) -> LanguageAudit {
    let TranscriptRuns {
        declared,
        runs,
        unlabelled_words,
        ..
    } = runs;
    let plan = FilePlan::of(declared);
    let mut tally = RunTally {
        runs: runs.len(),
        unlabelled_words,
        ..RunTally::default()
    };
    let (defaults, tagged): (Vec<&DetectionRun>, Vec<&DetectionRun>) =
        runs.iter().partition(|run| match run.label().provenance {
            Provenance::Default => true,
            Provenance::Precode | Provenance::WordMark | Provenance::Span => false,
        });
    tally.default_runs = defaults.len();
    tally.tagged_runs = tagged.len();
    let detector = plan
        .candidates()
        .map(|candidates| detectors.among(&candidates));
    let default_language = check_default(&plan, detector.as_deref(), &defaults, &mut tally);
    let undeclared_language = check_undeclared(&plan, detectors.open(), &defaults);
    let tags = check_tags(&plan, detector.as_deref(), &tagged, &mut tally);
    LanguageAudit {
        declared: plan.declared().clone(),
        unsupported: plan.unsupported().to_vec(),
        default_language,
        undeclared_language,
        tags,
        runs: tally,
    }
}

/// Check 1: do the default runs go to the primary language?
fn check_default(
    plan: &FilePlan,
    detector: Option<&dyn LanguageDetector>,
    defaults: &[&DetectionRun],
    tally: &mut RunTally,
) -> DefaultLanguageFinding {
    if let Err(abstention) = primary_gate(plan) {
        return DefaultLanguageFinding::Abstained(abstention);
    }
    // Only another declared language can win, so the detector needs a
    // second language to choose.
    let detector = match detector {
        Some(detector) if plan.detectable_count() >= 2 => detector,
        Some(_) | None => {
            return DefaultLanguageFinding::Abstained(FileAbstention::OneDetectableLanguage);
        }
    };
    vote(
        plan,
        defaults.iter().map(|run| {
            let reading = read_run(plan, detector, run, VOTE_CONFIDENCE);
            match &reading {
                RunReading::Read { .. } => tally.judged += 1,
                RunReading::Abstained(reason) => tally.unjudged.count(*reason),
            }
            (*run, reading)
        }),
    )
}

/// Check 1 over default runs a detector has already read ([`detect`]):
/// each judged against its own label at [`VOTE_CONFIDENCE`], exactly as
/// [`read_run`] judges it, then voted as [`check_default`] votes. The order
/// comparison ([`super::orders`]) asks this of the transcriber's order with
/// the detections it holds, so a run is never read twice and the comparison
/// and `--format json` apply one policy. The caller has made sure the
/// detector chooses among at least two languages.
pub(super) fn default_language<'r>(
    plan: &FilePlan,
    detected: impl IntoIterator<Item = (&'r DetectionRun, &'r Detection)>,
) -> DefaultLanguageFinding {
    if let Err(abstention) = primary_gate(plan) {
        return DefaultLanguageFinding::Abstained(abstention);
    }
    vote(
        plan,
        detected.into_iter().map(|(run, detection)| {
            (
                run,
                judge(plan, &run.label().code, detection, VOTE_CONFIDENCE),
            )
        }),
    )
}

/// Whether check 1 can judge this file's primary language at all.
fn primary_gate(plan: &FilePlan) -> Result<(), FileAbstention> {
    match plan.primary() {
        PrimaryReading::Judged => Ok(()),
        PrimaryReading::Unsupported(code) => {
            Err(FileAbstention::Unsupported { code: code.clone() })
        }
        // The Cantonese rule can only ever vote `yue`, never `zho`, so votes
        // in a file whose primary is one of two Sinitic languages would be
        // one-sided; the whole check abstains instead.
        PrimaryReading::Inseparable(languages) => Err(FileAbstention::Undecidable {
            languages: languages.clone(),
        }),
    }
}

/// Check 1's verdict from each default run's reading against the primary:
/// the confident readings are the votes.
fn vote<'r>(
    plan: &FilePlan,
    readings: impl IntoIterator<Item = (&'r DetectionRun, RunReading)>,
) -> DefaultLanguageFinding {
    let primary = plan.declared().primary();
    let mut votes: Vec<Votes> = Vec::new();
    let mut voters: Vec<(&DetectionRun, Detected)> = Vec::new();
    for (run, reading) in readings {
        match reading {
            RunReading::Read { detected, .. } => {
                match votes.iter_mut().find(|vote| vote.detected == detected) {
                    Some(vote) => vote.runs += 1,
                    None => votes.push(Votes {
                        detected: detected.clone(),
                        runs: 1,
                    }),
                }
                voters.push((run, detected));
            }
            RunReading::Abstained(_) => {}
        }
    }
    // Most votes first; a stable sort keeps first-seen order among ties.
    votes.sort_by_key(|vote| std::cmp::Reverse(vote.runs));
    let judged = voters.len();
    // No vote at all is the smallest case of too few; past the minimum the
    // votes are non-empty by type, so the leader below always exists.
    let votes = match NonEmptyVec::try_from(votes) {
        Ok(votes) if judged >= MIN_JUDGED_DEFAULT_RUNS => votes,
        Ok(_) | Err(_) => {
            return DefaultLanguageFinding::Abstained(FileAbstention::TooFewJudgedRuns {
                judged,
                required: MIN_JUDGED_DEFAULT_RUNS,
            });
        }
    };
    let is_primary =
        |detected: &Detected| matches!(detected, Detected::Language(code) if code == primary);
    let leader = votes.first().detected.clone();
    match (Hold::of(votes.first().runs, judged), is_primary(&leader)) {
        (Hold::Clear, true) => DefaultLanguageFinding::Consistent { votes },
        (Hold::Clear, false) => DefaultLanguageFinding::Mismatch {
            primary: primary.clone(),
            examples: examples(&voters, |detected| *detected == leader),
            winner: leader,
            votes,
        },
        (Hold::Unclear, _) => DefaultLanguageFinding::Mixed {
            primary: primary.clone(),
            examples: examples(&voters, |detected| !is_primary(detected)),
            votes,
        },
    }
}

/// Whether the leading language holds the judged default runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hold {
    /// It has at least [`MISMATCH_SHARE`] of them.
    Clear,
    /// It does not.
    Unclear,
}

impl Hold {
    /// The hold of a language with `runs` of `judged` votes.
    fn of(runs: usize, judged: usize) -> Self {
        // A share of a nonzero count; the casts lose nothing at these sizes.
        #[allow(clippy::cast_precision_loss)]
        let share = runs as f64 / judged as f64;
        match share >= MISMATCH_SHARE {
            true => Self::Clear,
            false => Self::Unclear,
        }
    }
}

/// Up to [`MAX_EXAMPLES`] voting runs whose reading satisfies `keep`.
fn examples(
    voters: &[(&DetectionRun, Detected)],
    keep: impl Fn(&Detected) -> bool,
) -> Vec<RunExample> {
    voters
        .iter()
        .filter(|(_, detected)| keep(detected))
        .take(MAX_EXAMPLES)
        .map(|(run, _)| RunExample::of(run))
        .collect()
}

/// Check 2: are the default runs in a declared language at all?
fn check_undeclared(
    plan: &FilePlan,
    open: &dyn LanguageDetector,
    defaults: &[&DetectionRun],
) -> UndeclaredFinding {
    // A language the detector cannot model may be exactly what the text is
    // in, and the open detector would name its nearest neighbour instead.
    if let Some(code) = plan.unsupported().first() {
        return UndeclaredFinding::Abstained(FileAbstention::Unsupported { code: code.clone() });
    }
    // Whole default runs, in file order, while they fit the cap; only runs
    // long enough to be judged on their own. Joining one-word utterances
    // and babble (`dah`, `ba`, `hi baby`) into a paragraph gave the open
    // detector text in no language, which it confidently called Sotho,
    // Swahili or Tagalog (corpus run, 2026-12-02); a file with too little
    // real speech now abstains as too short.
    let mut budget = OPEN_TEXT_CAP;
    let joined = RunText::join(
        defaults
            .iter()
            .map(|run| run.text())
            // Length only: the joined text is admitted (script included)
            // below, so a romanized file abstains as romanized, not short.
            .filter(|text| text.letters().meets(MIN_RUN_LETTERS))
            .take_while(
                |text| match budget.checked_sub(text.as_str().chars().count() + 1) {
                    Some(left) => {
                        budget = left;
                        true
                    }
                    None => false,
                },
            ),
    );
    let text = match joined.judgeable(MIN_OPEN_LETTERS, plan.scripts()) {
        Ok(text) => text,
        Err(Refusal::TooShort(short)) => {
            return UndeclaredFinding::Abstained(FileAbstention::TooShort(short));
        }
        Err(Refusal::Romanized(code)) => {
            return UndeclaredFinding::Abstained(FileAbstention::Romanized { code });
        }
    };
    let scores = match open.scores(&text) {
        Ok(Some(scores)) => scores,
        Ok(None) => return UndeclaredFinding::Abstained(FileAbstention::NoDetection),
        Err(fault) => return UndeclaredFinding::Abstained(FileAbstention::DetectorFault(fault)),
    };
    let (detected, confidence) = leading_family(&scores, text.letters());
    match (
        plan.declares_kin_of(detected),
        confidence.reaches(UNDECLARED_CONFIDENCE),
    ) {
        (true, _) => UndeclaredFinding::WithinDeclaration {
            detected,
            confidence,
        },
        (false, true) => UndeclaredFinding::Undeclared {
            detected,
            confidence,
        },
        (false, false) => UndeclaredFinding::Unclear {
            detected,
            confidence,
        },
    }
}

/// The language family the open detector's `scores` favour, named by its
/// best-scored member, with the family's summed confidence.
///
/// Each scored language is first read as this text can be in it (Japanese
/// without kana is Chinese); the scores of languages the detector cannot
/// separate (Bosnian and Croatian, Danish and Bokmal) are summed, and the
/// family with the largest total wins, named by its first-seen (best-scored)
/// member, since scores come best first.
pub(super) fn leading_family(
    scores: &super::detector::Scores,
    letters: super::text::LetterCount,
) -> (Detectable, Confidence) {
    let mut families: Vec<Family> = Vec::new();
    for scored in scores.iter() {
        let language = scored.language.as_read_in(letters);
        let kinship = language.kinship();
        match families.iter_mut().find(|family| family.kinship == kinship) {
            Some(family) => family.total = family.total.plus(scored.confidence),
            None => families.push(Family {
                kinship,
                best: language,
                total: scored.confidence,
            }),
        }
    }
    let best = scores.best();
    let best_language = best.language.as_read_in(letters);
    let leader = families.into_iter().fold(
        Family {
            kinship: best_language.kinship(),
            best: best_language,
            total: best.confidence,
        },
        |leader, family| match family.total.value() > leader.total.value() {
            true => family,
            false => leader,
        },
    );
    (leader.best, leader.total)
}

/// Check 3: are the marked runs in the language their mark names?
fn check_tags(
    plan: &FilePlan,
    detector: Option<&dyn LanguageDetector>,
    tagged: &[&DetectionRun],
    tally: &mut RunTally,
) -> TagFinding {
    let detector = match (detector, tagged.is_empty()) {
        (Some(detector), false) => detector,
        (_, true) => {
            return TagFinding::NoneFound { tagged_runs: 0 };
        }
        (None, false) => return TagFinding::Abstained(FileAbstention::NoDetectableLanguage),
    };
    let mut mismatches = Vec::new();
    for run in tagged {
        match read_run(plan, detector, run, TAG_MISMATCH_CONFIDENCE) {
            RunReading::Read {
                detected,
                confidence,
            } => {
                tally.judged += 1;
                let agrees =
                    matches!(&detected, Detected::Language(code) if *code == run.label().code);
                if !agrees {
                    mismatches.push(TagMismatch {
                        label: run.label().clone(),
                        detected,
                        confidence,
                        example: RunExample::of(run),
                    });
                }
            }
            RunReading::Abstained(reason) => tally.unjudged.count(reason),
        }
    }
    match talkbank_model::model::NonEmptyVec::try_from(mismatches) {
        Ok(mismatches) => TagFinding::Mismatches { mismatches },
        Err(_) => TagFinding::NoneFound {
            tagged_runs: tagged.len(),
        },
    }
}
