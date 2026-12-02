//! Write proposed CA overlap indices into an admitted transcript, byte-exact.
//!
//! A converter writes unindexed overlap marks, asks the pairing query which
//! indices settle its sets, and then needs those digits in the text. The
//! query is built over the admitted transcript itself
//! ([`AdmittedOverlapQuery`]), so the proposals, the answer and the
//! [`SoundPairing`] the splice consumes all carry that transcript: the
//! source the digits go into is reached through the types, and proposals
//! made for another transcript cannot be handed in.
//!
//! [`splice_overlap_indices`] takes only a sound pairing, one whose written
//! result has no E347 and no E348. It inserts each digit right after its
//! mark (the opening, and the bare end of its region when the region is
//! closed) through the splice engine, so every other byte is the input's
//! ([`crate::splice::MappedPlan::apply_verified`] checks the untouched bytes
//! before the text is read), then admits the result again and returns it
//! with its recomputed relation.
//!
//! ```text
//! &AdmittedSourceChat --AdmittedOverlapQuery::of--> AdmittedOverlapQuery
//!     --IndexProposals::new--> IndexProposals --pair--> PairingAnswer
//!     --sound--> SoundPairing
//!     --splice_overlap_indices--> OverlapSplice { AdmittedSourceChat, FileOverlaps }
//! ```
//!
//! Canonical rewriting is a separate pass: nothing here re-serializes the
//! model.

use talkbank_model::model::overlaps::{
    Admitted, FileOverlaps, OpeningId, OverlapDocument, OverlapFile, OverlapQuery, PointFacts,
    ProposalMark, SoundPairing,
};
use talkbank_model::model::{OverlapIndex, OverlapPointKind, TranscriptName};
use talkbank_model::{DocumentParser, ErrorSink, Span};

use crate::splice::{
    EditProvenance, EditTarget, GateError, Replacement, SpliceEdit, TransformName,
    mapped_edit_sites,
};
use crate::{AdmittedSourceChat, ValidatedParseError, parse_source_with_parser};

/// The name the splice gives its edits' provenance.
const TRANSFORM: &str = "overlap-index";

/// An admitted transcript's model is the file its overlap query is about;
/// the query keeps the transcript, and with it the source the splice
/// writes into. Validation admitted it, so it has no E347 or E348 as
/// written, and an unsound answer about it is an `AdmittedImplication`.
impl OverlapDocument for AdmittedSourceChat<'_> {
    type AsWritten = Admitted;

    fn overlap_file(&self) -> OverlapFile<'_, Admitted> {
        OverlapFile::admitted(self.valid_file())
    }
}

/// An overlap query over an admitted transcript: the transcript, held by
/// reference, and the relation built from its document. Build it with
/// `AdmittedOverlapQuery::of(&admitted)`; proposals admitted against it,
/// and the pairing answers they produce, carry the transcript to
/// [`splice_overlap_indices`].
pub type AdmittedOverlapQuery<'a> = OverlapQuery<'a, AdmittedSourceChat<'a>>;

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

impl ProposedMark {
    /// The kind of mark the source holds at its location.
    #[must_use]
    pub const fn kind(self) -> OverlapPointKind {
        match self {
            Self::Opening(opening) => opening.kind(),
            Self::Closing(opening) => opening.closing_kind(),
        }
    }
}

/// Why proposed indices were not written.
#[derive(Debug, thiserror::Error)]
pub enum OverlapSpliceError {
    /// A mark carries no source location, so its bytes cannot be found.
    /// Chatter's parsers locate every mark; a model admitted through another
    /// `DocumentParser` (the trait is open) need not.
    #[error("{0:?} has no source location")]
    Unlocated(ProposedMark),
    /// The bytes at a mark's location are not that unindexed mark. Chatter's
    /// parsers locate a mark at exactly its glyph; another `DocumentParser`
    /// need not, and a digit written at a wrong location could be admitted.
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
    /// The spliced text is not admitted. A sound pairing produces no E347 or
    /// E348, so this is another refusal of the written text.
    #[error(transparent)]
    Readmission(Box<ValidatedParseError>),
}

/// Insert each proposal of a sound pairing after its opening mark (and after
/// the bare end of its region, when closed), admit the result, and return it
/// with its relation.
///
/// The relation is built again from the readmitted transcript: the
/// pairing's relation has the same pairing but the input's byte locations,
/// which every inserted digit shifts.
///
/// # Errors
/// [`OverlapSpliceError`]: a mark whose bytes are not where its location
/// says, an engine refusal, or a spliced text that does not pass parsing and
/// full validation.
pub fn splice_overlap_indices(
    pairing: SoundPairing<'_, '_, AdmittedSourceChat<'_>>,
    parser: &impl DocumentParser,
    name: TranscriptName<'_>,
    errors: &impl ErrorSink,
) -> Result<OverlapSplice, OverlapSpliceError> {
    let source = pairing.proposals().query().document().source();
    let mut edits = Vec::new();
    for proposal in pairing.proposals().proposals() {
        for (mark, facts) in proposal.marks() {
            let mark = match mark {
                ProposalMark::Opening(opening) => ProposedMark::Opening(opening),
                ProposalMark::Closing(opening) => ProposedMark::Closing(opening),
            };
            edits.push(digit_after(source, mark, facts, proposal.index())?);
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
/// bytes at the mark's location are that mark's bare glyph.
fn digit_after(
    source: &str,
    mark: ProposedMark,
    facts: &PointFacts,
    index: OverlapIndex,
) -> Result<SpliceEdit, OverlapSpliceError> {
    let span = facts
        .mark_location()
        .span()
        .ok_or(OverlapSpliceError::Unlocated(mark))?;
    if source.get(span.start()..span.end()) != Some(mark.kind().glyph()) {
        return Err(OverlapSpliceError::NotAnUnindexedMark { mark, span });
    }
    Ok(SpliceEdit::new(
        EditTarget::InsertAt(span.end()),
        Replacement::new(index.to_string()),
        EditProvenance::Transform(TransformName::new(TRANSFORM)),
    ))
}
