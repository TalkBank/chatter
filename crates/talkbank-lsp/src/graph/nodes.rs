//! Borrowed morphology chunks and node identities for one dependency graph.

use talkbank_model::model::MorChunk;

/// Labels borrow the same chunk inventory used for model endpoint admission.
pub(super) struct GraphNodes<'view, 'source> {
    dependencies: &'view talkbank_model::alignment::GraDependencies<'source>,
}
impl<'view, 'source> GraphNodes<'view, 'source> {
    pub(super) fn new(
        dependencies: &'view talkbank_model::alignment::GraDependencies<'source>,
    ) -> Self {
        Self { dependencies }
    }
    pub(super) fn iter(
        &self,
    ) -> impl Iterator<Item = (talkbank_model::alignment::GraNodeId, GraphLabel<'source>)> {
        self.dependencies
            .nodes()
            .map(|(node, chunk)| (node, GraphLabel(chunk)))
    }
}

/// Render every model chunk variant directly into its final node label.
pub(super) struct GraphLabel<'utterance>(MorChunk<'utterance>);

impl std::fmt::Display for GraphLabel<'_> {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            MorChunk::Main(item) => item.main.lemma.fmt(output),
            MorChunk::PostClitic(_, word) => word.lemma.fmt(output),
            MorChunk::Terminator(terminator) => terminator.fmt(output),
        }
    }
}
