//! `chatter inspect overlaps`: the file-level CA overlap relation, reported.
//!
//! Every count and record here is read from
//! [`FileOverlaps`](talkbank_model::model::overlaps::FileOverlaps), the one
//! owner of overlap pairing; this command decides nothing itself. Standard
//! output is one tab-separated summary line per file with overlap points. The
//! optional `--database` report is JSON lines with three record kinds:
//!
//! - `file`: the file's counts, by evidence, preference and reason;
//! - `start`: one per opening (`⌈` or `⌊`), with its status (settled,
//!   proposed or unresolved), its partners or the evidence for its reason,
//!   and its position;
//! - `stray_end`: one per closing mark that closes nothing, with its fault.
//!
//! Proposed pairings (a preference, never evidence) are the owed work the
//! validator does not report.

use std::path::{Path, PathBuf};

use serde::Serialize;
use talkbank_model::model::WrittenTiming;
use talkbank_model::model::overlaps::{
    BottomId, BottomStatus, Closing, DocumentOrder, EndFault, FileOverlaps, PairingEvidence,
    PointFacts, Region, TopId, TopStatus, UnresolvedBottom, UnresolvedReason, UnresolvedTop,
};
use talkbank_model::{LineColumn, SourceIndex};

use super::AuditError;
use super::report::OpenReport;

/// How far apart two timed utterances' bullets may be and still count as
/// consistent with the overlap their markers assert.
const TEMPORAL_TOLERANCE_MS: u64 = 2000;

/// Run the overlap report.
///
/// Existing destinations are refused, including input aliases. Discovery and
/// parser setup precede output creation. Later I/O failures retain any partial
/// report and return an error, never a completion receipt. Parsing remains
/// exploratory: this command does not certify CHAT validity.
pub fn run_overlap_audit(
    paths: &[PathBuf],
    database_path: Option<&Path>,
) -> crate::exit_codes::CommandResult {
    let (files, parser) = super::transcripts_and_parser(paths)?;
    let mut report = database_path.map(OpenReport::create).transpose()?;
    let mut totals = FileCounts::default();
    let mut files_with_overlaps = 0usize;

    outln!(
        "file\tutterances\ttops\tbottoms\tsettled_tops\tproposed_tops\tunresolved_tops\t\
         settled_bottoms\tproposed_bottoms\tunresolved_bottoms\tstray_ends\tonset_only\ttimed\t\
         consistent"
    );

    for path in files {
        let source = std::fs::read_to_string(&path).map_err(|source| AuditError::Read {
            path: path.clone(),
            source,
        })?;
        let chat = super::parse_audit_input(&parser, &path, &source)?;
        let overlaps = FileOverlaps::of(&chat);
        if overlaps.is_empty() {
            continue;
        }
        files_with_overlaps += 1;
        let utterances = chat.utterance_count();
        let counts = FileCounts::of(&overlaps);
        let filename = path.file_stem().unwrap_or_default().to_string_lossy();
        outln!(
            "{filename}\t{utterances}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            overlaps.tops().len(),
            overlaps.bottoms().len(),
            counts.tops.settled(),
            counts.tops.proposed,
            counts.tops.unresolved(),
            counts.bottoms.settled(),
            counts.bottoms.proposed,
            counts.bottoms.unresolved(),
            counts.stray_ends.total(),
            counts.regions.onset_only,
            counts.timed_pairs,
            counts.temporally_consistent,
        );

        if let Some(writer) = report {
            // Reason: the report records the host path as text for the reader, never as a key.
            #[allow(clippy::disallowed_methods)]
            let file = path.to_string_lossy();
            let positions = SourceIndex::new(&source);
            let mut writer = writer.record(&Record::File(FileRecord {
                file: &file,
                utterances,
                counts: &counts,
            }))?;
            for start in starts(&overlaps, &positions) {
                writer = writer.record(&Record::Start(StartRecord { file: &file, start }))?;
            }
            for stray in overlaps.stray_ends() {
                let (side, facts) = match stray.end() {
                    Closing::Top(end) => (Side::Top, end.facts()),
                    Closing::Bottom(end) => (Side::Bottom, end.facts()),
                };
                writer = writer.record(&Record::StrayEnd(StrayEndRecord {
                    file: &file,
                    side,
                    point: Point::of(facts, &positions),
                    fault: stray.fault().as_str(),
                    open: stray
                        .fault()
                        .related_opening()
                        .map(|open| Point::of(overlaps.opening_facts(open), &positions)),
                }))?;
            }
            report = Some(writer);
        }
        totals.add(&counts);
    }

    let finished = report.map(OpenReport::finish).transpose()?;
    eprintln!();
    eprintln!("=== Summary ===");
    eprintln!("  Files with overlaps: {files_with_overlaps}");
    eprintln!(
        "  Tops:               {} settled, {} proposed, {} unresolved",
        totals.tops.settled(),
        totals.tops.proposed,
        totals.tops.unresolved()
    );
    eprintln!(
        "  Bottoms:            {} settled, {} proposed, {} unresolved",
        totals.bottoms.settled(),
        totals.bottoms.proposed,
        totals.bottoms.unresolved()
    );
    eprintln!(
        "  Regions:            {} closed, {} onset-only",
        totals.regions.closed, totals.regions.onset_only
    );
    eprintln!("  Stray ends:         {}", totals.stray_ends.total());
    if totals.timed_pairs > 0 {
        let percent = totals.temporally_consistent as f64 / totals.timed_pairs as f64 * 100.0;
        eprintln!("  Timed pairs:        {}", totals.timed_pairs);
        eprintln!(
            "  Temporally ok:      {} ({percent:.0}%)",
            totals.temporally_consistent
        );
    }
    if let Some(report) = finished {
        eprintln!("  Database written:   {}", report.path().display());
    }
    Ok(())
}

/// Which opening or end a record describes.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Side {
    Top,
    Bottom,
}

/// Openings of one side, by status and its detail. Counts start at zero.
#[derive(Default, Serialize)]
struct SideCounts {
    indexed: usize,
    rule: usize,
    proposed: usize,
    no_partner: usize,
    repeated: usize,
    same_speaker: usize,
    out_of_reach: usize,
    ambiguous: usize,
}

impl SideCounts {
    fn settle(&mut self, evidence: PairingEvidence) {
        match evidence {
            PairingEvidence::Indexed(_) => self.indexed += 1,
            PairingEvidence::Rule(_) => self.rule += 1,
        }
    }

    fn unresolve(&mut self, reason: UnresolvedReason) {
        match reason {
            UnresolvedReason::NoPartner => self.no_partner += 1,
            UnresolvedReason::Repeated => self.repeated += 1,
            UnresolvedReason::SameSpeaker => self.same_speaker += 1,
            UnresolvedReason::OutOfReach => self.out_of_reach += 1,
            UnresolvedReason::Ambiguous => self.ambiguous += 1,
        }
    }

    fn settled(&self) -> usize {
        self.indexed + self.rule
    }

    fn unresolved(&self) -> usize {
        self.no_partner + self.repeated + self.same_speaker + self.out_of_reach + self.ambiguous
    }

    fn add(&mut self, other: &Self) {
        self.indexed += other.indexed;
        self.rule += other.rule;
        self.proposed += other.proposed;
        self.no_partner += other.no_partner;
        self.repeated += other.repeated;
        self.same_speaker += other.same_speaker;
        self.out_of_reach += other.out_of_reach;
        self.ambiguous += other.ambiguous;
    }
}

/// Regions by how they close.
#[derive(Default, Serialize)]
struct RegionCounts {
    closed: usize,
    onset_only: usize,
}

/// Stray ends by fault.
#[derive(Default, Serialize)]
struct FaultCounts {
    no_open_region: usize,
    wrong_side: usize,
    wrong_index: usize,
    missing_index: usize,
}

impl FaultCounts {
    fn total(&self) -> usize {
        self.no_open_region + self.wrong_side + self.wrong_index + self.missing_index
    }
}

/// Every count of one file (or, summed, of a run).
#[derive(Default, Serialize)]
struct FileCounts {
    tops: SideCounts,
    bottoms: SideCounts,
    regions: RegionCounts,
    stray_ends: FaultCounts,
    /// Settled pairs whose two utterances both carry a bullet.
    timed_pairs: usize,
    /// Of those, the pairs whose bullets overlap within the tolerance.
    temporally_consistent: usize,
}

impl FileCounts {
    fn of(overlaps: &FileOverlaps) -> Self {
        let mut counts = Self::default();
        for top in overlaps.tops() {
            match top.status() {
                TopStatus::Settled(set) => {
                    counts.tops.settle(set.answers().first().evidence());
                    let top_timing = top.opening().facts().utterance_timing();
                    for answer in set.answers() {
                        let bottom_timing = overlaps
                            .bottom(answer.bottom())
                            .opening()
                            .facts()
                            .utterance_timing();
                        if let (Some(top), Some(bottom)) = (top_timing, bottom_timing) {
                            counts.timed_pairs += 1;
                            if consistent(top, bottom) {
                                counts.temporally_consistent += 1;
                            }
                        }
                    }
                }
                TopStatus::Proposed(_) => counts.tops.proposed += 1,
                TopStatus::Unresolved(reason) => counts.tops.unresolve(reason.reason()),
            }
        }
        for bottom in overlaps.bottoms() {
            match bottom.status() {
                BottomStatus::Settled { evidence, .. } => counts.bottoms.settle(*evidence),
                BottomStatus::Proposed { .. } => counts.bottoms.proposed += 1,
                BottomStatus::Unresolved(reason) => counts.bottoms.unresolve(reason.reason()),
            }
        }
        for region in overlaps.regions() {
            match region {
                Region::Closed(_) => counts.regions.closed += 1,
                Region::OnsetOnly(_) => counts.regions.onset_only += 1,
            }
        }
        for stray in overlaps.stray_ends() {
            match stray.fault() {
                EndFault::NoOpenRegion => counts.stray_ends.no_open_region += 1,
                EndFault::WrongSide { .. } => counts.stray_ends.wrong_side += 1,
                EndFault::WrongIndex { .. } => counts.stray_ends.wrong_index += 1,
                EndFault::MissingIndex(_) => counts.stray_ends.missing_index += 1,
            }
        }
        counts
    }

    fn add(&mut self, other: &Self) {
        self.tops.add(&other.tops);
        self.bottoms.add(&other.bottoms);
        self.regions.closed += other.regions.closed;
        self.regions.onset_only += other.regions.onset_only;
        self.stray_ends.no_open_region += other.stray_ends.no_open_region;
        self.stray_ends.wrong_side += other.stray_ends.wrong_side;
        self.stray_ends.wrong_index += other.stray_ends.wrong_index;
        self.stray_ends.missing_index += other.stray_ends.missing_index;
        self.timed_pairs += other.timed_pairs;
        self.temporally_consistent += other.temporally_consistent;
    }
}

/// Whether the bottom's utterance starts no later than the top's ends, and
/// ends no earlier than the top's starts, within the tolerance.
fn consistent(top: WrittenTiming, bottom: WrittenTiming) -> bool {
    bottom.start_ms <= top.end_ms.saturating_add(TEMPORAL_TOLERANCE_MS)
        && bottom.start_ms.saturating_add(TEMPORAL_TOLERANCE_MS) >= top.start_ms
}

/// One JSON line of the report.
#[derive(Serialize)]
#[serde(tag = "record", rename_all = "snake_case")]
enum Record<'a> {
    File(FileRecord<'a>),
    Start(StartRecord<'a>),
    StrayEnd(StrayEndRecord<'a>),
}

#[derive(Serialize)]
struct FileRecord<'a> {
    file: &'a str,
    utterances: usize,
    #[serde(flatten)]
    counts: &'a FileCounts,
}

#[derive(Serialize)]
struct StartRecord<'a> {
    file: &'a str,
    #[serde(flatten)]
    start: Start<'a>,
}

#[derive(Serialize)]
struct StrayEndRecord<'a> {
    file: &'a str,
    side: Side,
    #[serde(flatten)]
    point: Point<'a>,
    fault: &'static str,
    /// The associated opening, including a unique candidate for a missing number.
    #[serde(skip_serializing_if = "Option::is_none")]
    open: Option<Point<'a>>,
}

/// Where a point is, and whose it is.
#[derive(Serialize)]
struct Point<'a> {
    /// Utterance position among the file's utterances, from 0.
    utterance: usize,
    /// 1-based line and byte column, or absent for an unlocated point.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    position: Option<LineColumn>,
    speaker: &'a str,
    index: Option<u32>,
}

impl<'a> Point<'a> {
    fn of(facts: &'a PointFacts, positions: &SourceIndex<'_>) -> Self {
        Self {
            utterance: facts.utterance().raw(),
            position: facts
                .location()
                .span()
                .map(|span| positions.position_of(span.start())),
            speaker: facts.speaker().as_str(),
            index: facts.index().map(|index| index.get()),
        }
    }
}

/// A partner of an opening, with how the pairing stands.
#[derive(Serialize)]
struct Partner<'a> {
    #[serde(flatten)]
    point: Point<'a>,
    /// `indexed`, a strict rule's name, or a preference's name.
    pairing: &'static str,
}

/// One opening and its status.
#[derive(Serialize)]
struct Start<'a> {
    side: Side,
    #[serde(flatten)]
    point: Point<'a>,
    #[serde(flatten)]
    status: StartStatus<'a>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum StartStatus<'a> {
    /// At least one settled partner; proposed further partners are listed too.
    Settled { partners: Vec<Partner<'a>> },
    /// Partners proposed by preference only.
    Proposed { partners: Vec<Partner<'a>> },
    /// No partner; `evidence` names the openings the reason rests on.
    Unresolved {
        reason: &'static str,
        evidence: Vec<Point<'a>>,
    },
}

/// Every opening of the file, in document order.
fn starts<'a>(overlaps: &'a FileOverlaps, positions: &SourceIndex<'_>) -> Vec<Start<'a>> {
    let top_point = |id: TopId| Point::of(overlaps.top(id).opening().facts(), positions);
    let bottom_point = |id: BottomId| Point::of(overlaps.bottom(id).opening().facts(), positions);
    let mut starts: Vec<(DocumentOrder, Start<'a>)> = Vec::new();
    for top in overlaps.tops() {
        let facts = top.opening().facts();
        let status = match top.status() {
            TopStatus::Settled(set) => StartStatus::Settled {
                partners: set
                    .answers()
                    .iter()
                    .map(|answer| Partner {
                        point: bottom_point(answer.bottom()),
                        pairing: answer.evidence().as_str(),
                    })
                    .chain(set.proposed().iter().map(|proposed| Partner {
                        point: bottom_point(proposed.bottom()),
                        pairing: proposed.preference().as_str(),
                    }))
                    .collect(),
            },
            TopStatus::Proposed(proposed) => StartStatus::Proposed {
                partners: proposed
                    .iter()
                    .map(|proposed| Partner {
                        point: bottom_point(proposed.bottom()),
                        pairing: proposed.preference().as_str(),
                    })
                    .collect(),
            },
            TopStatus::Unresolved(reason) => StartStatus::Unresolved {
                reason: reason.reason().as_str(),
                evidence: match *reason {
                    UnresolvedTop::NoPartner => Vec::new(),
                    UnresolvedTop::SameSpeaker { own: bottom }
                    | UnresolvedTop::OutOfReach { nearest: bottom }
                    | UnresolvedTop::Ambiguous { contested: bottom } => vec![bottom_point(bottom)],
                },
            },
        };
        starts.push((
            facts.order(),
            Start {
                side: Side::Top,
                point: Point::of(facts, positions),
                status,
            },
        ));
    }
    for bottom in overlaps.bottoms() {
        let facts = bottom.opening().facts();
        let status = match bottom.status() {
            BottomStatus::Settled { top, evidence } => StartStatus::Settled {
                partners: vec![Partner {
                    point: top_point(*top),
                    pairing: evidence.as_str(),
                }],
            },
            BottomStatus::Proposed { top, preference } => StartStatus::Proposed {
                partners: vec![Partner {
                    point: top_point(*top),
                    pairing: preference.as_str(),
                }],
            },
            BottomStatus::Unresolved(reason) => StartStatus::Unresolved {
                reason: reason.reason().as_str(),
                evidence: match reason {
                    UnresolvedBottom::NoPartner => Vec::new(),
                    UnresolvedBottom::Repeated { already: top }
                    | UnresolvedBottom::SameSpeaker { own: top }
                    | UnresolvedBottom::OutOfReach { nearest: top } => vec![top_point(*top)],
                    UnresolvedBottom::Ambiguous { candidates, .. } => {
                        candidates.iter().map(|top| top_point(*top)).collect()
                    }
                },
            },
        };
        starts.push((
            facts.order(),
            Start {
                side: Side::Bottom,
                point: Point::of(facts, positions),
                status,
            },
        ));
    }
    starts.sort_by_key(|(order, _)| *order);
    starts.into_iter().map(|(_, start)| start).collect()
}
