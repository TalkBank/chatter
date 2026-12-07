//! A repair edit bound to the exact source it was parsed from.
//!
//! # Why repairs do not go through the canonical writer
//!
//! The canonical writer belongs to a valid transcript alone. A repair command
//! (`fix-s`, `retag-language`, `join-retrace`) fixes one defect in a file that
//! may keep others, so its result is often still invalid, and refusing to
//! write it would make the repair impossible to apply one defect at a time.
//! It also must not claim more than it did: it changed some lines, and every
//! other byte of the file is the author's.
//!
//! So a repair writes the ORIGINAL SOURCE BYTES plus its edit, and claims no
//! validity. [`EditedSource`] carries the output bytes, the edited model for
//! diagnostics, and the original source and origin for publication checks.
//!
//! # How the edit becomes byte ranges
//!
//! [`SourceBoundEdit::open`] admits a parse only when its model reproduces
//! the source byte for byte. The same streaming comparison binds every
//! original line to its contiguous slice of the source. The original bytes
//! and their origin travel together through [`SourceBoundEdit::finish`], which
//! walks the edited lines against the original ones: a line equal to an
//! original line is copied from that line's source slice verbatim; original
//! lines skipped over were removed; any other line is new or changed and is
//! rendered by its own line writer. The copied slices are untouched bytes,
//! and everything else is the edit's byte range.
//!
//! # Scope
//!
//! Only the in-place repair commands use this. It is not the general writer
//! for transforms: those produce new transcripts and validate them.

use std::borrow::Cow;
use std::ops::Range;

use talkbank_model::model::{ChatFile, ChatString, ChatWriter, Line};
use talkbank_model::{ChatFileEdit, ErrorFreeChatFile, RefusedChatEdit};

use crate::language_order::{DecidedOrder, OrderDecisions, Undecided};
use crate::language_vetting::{ItemsByLine, NotVetted, VettedItem, Vettings};

/// The parse did not reproduce its source, so no line owns a source slice
/// and an edit could not be bound to bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the parse does not reproduce its source byte for byte")]
pub struct NotReproducible;

/// A repair bound to its source bytes and original parse, carrying its current phase.
///
/// [`SourceBoundEdit::open`] starts a fresh draft. The editing phase can
/// produce [`EditedSource`].
#[derive(Debug)]
pub struct SourceBoundEdit<'source, Origin, Phase = Fresh> {
    source: Cow<'source, str>,
    origin: Origin,
    original: OriginalLines,
    edit: ChatFileEdit,
    phase: Phase,
}

/// The model still describes the original source and can accept external evidence.
#[derive(Debug)]
pub struct Fresh;

/// The caller can edit the model and finish the repair.
#[derive(Debug)]
pub struct Editing;

/// Utterance evidence admitted for the fresh draft's exact bytes.
#[derive(Debug)]
pub struct Vetted<'evidence, T>(&'evidence ItemsByLine<T>);

/// An order decision admitted for the fresh draft's exact bytes.
#[derive(Debug)]
pub struct Decided<'evidence>(&'evidence DecidedOrder);

#[derive(Debug)]
struct OriginalLine {
    value: Line,
    bytes: Range<usize>,
}

#[derive(Debug)]
struct OriginalLines {
    records: Vec<OriginalLine>,
    lookup: LineLookup,
}

/// Tracks strict source order while binding original lines to their bytes.
#[derive(Clone, Copy)]
enum ObservedStarts {
    Empty,
    Through(usize),
    General,
}

#[derive(Debug)]
enum LineLookup {
    /// Every original model line has a distinct, increasing location start.
    OrderedLocations,
    /// Original lines can be unlocated, share a location, or be reordered.
    DocumentOrder,
}

impl OriginalLines {
    fn capture<'file>(lines: impl ExactSizeIterator<Item = (&'file Line, Range<usize>)>) -> Self {
        let mut records = Vec::with_capacity(lines.len());
        let mut order = ObservedStarts::Empty;
        for (line, bytes) in lines {
            order = match order {
                ObservedStarts::Empty => {
                    source_start(line).map_or(ObservedStarts::General, ObservedStarts::Through)
                }
                ObservedStarts::Through(previous) => source_start(line)
                    .filter(|&start| previous < start)
                    .map_or(ObservedStarts::General, ObservedStarts::Through),
                ObservedStarts::General => ObservedStarts::General,
            };
            records.push(OriginalLine {
                value: line.clone(),
                bytes,
            });
        }
        let lookup = match order {
            ObservedStarts::Empty | ObservedStarts::Through(_) => LineLookup::OrderedLocations,
            ObservedStarts::General => LineLookup::DocumentOrder,
        };
        Self { records, lookup }
    }
}

fn source_start(line: &Line) -> Option<usize> {
    line.location().span().map(|span| span.start())
}

impl LineLookup {
    fn find(&self, remaining: &[OriginalLine], line: &Line) -> Option<usize> {
        let (first, later) = remaining.split_first()?;
        if &first.value == line {
            return Some(0);
        }
        // Equal model lines have equal locations. A source start can narrow
        // the search to one row, but the complete equality check still decides.
        let relative = match self {
            Self::OrderedLocations => {
                let start = source_start(line)?;
                let found = later
                    .binary_search_by_key(&Some(start), |original| source_start(&original.value))
                    .ok()?;
                (&later[found].value == line).then_some(found)
            }
            Self::DocumentOrder => later.iter().position(|original| &original.value == line),
        }?;
        Some(relative + 1)
    }
}

/// The edited file's bytes: original source outside the edit's ranges, the
/// edited lines inside them. Claims nothing about validity.
#[derive(Debug)]
pub struct EditedSource<'source, Origin> {
    source: Cow<'source, str>,
    origin: Origin,
    text: String,
    model: ChatFile,
}

impl<'source, Origin> SourceBoundEdit<'source, Origin> {
    /// Bind an error-free parse to the source it came from.
    ///
    /// # Errors
    /// [`NotReproducible`] when the model does not render as `source` byte
    /// for byte: an edit could otherwise also write whatever the parse lost.
    pub fn open(
        source: impl Into<Cow<'source, str>>,
        origin: Origin,
        parse: ErrorFreeChatFile,
    ) -> Result<Self, NotReproducible> {
        let source = source.into();
        let matched = parse
            .document()
            .canonical_source_lines(&source)
            .ok_or(NotReproducible)?;
        let original = OriginalLines::capture(matched);
        Ok(Self {
            source,
            origin,
            original,
            edit: parse.into_editable(),
            phase: Fresh,
        })
    }

    /// Open the model for an edit that needs no external evidence.
    pub fn begin_edit(self) -> SourceBoundEdit<'source, Origin, Editing> {
        self.with_phase(Editing)
    }

    /// Consume the fresh draft and bind utterance evidence for its exact bytes.
    /// The repair admits main-tier locations before applying changes.
    ///
    /// # Errors
    /// [`NotVetted`] when the evidence has no record for these bytes.
    pub fn bind<'e, T: VettedItem>(
        self,
        vettings: &'e Vettings<T>,
    ) -> Result<SourceBoundEdit<'source, Origin, Vetted<'e, T>>, NotVetted> {
        let items = vettings.of(&self.source).ok_or(NotVetted)?;
        Ok(self.with_phase(Vetted(items)))
    }

    /// Pair the model with the `@Languages` order decided on its exact
    /// bytes, for [`crate::language_order::reorder_languages`].
    ///
    /// # Errors
    /// [`Undecided`] when the decisions hold none for these bytes.
    pub fn bind_order<'e>(
        self,
        decisions: &'e OrderDecisions,
    ) -> Result<SourceBoundEdit<'source, Origin, Decided<'e>>, Undecided> {
        let decided = decisions.of(&self.source).ok_or(Undecided)?;
        Ok(self.with_phase(Decided(decided)))
    }
}

impl<'source, 'e, Origin, T> SourceBoundEdit<'source, Origin, Vetted<'e, T>> {
    pub(crate) fn into_vetted(
        self,
    ) -> (
        SourceBoundEdit<'source, Origin, Editing>,
        &'e ItemsByLine<T>,
    ) {
        let Vetted(items) = self.phase;
        (self.with_phase(Editing), items)
    }
}

impl<'source, 'e, Origin> SourceBoundEdit<'source, Origin, Decided<'e>> {
    pub(crate) fn into_decided(
        self,
    ) -> (SourceBoundEdit<'source, Origin, Editing>, &'e DecidedOrder) {
        let Decided(decided) = self.phase;
        (self.with_phase(Editing), decided)
    }
}

impl<'source, Origin, Phase> SourceBoundEdit<'source, Origin, Phase> {
    fn with_phase<Next>(self, phase: Next) -> SourceBoundEdit<'source, Origin, Next> {
        let Self {
            source,
            origin,
            original,
            edit,
            ..
        } = self;
        SourceBoundEdit {
            source,
            origin,
            original,
            edit,
            phase,
        }
    }

    /// The origin carried with the exact source bytes.
    pub fn origin(&self) -> &Origin {
        &self.origin
    }
}

impl<'source, Origin> SourceBoundEdit<'source, Origin, Editing> {
    /// The model for the caller's edit.
    pub fn model_mut(&mut self) -> &mut ChatFileEdit {
        &mut self.edit
    }

    pub(crate) fn source_and_model_mut(&mut self) -> (&str, &mut ChatFileEdit) {
        (&self.source, &mut self.edit)
    }

    /// Complete the edit: refuse recovery written by it, then copy every
    /// unchanged line's source bytes and render only the changed ones.
    ///
    /// # Errors
    /// The edit left a line that did not parse.
    pub fn finish(self) -> Result<EditedSource<'source, Origin>, RefusedChatEdit> {
        let edited = self.edit.admit()?.into_document();
        let text = ChatString::render_with_capacity(self.source.len(), |sink| {
            let mut remaining = self.original.records.as_slice();
            for line in edited.lines() {
                if let Some(offset) = self.original.lookup.find(remaining, line) {
                    let original = &remaining[offset];
                    sink.write_str(&self.source[original.bytes.clone()])?;
                    remaining = &remaining[offset + 1..];
                } else {
                    line.write_file_line(sink)?;
                }
            }
            Ok(())
        });
        Ok(EditedSource {
            source: self.source,
            origin: self.origin,
            text,
            model: edited,
        })
    }
}

impl<'source, Origin> EditedSource<'source, Origin> {
    /// The bytes to write.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The edited model, to report the diagnostics that remain. Read-only;
    /// it is not a writer's input.
    pub fn model(&self) -> &ChatFile {
        &self.model
    }

    /// Release the original bytes and origin together with the edited output.
    pub fn into_parts(self) -> (Cow<'source, str>, Origin, String, ChatFile) {
        (self.source, self.origin, self.text, self.model)
    }
}
