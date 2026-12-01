//! Admit and lower a grammar-proven flattened main tier at EOF.

use crate::generated_views::{
    AsRawNode, Bound, BulletNode, BulletSeparatorNode, ColonNode, ContentsNode, FinalCodesNode,
    FromKind, Generated, LangcodeNode, LanguageNode, LinkersNode, Raw, SepTrailingSpaceNode,
    SourceBound, SourceSlice, SpeakerNode, StarNode, TabNode, TerminatorChoice, WhitespacesNode,
};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::main_tier::structure::{
    contents::parse_main_tier_contents,
    convert::{
        TierBodyData, UtteranceEndTail, decode_language_precode, parse_final_codes, parse_linkers,
        parse_tail_bullet, unreadable_ending,
    },
    terminator::terminator_from_choice,
};
use crate::parser::typed_cst::{ReportedCstFailure, report_admission};
use talkbank_model::model::{MainTier, SpeakerCode};
use talkbank_model::{ErrorSink, Span, UnreadableLastLine};
use tree_sitter::Node;

/// The backstop only needs to recognize the grammar shape. Lowering reads the
/// same positions through generated source fields and retains their outcome.
/// Either way a child is classified by the runtime, in the form its carrier
/// can hold: the bare kind for a node, the source-bound kind for a slice.
trait TerminalChild<'tree>: AsRawNode<'tree> + Copy {
    type Read<T: FromKind<'tree, Generated>>;

    fn read<T: FromKind<'tree, Generated>>(self) -> Option<Self::Read<T>>;
}

impl<'tree> TerminalChild<'tree> for LanguageNode<'tree> {
    type Read<T: FromKind<'tree, Generated>> = T::In<Raw>;

    fn read<T: FromKind<'tree, Generated>>(self) -> Option<T::In<Raw>> {
        self.typed::<T>()
    }
}

impl<'tree, 'source> TerminalChild<'tree> for SourceSlice<'tree, 'source> {
    type Read<T: FromKind<'tree, Generated>> = T::In<Bound<'source>>;

    fn read<T: FromKind<'tree, Generated>>(self) -> Option<T::In<Bound<'source>>> {
        self.typed::<T>()
    }
}

fn take_present<'tree, C, T>(
    fields: &mut std::iter::Peekable<impl Iterator<Item = C>>,
    end: &mut usize,
) -> Option<C::Read<T>>
where
    C: TerminalChild<'tree>,
    T: FromKind<'tree, Generated>,
{
    let child = *fields.peek()?;
    let raw = child.raw_node();
    if raw.is_missing() {
        return None;
    }
    let slot = child.read::<T>()?;
    fields.next();
    *end = raw.end_byte();
    Some(slot)
}

/// Recognize the optional bullet and the rest of the terminal token run.
enum FlatTiming<B> {
    NoBullet,
    Bullet(B),
}

impl<B> FlatTiming<B> {
    fn bullet(self) -> Option<B> {
        match self {
            Self::NoBullet => None,
            Self::Bullet(bullet) => Some(bullet),
        }
    }
}

fn recognize_timing<'tree, C: TerminalChild<'tree>>(
    remaining: &mut std::iter::Peekable<impl Iterator<Item = C>>,
    end: &mut usize,
) -> Option<FlatTiming<C::Read<BulletNode<'tree>>>> {
    let bullet = if take_present::<C, BulletSeparatorNode>(remaining, end).is_some() {
        take_present(remaining, end)?
    } else {
        let _ = take_present::<C, WhitespacesNode>(remaining, end);
        let Some(bullet) = take_present(remaining, end) else {
            return Some(FlatTiming::NoBullet);
        };
        bullet
    };
    let _ = take_present::<C, WhitespacesNode>(remaining, end);
    Some(FlatTiming::Bullet(bullet))
}

/// A typed final tier exposed as siblings by the EOF recovery wrapper.
struct FlatTail<'tree, C: TerminalChild<'tree>> {
    star: C::Read<StarNode<'tree>>,
    speaker: C::Read<SpeakerNode<'tree>>,
    colon: C::Read<ColonNode<'tree>>,
    linkers: Option<C::Read<LinkersNode<'tree>>>,
    language: Option<C::Read<LangcodeNode<'tree>>>,
    contents: C::Read<ContentsNode<'tree>>,
    terminator: Option<C::Read<TerminatorChoice<'tree>>>,
    postcodes: Option<C::Read<FinalCodesNode<'tree>>>,
    timing: FlatTiming<C::Read<BulletNode<'tree>>>,
}

impl<'tree, C: TerminalChild<'tree>> FlatTail<'tree, C> {
    fn recognize(first: C, remaining: impl Iterator<Item = C>, eof: usize) -> Option<Self> {
        // Consume only present leaves from this one source-tail cursor. An
        // optional position can leave the next leaf for the following slot.
        let mut remaining = std::iter::once(first).chain(remaining).peekable();
        let mut end = first.raw_node().start_byte();
        let star = take_present(&mut remaining, &mut end)?;
        let speaker = take_present(&mut remaining, &mut end)?;
        let colon = take_present(&mut remaining, &mut end)?;
        take_present::<C, TabNode>(&mut remaining, &mut end)?;
        let _ = take_present::<C, SepTrailingSpaceNode>(&mut remaining, &mut end);
        let linkers = take_present(&mut remaining, &mut end);
        let language = match take_present(&mut remaining, &mut end) {
            Some(langcode) => {
                take_present::<C, WhitespacesNode>(&mut remaining, &mut end)?;
                Some(langcode)
            }
            None => None,
        };
        let contents = take_present(&mut remaining, &mut end)?;
        let terminator = take_present(&mut remaining, &mut end);
        let postcodes = take_present(&mut remaining, &mut end);
        let timing = recognize_timing(&mut remaining, &mut end)?;
        if end != eof || remaining.next().is_some() {
            return None;
        }
        Some(Self {
            star,
            speaker,
            colon,
            linkers,
            language,
            contents,
            terminator,
            postcodes,
            timing,
        })
    }
}

/// A flattened terminal tier whose generated fields retain the producing
/// tree and admitted ranges. Only this form can construct a main tier.
pub(crate) struct FlattenedMainTier<'tree, 'source> {
    locations: talkbank_model::MainTierLocations,
    star: Node<'tree>,
    speaker: &'source str,
    linkers: Option<SourceBound<'tree, 'source, LinkersNode<'tree>>>,
    language: Option<SourceBound<'tree, 'source, LangcodeNode<'tree>>>,
    contents: SourceBound<'tree, 'source, ContentsNode<'tree>>,
    terminator: Option<TerminatorChoice<'tree, Bound<'source>>>,
    postcodes: Option<SourceBound<'tree, 'source, FinalCodesNode<'tree>>>,
    bullet: Option<SourceBound<'tree, 'source, BulletNode<'tree>>>,
}

impl<'tree, 'source> FlattenedMainTier<'tree, 'source> {
    pub(crate) fn admit(displaced: &[SourceSlice<'tree, 'source>], start: usize) -> Option<Self> {
        let mut suffix = displaced.get(start..)?.iter().copied();
        let first = suffix.next()?;
        let end = first.source().len();
        let tail = FlatTail::recognize(first, suffix, end)?;
        let star = tail.star.raw_node();
        let speaker = tail.speaker;
        let colon = tail.colon.raw_node();
        Some(Self {
            locations: talkbank_model::MainTierLocations {
                line: Span::new(star.start_byte(), end).into(),
                speaker: span_of(speaker.raw_node()).into(),
                content: Span::new(colon.end_byte(), end).into(),
            },
            star,
            speaker: speaker.text(),
            linkers: tail.linkers,
            language: tail.language,
            contents: tail.contents,
            terminator: tail.terminator,
            postcodes: tail.postcodes,
            bullet: tail.timing.bullet(),
        })
    }

    pub(crate) fn lower(self, errors: &impl ErrorSink) -> Result<MainTier, ReportedCstFailure> {
        let source = self.contents.source();
        let linkers = self.linkers.map(|slot| parse_linkers(slot, errors));
        let language_code = self
            .language
            .and_then(|slot| decode_language_precode(slot, errors));
        let content = parse_main_tier_contents(self.contents, errors);
        let postcodes = self.postcodes.map(|slot| parse_final_codes(slot, errors));
        let bullet = self.bullet.map(|slot| parse_tail_bullet(slot, errors));
        // The ending's nodes: an ERROR inside one starts the tier's
        // unreadable ending, as it does in a tier body's `utterance_end`.
        let ending: Vec<Node<'_>> = self
            .terminator
            .as_ref()
            .map(AsRawNode::raw_node)
            .into_iter()
            .chain(self.postcodes.as_ref().map(AsRawNode::raw_node))
            .chain(self.bullet.as_ref().map(AsRawNode::raw_node))
            .collect();
        let body = (|| -> Result<_, crate::CstFailure> {
            let mut tail = UtteranceEndTail {
                terminator: self.terminator.as_ref().map(terminator_from_choice),
                postcodes: postcodes.transpose()?.unwrap_or_default(),
                bullet: bullet.transpose()?,
            };
            let unreadable_ending = unreadable_ending(
                crate::parser::tree_parsing::main_tier::content::Past::none(),
                &ending,
                source,
                &mut tail,
            );
            Ok(TierBodyData {
                linkers: linkers.transpose()?.unwrap_or_default(),
                language_code,
                content: content?,
                terminator: tail.terminator,
                postcodes: tail.postcodes,
                bullet: tail.bullet,
                unreadable_ending,
            })
        })();
        report_admission(body, self.star, source, errors)
            .map(|body| body.into_main(self.locations, SpeakerCode::new(self.speaker)))
    }
}

/// A displaced main-tier start that owns the unreadable last line of the
/// input: E321's line ([`UnreadableLastLine`]). The document has already
/// refused the ordinary flattened and wrapped shapes, and observed no `@End`.
pub(crate) fn rejected_terminal_main(field: SourceSlice<'_, '_>) -> Option<UnreadableLastLine> {
    let raw = field.raw_node();
    field.typed::<StarNode>()?;
    UnreadableLastLine::of_input(field.source(), raw.start_byte())
}

impl<'tree> FlattenedMainTier<'tree, '_> {
    /// E321's line, when this tier, whose nodes are `parts`, holds an
    /// unreadable stretch (see `refused_last_line`). A flattened tier owns the rest of the
    /// input, so it is the last line whenever it is one CHAT line.
    pub(crate) fn refused_last_line(
        &self,
        parts: impl Iterator<Item = Node<'tree>>,
    ) -> Option<UnreadableLastLine> {
        refused_last_line_of(self.star.start_byte(), parts, self.contents.source())
    }
}

/// E321's line, when the main tier whose CST is `node`, in `source`, is
/// the input's last line and holds a stretch the grammar could not read.
/// The caller has established that no `@End` was observed before it.
///
/// "A stretch the grammar could not read" is the grammar's own fact on both
/// parsers: here an ERROR node in the line's tree; in re2c the grammar
/// refused the line or kept an unreadable stretch of it. A MISSING node is a
/// missing element, named by its own code, not an unreadable stretch.
pub(crate) fn refused_last_line(
    node: tree_sitter::Node<'_>,
    source: &str,
) -> Option<UnreadableLastLine> {
    refused_last_line_of(node.start_byte(), std::iter::once(node), source)
}

/// [`refused_last_line`] over a line whose nodes are `parts`, from `start`.
fn refused_last_line_of<'tree>(
    start: usize,
    mut parts: impl Iterator<Item = tree_sitter::Node<'tree>>,
    source: &str,
) -> Option<UnreadableLastLine> {
    let last = UnreadableLastLine::of_input(source, start)?;
    parts.any(holds_error_node).then_some(last)
}

/// Whether `node` is, or holds at any depth, an ERROR node. Only subtrees
/// whose `has_error` is set (ERROR or MISSING inside) are entered.
fn holds_error_node(node: Node<'_>) -> bool {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node.is_error() {
            return true;
        }
        let mut cursor = node.walk();
        pending.extend(node.children(&mut cursor).filter(Node::has_error));
    }
    false
}

/// A structural probe for an ERROR wrapper. It does not issue lowering
/// authority or accept arbitrary text in place of a grammar position.
pub(crate) fn is_flattened_terminal<'tree>(
    first: LanguageNode<'tree>,
    tail: impl Iterator<Item = LanguageNode<'tree>>,
    source: &str,
) -> bool {
    FlatTail::recognize(first, tail, source.len()).is_some()
        && source.get(first.node().start_byte()..).is_some()
}
