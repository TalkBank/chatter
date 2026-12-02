//! Diagnostics from the file's CA overlap relation.
//!
//! One diagnostic per [`OverlapFinding`] of the file's [`FileOverlaps`],
//! never from a second matcher. Which openings and ends are findings, and
//! which code each gets, is the relation's [`FileOverlaps::findings`]; the
//! pairing query answers a converter from the same classification:
//!
//! - E347 (error): an indexed opening the relation leaves unresolved. The
//!   index asserts a pairing the text then fails to show.
//! - W347 (warning, unmodeled): an unindexed opening the relation leaves
//!   unresolved. Without an index the pairing is inferred within
//!   [`OVERLAP_REACH`], and validity must not depend on that bound.
//! - E348 (error): an end that closes no region of its speaker. Unlike an
//!   unresolved opening it does not depend on reach: the speaker's own open
//!   regions decide it.
//!
//! An onset-only region is legal and reports nothing; a pairing proposed only
//! by a preference is owed work (`chatter inspect overlaps` lists it), not a
//! diagnostic. `@Options: CA` gates none of this: the markers mean the same
//! in every file that uses them.

use crate::Location;
use crate::model::overlaps::{
    BottomId, Closing, EndFault, FileOverlaps, OVERLAP_REACH, OpeningId, OverlapFinding,
    PointFacts, RequiredCloseIndex, TopId, Unresolved, UnresolvedBottom, UnresolvedTop,
};
use crate::model::{ChatFile, OverlapIndex, OverlapPoint, OverlapPointKind};
use crate::{ErrorSink, ParseError};

/// Report every finding of `file`'s overlap relation.
pub(super) fn check_overlaps(file: &ChatFile, errors: &impl ErrorSink) {
    let overlaps = FileOverlaps::of(file);
    for finding in overlaps.findings() {
        errors.report(diagnostic(&overlaps, finding));
    }
}

/// What a diagnostic says, before the finding's code is attached.
struct Wording {
    location: Location,
    message: String,
    suggestion: String,
}

/// The diagnostic for one finding, under the code the finding carries.
fn diagnostic(overlaps: &FileOverlaps, finding: OverlapFinding<'_>) -> ParseError {
    let wording = match finding {
        OverlapFinding::UnresolvedIndexed(unresolved, index) => {
            unresolved_wording(overlaps, unresolved, Some(index))
        }
        OverlapFinding::UnresolvedUnindexed(unresolved) => {
            unresolved_wording(overlaps, unresolved, None)
        }
        OverlapFinding::StrayEnd(stray) => stray_end_wording(overlaps, stray.end(), stray.fault()),
    };
    ParseError::at_location(finding.code(), wording.location, wording.message)
        .with_suggestion(wording.suggestion)
}

/// A marker as written, glyph and index, by the marker's own writer.
fn marker(kind: OverlapPointKind, index: Option<OverlapIndex>) -> String {
    OverlapPoint::new(Location::Unlocated, kind, index).to_string()
}

fn speaker_of_top(overlaps: &FileOverlaps, id: TopId) -> &str {
    overlaps.top(id).opening().facts().speaker().as_str()
}

fn speaker_of_bottom(overlaps: &FileOverlaps, id: BottomId) -> &str {
    overlaps.bottom(id).opening().facts().speaker().as_str()
}

/// The wording for an unresolved opening; `index` is the one an indexed
/// finding (E347) carries, `None` for an unindexed one (W347).
fn unresolved_wording(
    overlaps: &FileOverlaps,
    unresolved: Unresolved<'_>,
    index: Option<OverlapIndex>,
) -> Wording {
    let facts: &PointFacts = unresolved.facts();
    let speaker = facts.speaker().as_str();
    let indexing = match index {
        Some(_) => "indexed",
        None => "unindexed",
    };
    let top = marker(OverlapPointKind::TopOverlapBegin, index);
    let bottom = marker(OverlapPointKind::BottomOverlapBegin, index);
    let (message, suggestion) = match unresolved {
        Unresolved::Top(_, reason) => {
            let opening = format!("Top overlap {top} on speaker '{speaker}' ({indexing})");
            let why = match *reason {
                UnresolvedTop::NoPartner => match index {
                    Some(_) => format!(
                        "has no bottom overlap {bottom} from a different speaker during that use of the index"
                    ),
                    None => format!(
                        "has no bottom overlap {bottom} from a different speaker within \
                         {OVERLAP_REACH} utterances"
                    ),
                },
                UnresolvedTop::SameSpeaker { .. } => format!(
                    "is followed within reach only by '{speaker}''s own bottom overlap {bottom}"
                ),
                UnresolvedTop::OutOfReach { nearest } => format!(
                    "has its nearest bottom overlap {bottom} from another speaker ('{}') more \
                     than {OVERLAP_REACH} utterances later",
                    speaker_of_bottom(overlaps, nearest)
                ),
                UnresolvedTop::Ambiguous { contested } => format!(
                    "has '{}''s bottom overlap {bottom} in reach, but that bottom does not \
                     settle on it",
                    speaker_of_bottom(overlaps, contested)
                ),
            };
            (
                format!("{opening} {why}"),
                format!(
                    "Mark the overlapping speaker's onset with {bottom}, or give this top and \
                     its bottom the same overlap index (2-9)"
                ),
            )
        }
        Unresolved::Bottom(_, reason) => {
            let opening = format!("Bottom overlap {bottom} on speaker '{speaker}' ({indexing})");
            let why = match reason {
                UnresolvedBottom::NoPartner => match index {
                    Some(_) => format!(
                        "has no preceding top overlap {top} from a different speaker during that use of the index"
                    ),
                    None => format!(
                        "has no top overlap {top} from a different speaker within the preceding \
                         {OVERLAP_REACH} utterances"
                    ),
                },
                UnresolvedBottom::Repeated { already } => format!(
                    "repeats an onset: '{speaker}' already answered '{}''s top overlap {top}, \
                     and no other top is in reach",
                    speaker_of_top(overlaps, *already)
                ),
                UnresolvedBottom::SameSpeaker { .. } => format!(
                    "answers only '{speaker}''s own top overlap {top}; a speaker does not \
                     overlap themself"
                ),
                UnresolvedBottom::OutOfReach { nearest } => format!(
                    "has its nearest available top overlap {top} ('{}') out of reach: more \
                     than {OVERLAP_REACH} utterances back, behind '{speaker}''s own earlier \
                     turn, or before a top '{speaker}' already answered",
                    speaker_of_top(overlaps, *nearest)
                ),
                UnresolvedBottom::Ambiguous { candidates, .. } => {
                    let speakers: Vec<String> = candidates
                        .iter()
                        .map(|top| format!("'{}'", speaker_of_top(overlaps, *top)))
                        .collect();
                    format!(
                        "could answer the top overlaps of several turns ({})",
                        speakers.join(", ")
                    )
                }
            };
            (
                format!("{opening} {why}"),
                format!(
                    "Give this bottom and the top it answers the same overlap index (2-9), \
                     or remove the {bottom} that does not mark an onset"
                ),
            )
        }
    };
    Wording {
        location: facts.location(),
        message,
        suggestion,
    }
}

/// The wording for an end that closes nothing (E348).
fn stray_end_wording(overlaps: &FileOverlaps, end: &Closing, fault: EndFault) -> Wording {
    let facts = end.facts();
    let speaker = facts.speaker().as_str();
    let (end_kind, opening_kind) = match end {
        Closing::Top(_) => (
            OverlapPointKind::TopOverlapEnd,
            OverlapPointKind::TopOverlapBegin,
        ),
        Closing::Bottom(_) => (
            OverlapPointKind::BottomOverlapEnd,
            OverlapPointKind::BottomOverlapBegin,
        ),
    };
    let written = marker(end_kind, facts.index());
    let own_opening = marker(opening_kind, None);
    let open_marker = |open: OpeningId| marker(open.kind(), overlaps.opening_facts(open).index());
    let why = match fault {
        EndFault::NoOpenRegion => {
            format!("closes nothing: '{speaker}' has no open {own_opening} region")
        }
        EndFault::WrongSide { open } => format!(
            "meets '{speaker}''s open {} region, which a matching end of the other side closes",
            open_marker(open)
        ),
        EndFault::WrongIndex { open } => format!(
            "meets '{speaker}''s open {} region, whose index differs",
            open_marker(open)
        ),
        EndFault::MissingIndex(required) => {
            let suggestion = match required {
                RequiredCloseIndex::Unique { index, .. } => {
                    format!(
                        "Write {} to close the numbered opening",
                        marker(end_kind, Some(index))
                    )
                }
                RequiredCloseIndex::Ambiguous => {
                    "Identify the intended numbered opening and repeat its index on the close"
                        .to_owned()
                }
            };
            return Wording {
                location: facts.location(),
                message: format!(
                    "Overlap end {written} on speaker '{speaker}' needs the index of its numbered \
                     opening"
                ),
                suggestion,
            };
        }
    };
    Wording {
        location: facts.location(),
        message: format!("Overlap end {written} on speaker '{speaker}' {why}"),
        suggestion: "Remove the stray end, or correct it to close the region it belongs to; an \
                     overlap that is only opened needs no end"
            .to_owned(),
    }
}
