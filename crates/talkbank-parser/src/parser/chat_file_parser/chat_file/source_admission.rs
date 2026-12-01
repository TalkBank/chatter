//! Whole-file lexical observation before source-bound model lowering.

use crate::error::{ErrorSink, ParseErrors, ParseResult};
use crate::generated_views::{
    Document, LanguageNode, ParsedSource, SourceBindingError, SourceSlice,
};
use crate::parser::TreeSitterParser;
use talkbank_model::FragmentSource;

/// A tree together with the exact text it was parsed from.
///
/// The grammar runtime has two such owners and no other: a [`ParsedSource`],
/// which borrows its text for one pass over a file, and a [`Document`],
/// which owns its text across an editor's revisions. Whole-file lowering
/// reads either through this trait, so there is one lowering path and no
/// route by which a tree meets a text it was not parsed from.
pub(crate) trait ProducedSyntax {
    /// The root, bound to the producing text.
    fn root(&self) -> Result<SourceSlice<'_, '_>, SourceBindingError>;
    /// The root as a node of the admitted grammar, for reporting a root
    /// whose range could not be bound.
    fn root_node(&self) -> LanguageNode<'_>;
    /// The exact text the parser read.
    fn text(&self) -> &str;
}

impl ProducedSyntax for ParsedSource<'_> {
    fn root(&self) -> Result<SourceSlice<'_, '_>, SourceBindingError> {
        Self::root(self)
    }

    fn root_node(&self) -> LanguageNode<'_> {
        Self::root_node(self)
    }

    fn text(&self) -> &str {
        self.source()
    }
}

impl ProducedSyntax for Document {
    fn root(&self) -> Result<SourceSlice<'_, '_>, SourceBindingError> {
        Self::root(self)
    }

    fn root_node(&self) -> LanguageNode<'_> {
        Self::root_node(self)
    }

    fn text(&self) -> &str {
        Self::text(self)
    }
}

/// The producing tree a whole-file parse hands back beside its model: parse
/// residue, never a model. A local carrier because the residue trait and
/// the runtime's owners both live in other crates.
pub(crate) struct Produced<T>(pub(crate) T);

impl<T: ProducedSyntax> talkbank_model::ParseResidue for Produced<T> {}

/// A producing source whose lexical findings reached its lowering sink.
///
/// This is observation, not validity: malformed input still proceeds through
/// recovery. Private construction binds the observed bytes, producing CST and
/// diagnostic sink together. Consuming this carrier is the only entry to
/// whole-file lowering; a raw CST parse cannot skip the lexical prerequisite.
pub(crate) struct ObservedFileSource<'errors, E: ErrorSink, T> {
    parsed: T,
    errors: &'errors E,
}

impl<'source, 'errors, E: ErrorSink> ObservedFileSource<'errors, E, ParsedSource<'source>> {
    /// Admit coordinates, then observe the complete input before parsing,
    /// including bytes in tiers a later replacement plan may remove and bytes
    /// that grammar recovery hides. An oversized input must fail before its
    /// lexical scan can emit diagnostics for an unparseable source.
    pub(super) fn parse(
        parser: &TreeSitterParser,
        input: &'source str,
        errors: &'errors E,
    ) -> ParseResult<Self> {
        let source = FragmentSource::new(input, 0)
            .map_err(|error| ParseErrors::from(vec![error.into_diagnostic()]))?;
        talkbank_model::validation::report_control_characters(source.input(), errors);
        let parsed = parser.parse_admitted_source(source)?;
        Ok(Self { parsed, errors })
    }
}

impl<'errors, E: ErrorSink, T: ProducedSyntax> ObservedFileSource<'errors, E, T> {
    /// Observe the exact bytes of a tree already produced by a fragment probe.
    /// Its coordinates were admitted before parsing.
    pub(crate) fn from_parsed(parsed: T, errors: &'errors E) -> Self {
        talkbank_model::validation::report_control_characters(parsed.text(), errors);
        Self { parsed, errors }
    }

    /// Consume observation into lowering without replacing the source or sink.
    pub(super) fn into_parts(self) -> (T, &'errors E) {
        (self.parsed, self.errors)
    }
}
