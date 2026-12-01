//! One checked mapping and the immutable source from which it was computed.

use super::engine::{EditProvenance, EditTarget, Replacement, SpliceEdit, SpliceError};
use talkbank_model::Span;

mod offsets;
use offsets::{MappedPrefix, OffsetOverflow};

/// One edit's immutable original and resulting byte coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MappedEdit {
    original: Span,
    spliced: Span,
    provenance: EditProvenance,
    replacement: Replacement,
}

impl MappedEdit {
    /// The replaced original span, or its insertion point.
    pub fn original(&self) -> Span {
        self.original
    }
    /// The resulting replacement's span, including a zero-width deletion.
    pub fn spliced(&self) -> Span {
        self.spliced
    }
    /// The edit's recorded origin.
    pub fn provenance(&self) -> &EditProvenance {
        &self.provenance
    }
    /// The requested replacement text.
    pub fn replacement(&self) -> &Replacement {
        &self.replacement
    }
}

impl From<OffsetOverflow> for SpliceError {
    fn from(OffsetOverflow { base, added }: OffsetOverflow) -> Self {
        Self::OffsetOverflow { base, added }
    }
}

/// Candidate edits whose bounds and UTF-8 boundaries were checked on this source.
struct BoundedEdits<'source, 'edits> {
    source: BoundedSource<'source>,
    edits: &'edits [SpliceEdit],
}

impl<'source, 'edits> BoundedEdits<'source, 'edits> {
    fn admit(source: &'source str, edits: &'edits [SpliceEdit]) -> Result<Self, SpliceError> {
        let source = BoundedSource::admit(source);
        for edit in edits {
            source.validate(edit)?;
        }
        Ok(Self { source, edits })
    }

    fn map(self) -> Result<MappedPlan<'source>, SpliceError> {
        let Self { source, edits } = self;
        let mut sorted: Vec<&SpliceEdit> = edits.iter().collect();
        sorted.sort_unstable_by_key(|edit| edit.target().start_offset());
        let mut mapped: Vec<MappedEdit> = Vec::with_capacity(sorted.len());
        let mut prefix = MappedPrefix::empty();
        for edit in sorted {
            let original = match *edit.target() {
                EditTarget::Replace(span) => span,
                EditTarget::InsertAt(offset) => Span::at(offset),
            };
            let start = original.start();
            if let Some(previous) = mapped.last()
                && (previous.original.start() == start || start < prefix.source_end())
            {
                return Err(SpliceError::Overlap {
                    earlier: previous.provenance.clone(),
                    later: edit.provenance().clone(),
                });
            }
            let (next, output) =
                prefix.extend(start, original.end(), edit.replacement().as_str().len())?;
            mapped.push(MappedEdit {
                original,
                spliced: Span::new(output.start, output.end),
                provenance: edit.provenance().clone(),
                replacement: edit.replacement().clone(),
            });
            prefix = next;
        }
        let output_len = prefix.finish(source.len)?;
        Ok(MappedPlan {
            source,
            mapped,
            output_len,
        })
    }
}

#[derive(Debug)]
struct BoundedSource<'source> {
    text: &'source str,
    len: usize,
}

impl<'source> BoundedSource<'source> {
    fn admit(text: &'source str) -> Self {
        Self {
            text,
            len: text.len(),
        }
    }

    fn validate(&self, edit: &SpliceEdit) -> Result<(), SpliceError> {
        match *edit.target() {
            EditTarget::Replace(span) => {
                if span.end() > self.len {
                    return Err(SpliceError::OutOfBounds {
                        span,
                        len: self.len,
                    });
                }
                if span.start() == span.end() {
                    return Err(SpliceError::EmptyReplaceRange { span });
                }
                for offset in [span.start(), span.end()] {
                    if !self.text.is_char_boundary(offset) {
                        return Err(SpliceError::NotCharBoundary { offset });
                    }
                }
            }
            EditTarget::InsertAt(offset) => {
                if offset > self.len {
                    return Err(SpliceError::OutOfBounds {
                        span: Span::at(offset),
                        len: self.len,
                    });
                }
                if !self.text.is_char_boundary(offset) {
                    return Err(SpliceError::NotCharBoundary { offset });
                }
            }
        }
        Ok(())
    }
}

/// A mapping issued against its exact retained source, including output extent.
///
/// Read-only sites describe geometry, not catalog policy or source/model origin.
/// The internal assembly and byte verifier take this owner, never a separately
/// replaceable source and site slice.
///
/// Every field is private, so no caller outside the crate can write the
/// literal, even with a value of the right type for each field (E0451, a
/// private field):
///
/// Guards: a source-bound mapping cannot be forged from independent fields.
/// Kind: contract
/// Not a type: this compiler control pins a public capability restriction because the external struct-literal caller must remain rejected when the private geometry/source representation changes.
/// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0451
/// use talkbank_transform::splice::MappedPlan;
/// let forged: MappedPlan<'static> = MappedPlan {
///     source: todo!(),
///     mapped: todo!(),
///     output_len: 0,
/// };
/// ```
#[derive(Debug)]
pub struct MappedPlan<'source> {
    source: BoundedSource<'source>,
    mapped: Vec<MappedEdit>,
    output_len: usize,
}

impl<'source> MappedPlan<'source> {
    /// The exact source against which targets and UTF-8 boundaries were admitted.
    pub fn source(&self) -> &'source str {
        self.source.text
    }
    /// Read-only computed sites; these do not themselves issue a mapping owner.
    pub fn sites(&self) -> &[MappedEdit] {
        &self.mapped
    }

    /// Assemble from this mapping once; byte verification remains a next phase.
    pub(super) fn assemble(self) -> AssembledSplice<'source> {
        let mut text = String::with_capacity(self.output_len);
        let mut cursor = 0;
        for edit in &self.mapped {
            text.push_str(&self.source.text[cursor..edit.original.start()]);
            text.push_str(edit.replacement.as_str());
            cursor = edit.original.end();
        }
        text.push_str(&self.source.text[cursor..]);
        AssembledSplice { plan: self, text }
    }
}

impl std::ops::Deref for MappedPlan<'_> {
    type Target = [MappedEdit];
    fn deref(&self) -> &Self::Target {
        self.sites()
    }
}

/// The assembly and its producer-owned mapping, before byte verification.
pub(super) struct AssembledSplice<'source> {
    pub(super) plan: MappedPlan<'source>,
    pub(super) text: String,
}

impl AssembledSplice<'_> {
    pub(super) fn into_text(self) -> String {
        self.text
    }
}

/// Validate, order and map candidates, retaining their actual source.
///
/// Same-start edits and intersecting extents refuse; adjacent replacements do
/// not. Output offsets use checked `usize` arithmetic. No CHAT-size, validity, health or semantic policy is added.
pub fn mapped_edit_sites<'source>(
    source: &'source str,
    edits: &[SpliceEdit],
) -> Result<MappedPlan<'source>, SpliceError> {
    BoundedEdits::admit(source, edits)?.map()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: the mapping adapter exports the public overflow variant and the original operands.
    /// Kind: boundary
    /// Not a type: the coordinate proof establishes the private failure payload. The
    ///   public error conversion separately chooses the variant and field order.
    /// State: pure numeric input represents an insertion at the machine-width limit.
    ///   No string or parser is needed to reach this conversion.
    /// Concurrency: none
    #[test]
    fn spliced_offsets_refuse_overflow_instead_of_wrapping() {
        let prefix = MappedPrefix::empty();
        assert!(matches!(
            prefix
                .extend(usize::MAX, usize::MAX, 1)
                .map_err(SpliceError::from),
            Err(SpliceError::OffsetOverflow {
                base: usize::MAX,
                added: 1
            })
        ));
    }
}
