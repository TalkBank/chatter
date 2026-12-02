//! Write proposed CA overlap indices into an admitted transcript, byte-exact.
//!
//! A converter writes unindexed overlap marks, asks the pairing query
//! ([`IndexProposals::pair`]) which indices settle its sets, and then needs
//! those digits in the text. [`splice_overlap_indices`] inserts each digit
//! right after its mark (the opening, and the bare end of its region when
//! the region is closed) through the splice engine, so every other byte is
//! the input's ([`crate::splice::MappedPlan::apply_verified`] checks the
//! untouched bytes before the text is read), then admits the result again
//! and returns it with its recomputed relation.
//!
//! ```text
//! AdmittedSourceChat + IndexProposals (of OverlapQuery::of(admitted.document()))
//!     --splice_overlap_indices--> OverlapSplice { AdmittedSourceChat, FileOverlaps }
//! ```
//!
//! Canonical rewriting is a separate pass: nothing here re-serializes the
//! model.

use talkbank_model::model::overlaps::{FileOverlaps, IndexProposals, OpeningId, PointFacts};
use talkbank_model::model::{OverlapIndex, OverlapPoint, OverlapPointKind, TranscriptName};
use talkbank_model::{DocumentParser, ErrorSink, Location, Span};

use crate::splice::{
    EditProvenance, EditTarget, GateError, Replacement, SpliceEdit, TransformName,
    mapped_edit_sites,
};
use crate::{AdmittedSourceChat, ValidatedParseError, parse_source_with_parser};

/// The name the splice gives its edits' provenance.
const TRANSFORM: &str = "overlap-index";

/// An admitted transcript with proposed indices written in, and its
/// relation as validation builds it.
#[derive(Debug)]
pub struct OverlapSplice {
    admitted: AdmittedSourceChat<'static>,
    overlaps: FileOverlaps,
}

impl OverlapSplice {
    /// The spliced transcript, admitted (parsed and fully validated).
    #[must_use]
    pub const fn admitted(&self) -> &AdmittedSourceChat<'static> {
        &self.admitted
    }

    /// The spliced transcript's relation.
    #[must_use]
    pub const fn overlaps(&self) -> &FileOverlaps {
        &self.overlaps
    }

    /// Both parts.
    #[must_use]
    pub fn into_parts(self) -> (AdmittedSourceChat<'static>, FileOverlaps) {
        (self.admitted, self.overlaps)
    }
}

/// Which mark of a proposal a refusal is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposedMark {
    /// The opening mark itself.
    Opening(OpeningId),
    /// The bare end closing the opening's region.
    Closing(OpeningId),
}

/// Why proposed indices were not written.
#[derive(Debug, thiserror::Error)]
pub enum OverlapSpliceError {
    /// The proposals were admitted against another file than `admitted`.
    #[error("the proposals were made for another transcript")]
    ForeignProposals,
    /// A mark carries no source location, so its bytes cannot be found.
    #[error("{0:?} has no source location")]
    Unlocated(ProposedMark),
    /// The bytes at a mark's location are not that unindexed mark.
    #[error("the source at {span:?} is not the unindexed mark {mark:?}")]
    NotAnUnindexedMark {
        /// The mark.
        mark: ProposedMark,
        /// Where its bytes were expected.
        span: Span,
    },
    /// The splice engine refused the edits or the byte check failed.
    #[error(transparent)]
    Splice(#[from] GateError),
    /// The spliced text is not admitted: a proposal produced a finding
    /// (E347, E348) or another error.
    #[error(transparent)]
    Readmission(Box<ValidatedParseError>),
}

/// Insert each proposal's index after its opening mark (and after the bare
/// end of its region, when closed), admit the result, and return it with its
/// relation.
///
/// # Errors
/// [`OverlapSpliceError`]: proposals made for another transcript, a mark
/// whose bytes are not where its location says, an engine refusal, or a
/// spliced text that does not pass parsing and full validation.
pub fn splice_overlap_indices(
    admitted: &AdmittedSourceChat<'_>,
    proposals: &IndexProposals<'_, '_>,
    parser: &impl DocumentParser,
    name: TranscriptName<'_>,
    errors: &impl ErrorSink,
) -> Result<OverlapSplice, OverlapSpliceError> {
    if !std::ptr::eq(proposals.query().file(), admitted.document()) {
        return Err(OverlapSpliceError::ForeignProposals);
    }
    let source = admitted.source();
    let mut edits = Vec::new();
    for proposal in proposals.proposals() {
        let opening = proposal.opening();
        let (open_kind, close_kind) = match opening {
            OpeningId::Top(_) => (
                OverlapPointKind::TopOverlapBegin,
                OverlapPointKind::TopOverlapEnd,
            ),
            OpeningId::Bottom(_) => (
                OverlapPointKind::BottomOverlapBegin,
                OverlapPointKind::BottomOverlapEnd,
            ),
        };
        edits.push(digit_after(
            source,
            ProposedMark::Opening(opening),
            open_kind,
            proposal.opening_facts(),
            proposal.index(),
        )?);
        if let Some(closing) = proposal.closing_facts() {
            edits.push(digit_after(
                source,
                ProposedMark::Closing(opening),
                close_kind,
                closing,
                proposal.index(),
            )?);
        }
    }
    let spliced = mapped_edit_sites(source, &edits)
        .map_err(GateError::from)?
        .apply_verified()?
        .into_text();
    let readmitted = parse_source_with_parser(parser, &spliced)
        .admit(name, errors)
        .map_err(|refusal| OverlapSpliceError::Readmission(Box::new(refusal)))?
        .into_owned();
    let overlaps = FileOverlaps::of(readmitted.document());
    Ok(OverlapSplice {
        admitted: readmitted,
        overlaps,
    })
}

/// The edit inserting `index` right after one unindexed mark, once the
/// bytes at the mark's location are that mark.
fn digit_after(
    source: &str,
    mark: ProposedMark,
    kind: OverlapPointKind,
    facts: &PointFacts,
    index: OverlapIndex,
) -> Result<SpliceEdit, OverlapSpliceError> {
    let span = facts
        .mark_location()
        .span()
        .ok_or(OverlapSpliceError::Unlocated(mark))?;
    // The model's own writer spells the bare mark; no glyph is written here.
    let bare = OverlapPoint::new(Location::Unlocated, kind, None).to_string();
    if source.get(span.start()..span.end()) != Some(bare.as_str()) {
        return Err(OverlapSpliceError::NotAnUnindexedMark { mark, span });
    }
    Ok(SpliceEdit::new(
        EditTarget::InsertAt(span.end()),
        Replacement::new(index.to_string()),
        EditProvenance::Transform(TransformName::new(TRANSFORM)),
    ))
}
