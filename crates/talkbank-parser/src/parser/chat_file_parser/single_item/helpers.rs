//! Shared helpers for single-item parse entry points.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::generated_views::{
    AsRawNode, MainTierNode, ParsedSource, Placement, SourceBound, SourceFileNode,
    SourceSelectedMember, StandaloneWordNode, source_file,
};
use crate::parser::typed_cst::CstFailure;

/// The root view owns both the selected fragment and its surplus evidence.
pub(super) struct FragmentRoot<'tree, 'source>(source_file::SourceView<'tree, 'source>);

pub(super) enum FragmentChoice<'tree, 'source> {
    MainTier(SourceBound<'tree, 'source, MainTierNode<'tree>>),
    StandaloneWord(SourceBound<'tree, 'source, StandaloneWordNode<'tree>>),
}

impl<'tree, 'source> FragmentRoot<'tree, 'source> {
    pub(super) fn inspect(
        parsed: &'tree ParsedSource<'source>,
    ) -> Result<Option<Self>, CstFailure> {
        let Some(file) = parsed.root()?.typed::<SourceFileNode>() else {
            return Ok(None);
        };
        let mut cursor = file.raw_node().walk();
        Ok(Some(Self(source_file::SourceView::of(file, &mut cursor)?)))
    }

    pub(super) fn choice(&self) -> Option<FragmentChoice<'tree, 'source>> {
        match self.0.body() {
            source_file::Choice0::Alternative2(SourceSelectedMember::Present(tier)) => {
                tier.typed::<MainTierNode>().map(FragmentChoice::MainTier)
            }
            source_file::Choice0::Alternative6(SourceSelectedMember::Present(word)) => word
                .typed::<StandaloneWordNode>()
                .map(FragmentChoice::StandaloneWord),
            source_file::Choice0::Alternative0(_)
            | source_file::Choice0::Alternative1(_)
            | source_file::Choice0::Alternative2(SourceSelectedMember::Missing(_))
            | source_file::Choice0::Alternative3(_)
            | source_file::Choice0::Alternative4(_)
            | source_file::Choice0::Alternative5(_)
            | source_file::Choice0::Alternative6(SourceSelectedMember::Missing(_))
            | source_file::Choice0::Absent => None,
        }
    }

    pub(super) fn is_document(&self) -> bool {
        matches!(
            self.0.body(),
            source_file::Choice0::Alternative0(SourceSelectedMember::Present(_))
        )
    }

    pub(super) fn has_surplus(&self) -> bool {
        self.0
            .walk()
            .children()
            .iter()
            .any(|(_, placement)| matches!(placement, Placement::Extra | Placement::Listed(_)))
    }
}

/// Minimal valid CHAT file headers required for parsing isolated items
///
/// A truly minimal valid CHAT file must have:
/// 1. @UTF8
/// 2. @Begin
/// 3. @Languages: (at least one language)
/// 4. @Participants: (at least one participant)
/// 5. @ID: (matching the participant)
/// 6. @End
pub(crate) const MINIMAL_CHAT_PREFIX: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n";
/// Closing `@End` marker that terminates the synthetic wrapper document.
pub(crate) const MINIMAL_CHAT_SUFFIX: &str = "@End\n";
