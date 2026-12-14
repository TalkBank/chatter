//! The typed pass over a main-tier `contents` sequence.
//!
//! The grammar states what each token and bracketed construct is, and the
//! nesting it can state without ambiguity. This pass states ATTACHMENT and
//! ORDER: which item a replacement or annotation belongs to, where the
//! terminator, postcodes and bullet may stand, and that an enclosed construct
//! carries no terminator. The rules are the CHAT manual's (Utterances, Group
//! Scopes, Annotations) as the spec examples record them; the tables in this
//! module and in the chat-format book are the statement of the transitions.
//!
//! # The state graph
//!
//! A host is always in one of [`HostState`]'s states:
//!
//! - a host waiting for its marks (`Word`, `Replaced`, `Marked`, `GroupOwed`),
//! - nothing waiting (`Open`).
//!
//! A TIER's driver wraps that in [`TierState`], which may instead be at the
//! ending. An ENCLOSED sequence (inside a group, quotation, phonological or
//! sign group) has no ending state at all: its state IS [`HostState`], so an
//! ending there is not merely refused, it cannot be represented.
//!
//! Each host state is its own type carrying exactly the data that state has,
//! and each move is a method that consumes the state it leaves:
//! [`WordPending::replace`] exists, while `ReplacedPending` and
//! `MarkedPending` have no `replace` at all. A host is folded with the
//! existing [`fold_marker_chain`] only when it closes.
//!
//! Every match over a state is exhaustive and has no catch-all arm
//! (`clippy::wildcard_enum_match_arm` is denied workspace-wide), so a new item
//! kind or state does not compile until every state says what it does with it.
//!
//! Each pending state carries its HULL: the construct from the host's start
//! through its last attached mark. The hull is what `fold_marker_chain`
//! needs, and comparing the next item's start with the hull's end is how a
//! mark glued to its host (`hello[!]`, `word[: foo]`, `.[+ bch]`,
//! `[?][!]`) is caught: a bracketed code takes a space before it (E757).
//!
//! # The ending
//!
//! The tier ending is the model's own [`TierEnding`]: no terminator, or a
//! terminator with its postcodes. The phases here ([`TerminatedPending`],
//! [`PostcodedPending`], [`ClosedPending`]) each hold exactly their fields,
//! and [`EndingPhase::into_model`] converts once, totally, to that type plus
//! the terminal bullet. A postcode with no terminator cannot be built, so the
//! tier driver refuses one (E783) rather than inventing an ending the model
//! cannot hold.
//!
//! # Refusals
//!
//! Every item the pass cannot place is refused for one [`Refusal`], and each
//! refusal is one rule with its own error code, reported once at the refused
//! item: an annotation with no host (E759), a replacement not directly after
//! its word (E781), anything after the ending (E782), a postcode with no
//! terminator before it (E783), and a terminator or postcode inside an
//! enclosed scope (E784). A group with no annotation is E342, reported when
//! the group closes.
//!
//! # What this does not give
//!
//! The compiler proves every (state, item) pair is handled, not that each arm
//! is right. `TierContent`'s builders admit an ending as a value, and the re2c
//! parser builds the model separately, so this pass is not the model's only
//! producer. What the model holds for a refused item is recovery, out of scope
//! by standing ruling: a refused item is kept as the model's existing
//! unreadable recovery under its refusal's code, so no written byte is lost.

use talkbank_model::model::NonEmptyVec;
use talkbank_model::{BulletState, Span, TierEnding, UnreadableContent};

use crate::error::{ErrorCode, ErrorSink, ParseError};
use crate::model::{
    Group, Postcode, ReplacedWord, Replacement, ScopedUnknown, Terminator, UtteranceContent, Word,
};

use super::super::annotations::ParsedAnnotation;
use super::marker_chain::{MarkerSeed, fold_marker_chain};

/// One lowered item of a `contents` sequence, in source order.
pub(crate) enum Item {
    /// A host a mark can attach to.
    Host(Host),
    /// A scoped annotation or a retrace marker.
    Annotation(ParsedAnnotation),
    /// A `[: ...]` replacement.
    Replacement {
        replacement: Replacement,
        span: Span,
    },
    /// Any other content item (pause, separator, overlap point, marker, ...).
    Other {
        content: UtteranceContent,
        span: Span,
    },
    /// A media bullet.
    Bullet { bullet: BulletState, span: Span },
    /// The utterance terminator and the span it was written at.
    Terminator { terminator: Terminator, span: Span },
    /// One tier-level postcode and the span it was written at.
    Postcode { postcode: Postcode, span: Span },
    /// A bracketed code no known code's rule reads where it stands
    /// (`[" zho]`, or `[- spa]` after a word), the grammar's
    /// `unknown_bracketed_code`, by its label and text. Always refused (E207).
    UnknownCode { code: ScopedUnknown, span: Span },
}

impl Item {
    /// Where a bracketed code (annotation, replacement or postcode) starts;
    /// `None` for every other item, which the gap rule does not cover.
    fn bracketed_start(&self) -> Option<usize> {
        match self {
            Self::Annotation(mark) => Some(mark.span().start()),
            Self::Replacement { span, .. }
            | Self::Postcode { span, .. }
            | Self::UnknownCode { span, .. } => Some(span.start()),
            Self::Host(_) | Self::Other { .. } | Self::Bullet { .. } | Self::Terminator { .. } => {
                None
            }
        }
    }
}

/// Why the pass refused an item. Each reason is one rule with its own code
/// (its spec page under `spec/rules/` states the rule), so the report names
/// the rule that was broken where the item was written.
enum Refusal {
    /// E759: a mark with no host before it.
    NoHost(Mark),
    /// E781: a replacement after something other than a bare word.
    ReplacementNotAfterWord,
    /// E782: an item after the utterance's ending.
    AfterEnding(AfterEnding),
    /// E783: a postcode with no terminator before it.
    PostcodeWithoutTerminator,
    /// E784: a terminator or postcode inside a group or quotation.
    EndingInsideScope(EndingItem),
    /// E207: a bracketed code no rule reads where it stands, named as written.
    UnknownCode(ScopedUnknown),
}

/// The kind of mark refused for having no host.
#[derive(Clone, Copy)]
enum Mark {
    Annotation,
    Replacement,
}

/// What was written after the ending.
#[derive(Clone, Copy)]
enum AfterEnding {
    Content,
    Annotation,
    Replacement,
    Terminator,
    Bullet,
    Postcode,
}

/// An item that belongs to a tier's ending.
#[derive(Clone, Copy)]
enum EndingItem {
    Terminator,
    Postcode,
}

impl Refusal {
    const fn code(&self) -> ErrorCode {
        match self {
            Self::NoHost(_) => ErrorCode::AnnotationWithoutHost,
            Self::ReplacementNotAfterWord => ErrorCode::ReplacementNotAfterWord,
            Self::AfterEnding(_) => ErrorCode::ItemAfterUtteranceEnding,
            Self::PostcodeWithoutTerminator => ErrorCode::PostcodeWithoutTerminator,
            Self::EndingInsideScope(_) => ErrorCode::EndingItemInsideScope,
            Self::UnknownCode(_) => ErrorCode::UnknownAnnotation,
        }
    }

    fn message(&self) -> String {
        let fixed = match self {
            // The model owns the E207 sentence, which names the code as
            // written: a known label in the wrong place reaches here too.
            Self::UnknownCode(code) => return code.unreadable_message(),
            Self::NoHost(Mark::Annotation) => {
                "An annotation follows the word, nonword, quotation or group it annotates"
            }
            Self::NoHost(Mark::Replacement) => "A replacement follows the word it replaces",
            Self::ReplacementNotAfterWord => {
                "A replacement stands directly after its word, once, before any annotation"
            }
            Self::AfterEnding(AfterEnding::Content) => "Content after the utterance ending",
            Self::AfterEnding(AfterEnding::Annotation) => "An annotation cannot follow the ending",
            Self::AfterEnding(AfterEnding::Replacement) => "A replacement cannot follow the ending",
            Self::AfterEnding(AfterEnding::Terminator) => "An utterance has one terminator",
            Self::AfterEnding(AfterEnding::Bullet) => "Only one bullet may follow the ending",
            Self::AfterEnding(AfterEnding::Postcode) => "A postcode cannot follow the final bullet",
            Self::PostcodeWithoutTerminator => "A postcode follows the utterance's terminator",
            Self::EndingInsideScope(EndingItem::Terminator) => {
                "A terminator cannot stand inside a group or quotation"
            }
            Self::EndingInsideScope(EndingItem::Postcode) => {
                "A postcode cannot stand inside a group or quotation"
            }
        };
        fixed.to_owned()
    }
}

/// A content host and the span it was written at.
pub(crate) struct Host {
    pub(crate) seed: MarkerSeed,
    pub(crate) span: Span,
}

/// A word, nothing attached yet.
struct WordPending {
    word: Box<Word>,
    hull: Span,
}

/// A word with its replacement.
struct ReplacedPending {
    replaced: Box<ReplacedWord>,
    hull: Span,
}

/// Any host that can now take only annotations (a nonword or quotation, or
/// anything already annotated), with the marks gathered so far.
struct MarkedPending {
    seed: MarkerSeed,
    hull: Span,
    markers: Vec<ParsedAnnotation>,
}

/// A group that has no annotation yet.
struct GroupPending {
    group: Group,
    hull: Span,
}

/// The states a host can be in. Both scopes share this graph.
#[derive(Default)]
enum HostState {
    #[default]
    Open,
    Word(WordPending),
    Replaced(ReplacedPending),
    Marked(MarkedPending),
    GroupOwed(GroupPending),
}

/// The terminator has been read; no postcode yet. Each phase keeps the end
/// of the last ending item it read, from the item's written span, for the
/// whitespace check.
struct TerminatedPending {
    terminator: Terminator,
    end: usize,
}

/// At least one postcode has been read.
struct PostcodedPending {
    terminator: Terminator,
    postcodes: NonEmptyVec<Postcode>,
    end: usize,
}

/// The bullet after the ending has been read.
struct ClosedPending {
    terminator: Terminator,
    postcodes: Vec<Postcode>,
    bullet: BulletState,
    end: usize,
}

/// The ending, at the phase the pass reached. Each phase holds exactly what
/// it has; none carries another phase's optional fields.
enum EndingPhase {
    Terminated(TerminatedPending),
    Postcoded(PostcodedPending),
    Closed(ClosedPending),
}

/// A tier's driver state: a host, or the ending.
enum TierState {
    Content(HostState),
    Ending(EndingPhase),
}

impl Default for TierState {
    fn default() -> Self {
        Self::Content(HostState::Open)
    }
}

/// What the tier pass hands back.
pub(crate) struct TierContents {
    pub(crate) content: Vec<UtteranceContent>,
    pub(crate) ending: TierEnding,
    /// The one terminal bullet, when the ending carried one.
    pub(crate) bullet: Option<BulletState>,
    /// Items refused after the ending, kept as the tier's unreadable tail.
    pub(crate) trailing: Vec<UnreadableContent>,
}

impl TierContents {
    /// No items and no ending, for a tier body with no contents slot.
    pub(crate) fn empty() -> Self {
        Self {
            content: Vec::new(),
            ending: TierEnding::Unterminated,
            bullet: None,
            trailing: Vec::new(),
        }
    }
}

/// The end of the last written item, for the whitespace check.
trait LastWritten {
    fn last_end(&self) -> Option<usize>;
}

impl LastWritten for HostState {
    fn last_end(&self) -> Option<usize> {
        match self {
            Self::Open => None,
            Self::Word(pending) => Some(pending.hull.end()),
            Self::Replaced(pending) => Some(pending.hull.end()),
            Self::Marked(pending) => Some(pending.hull.end()),
            Self::GroupOwed(pending) => Some(pending.hull.end()),
        }
    }
}

impl LastWritten for TierState {
    fn last_end(&self) -> Option<usize> {
        match self {
            Self::Content(state) => state.last_end(),
            Self::Ending(phase) => Some(phase.last_end()),
        }
    }
}

impl HostState {
    /// A host starts, replacing whatever was pending.
    fn start(host: Host) -> Self {
        match host.seed {
            MarkerSeed::Word(word) => Self::Word(WordPending {
                word,
                hull: host.span,
            }),
            MarkerSeed::Group(group) => Self::GroupOwed(GroupPending {
                group,
                hull: host.span,
            }),
            seed @ (MarkerSeed::ReplacedWord(_)
            | MarkerSeed::Event(_)
            | MarkerSeed::Action(_)
            | MarkerSeed::Quotation(_)) => Self::Marked(MarkedPending {
                seed,
                hull: host.span,
                markers: Vec::new(),
            }),
        }
    }
}

impl EndingPhase {
    /// The end of the last ending item written: an ending always has one.
    const fn last_end(&self) -> usize {
        match self {
            Self::Terminated(pending) => pending.end,
            Self::Postcoded(pending) => pending.end,
            Self::Closed(pending) => pending.end,
        }
    }

    /// Convert once, totally, to the model's ending and its terminal bullet.
    fn into_model(self) -> (TierEnding, Option<BulletState>) {
        match self {
            Self::Terminated(pending) => (TierEnding::terminated(pending.terminator), None),
            Self::Postcoded(pending) => (
                TierEnding::terminated_with(pending.terminator, pending.postcodes.into_vec()),
                None,
            ),
            Self::Closed(pending) => (
                TierEnding::terminated_with(pending.terminator, pending.postcodes),
                Some(pending.bullet),
            ),
        }
    }
}

impl WordPending {
    /// A word takes its one replacement.
    fn replace(self, replacement: Replacement, span: Span) -> ReplacedPending {
        let hull = Span::new(self.hull.start(), span.end());
        ReplacedPending {
            replaced: Box::new(ReplacedWord::new(hull, *self.word, replacement)),
            hull,
        }
    }

    fn annotate(self, mark: ParsedAnnotation) -> MarkedPending {
        MarkedPending {
            seed: MarkerSeed::Word(self.word),
            hull: Span::new(self.hull.start(), mark.span().end()),
            markers: vec![mark],
        }
    }
}

impl ReplacedPending {
    fn annotate(self, mark: ParsedAnnotation) -> MarkedPending {
        MarkedPending {
            seed: MarkerSeed::ReplacedWord(self.replaced),
            hull: Span::new(self.hull.start(), mark.span().end()),
            markers: vec![mark],
        }
    }
}

impl MarkedPending {
    fn annotate(mut self, mark: ParsedAnnotation) -> Self {
        self.hull = Span::new(self.hull.start(), mark.span().end());
        self.markers.push(mark);
        self
    }

    /// The fold the chain already owned: one wrapper per mark, left to right.
    fn close(self) -> UtteranceContent {
        fold_marker_chain(self.seed, self.markers, self.hull)
    }
}

impl GroupPending {
    fn annotate(self, mark: ParsedAnnotation) -> MarkedPending {
        MarkedPending {
            seed: MarkerSeed::Group(self.group),
            hull: Span::new(self.hull.start(), mark.span().end()),
            markers: vec![mark],
        }
    }
}

impl TerminatedPending {
    /// A postcode after the terminator starts the postcoded phase.
    fn postcode(self, postcode: Postcode, span: Span) -> PostcodedPending {
        PostcodedPending {
            terminator: self.terminator,
            postcodes: NonEmptyVec::new(postcode, []),
            end: span.end(),
        }
    }

    /// The one bullet after the ending closes it.
    fn bullet(self, bullet: BulletState, span: Span) -> ClosedPending {
        ClosedPending {
            terminator: self.terminator,
            postcodes: Vec::new(),
            bullet,
            end: span.end(),
        }
    }
}

impl PostcodedPending {
    fn postcode(mut self, postcode: Postcode, span: Span) -> Self {
        self.postcodes.push(postcode);
        self.end = span.end();
        self
    }

    fn bullet(self, bullet: BulletState, span: Span) -> ClosedPending {
        ClosedPending {
            terminator: self.terminator,
            postcodes: self.postcodes.into_vec(),
            bullet,
            end: span.end(),
        }
    }
}

/// A group with no annotation is refused: the grammar required one before the
/// pass took attachment over (ANTLR `annotatedGroup`), and CHECK agrees.
fn report_group_owed(hull: Span, errors: &impl ErrorSink) {
    // The missing mark would stand right after the group. The hull is the
    // construct's own extent, so this never needs an unlocated fallback.
    let at = Span::new(hull.end(), hull.end());
    errors.report(ParseError::at_span(
        ErrorCode::MissingRequiredElement,
        at,
        "A group <...> requires at least one annotation",
    ));
}

/// The unreadable stretch of `span`, trimmed, or `None` for padding only.
pub(crate) fn unreadable(span: Span, source: &str) -> Option<UnreadableContent> {
    let raw = source.get(span.to_range())?;
    let lead = raw.len() - raw.trim_start().len();
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let start = span.start() + lead;
    UnreadableContent::new(Span::new(start, start + text.len()), text)
}

/// The effects of the pass, shared by both scopes: the content and tail it
/// builds, the source it reads bytes from, and the host-state transitions
/// that produce them.
struct PassCore<'source> {
    content: Vec<UtteranceContent>,
    trailing: Vec<UnreadableContent>,
    source: &'source str,
}

impl<'source> PassCore<'source> {
    fn new(source: &'source str) -> Self {
        Self {
            content: Vec::new(),
            trailing: Vec::new(),
            source,
        }
    }

    /// Close a host into content: what it gathered becomes the model items.
    fn close(&mut self, state: HostState, errors: &impl ErrorSink) {
        match state {
            HostState::Open => {}
            HostState::Word(pending) => self.content.push(UtteranceContent::Word(pending.word)),
            HostState::Replaced(pending) => self
                .content
                .push(UtteranceContent::ReplacedWord(pending.replaced)),
            HostState::Marked(pending) => self.content.push(pending.close()),
            HostState::GroupOwed(pending) => {
                report_group_owed(pending.hull, errors);
                self.content.push(UtteranceContent::Group(pending.group));
            }
        }
    }

    /// Close whatever is pending, leaving no host waiting.
    fn close_host(&mut self, state: &mut HostState, errors: &impl ErrorSink) {
        let pending = std::mem::replace(state, HostState::Open);
        self.close(pending, errors);
    }

    /// A host starts. The pending host, if any, closes first.
    fn host(&mut self, state: &mut HostState, host: Host, errors: &impl ErrorSink) {
        self.close_host(state, errors);
        *state = HostState::start(host);
    }

    /// A mark attaches to the host that can take it, or is kept as recovery.
    fn annotation(
        &mut self,
        state: &mut HostState,
        mark: ParsedAnnotation,
        errors: &impl ErrorSink,
    ) {
        let current = std::mem::replace(state, HostState::Open);
        *state = match current {
            HostState::Open => {
                self.refuse_in_content(mark.span(), Refusal::NoHost(Mark::Annotation), errors);
                HostState::Open
            }
            HostState::Word(pending) => HostState::Marked(pending.annotate(mark)),
            HostState::Replaced(pending) => HostState::Marked(pending.annotate(mark)),
            HostState::Marked(pending) => HostState::Marked(pending.annotate(mark)),
            HostState::GroupOwed(pending) => HostState::Marked(pending.annotate(mark)),
        };
    }

    /// A replacement attaches only to a bare word.
    fn replacement(
        &mut self,
        state: &mut HostState,
        replacement: Replacement,
        span: Span,
        errors: &impl ErrorSink,
    ) {
        let current = std::mem::replace(state, HostState::Open);
        match current {
            HostState::Word(pending) => {
                *state = HostState::Replaced(pending.replace(replacement, span))
            }
            // Refused, but in written order: the waiting host closes first,
            // and the refused item is kept after it.
            HostState::Open => {
                self.refuse_in_content(span, Refusal::NoHost(Mark::Replacement), errors);
            }
            other @ (HostState::Replaced(_) | HostState::Marked(_) | HostState::GroupOwed(_)) => {
                self.close(other, errors);
                self.refuse_in_content(span, Refusal::ReplacementNotAfterWord, errors);
            }
        }
    }

    /// Any other content closes the pending host and stands on its own.
    fn other(&mut self, state: &mut HostState, content: UtteranceContent, errors: &impl ErrorSink) {
        self.close_host(state, errors);
        self.content.push(content);
    }

    /// A bullet inside the content (not the terminal one) is ordinary content.
    fn bullet(&mut self, state: &mut HostState, bullet: BulletState, errors: &impl ErrorSink) {
        self.close_host(state, errors);
        self.content.push(UtteranceContent::InternalBullet(bullet));
    }

    /// Report a refusal once, at the refused item, and return the bytes to
    /// keep (none when the span holds only padding). The report never depends
    /// on what is kept.
    fn refuse(
        &self,
        span: Span,
        refusal: Refusal,
        errors: &impl ErrorSink,
    ) -> Option<UnreadableContent> {
        errors.report(ParseError::at_span(refusal.code(), span, refusal.message()));
        unreadable(span, self.source)
    }

    /// Refuse an item in written order: the waiting host closes first, and
    /// the refused item's bytes are kept after it.
    fn close_and_refuse(
        &mut self,
        state: &mut HostState,
        span: Span,
        refusal: Refusal,
        errors: &impl ErrorSink,
    ) {
        self.close_host(state, errors);
        self.refuse_in_content(span, refusal, errors);
    }

    /// Refuse an item and keep its bytes in place among the content.
    fn refuse_in_content(&mut self, span: Span, refusal: Refusal, errors: &impl ErrorSink) {
        if let Some(stretch) = self.refuse(span, refusal, errors) {
            self.content.push(UtteranceContent::Unreadable(stretch));
        }
    }

    /// Refuse an item written after the ending and keep its bytes in the
    /// tier's unreadable tail. Only an item after the ending goes there.
    fn refuse_in_tail(&mut self, span: Span, refusal: Refusal, errors: &impl ErrorSink) {
        if let Some(stretch) = self.refuse(span, refusal, errors) {
            self.trailing.push(stretch);
        }
    }
}

/// The pass over a sequence of items in one scope, driven by that scope's
/// state type: [`TierState`] for a tier, [`HostState`] for enclosed contents.
struct Pass<'source, State> {
    core: PassCore<'source>,
    state: State,
}

impl<'source, State: Default + LastWritten> Pass<'source, State> {
    fn new(source: &'source str) -> Self {
        Self {
            core: PassCore::new(source),
            state: State::default(),
        }
    }

    /// Report E757 when `item` is a bracketed code (an annotation,
    /// replacement or postcode) that starts where the last written item ends:
    /// a bracketed code is separated from its neighbours by a space. The model
    /// reports the other side, a code glued to what follows it, in the same
    /// shape: a zero-width report at the junction.
    fn require_gap(&self, item: &Item, errors: &impl ErrorSink) {
        let Some(start) = item.bracketed_start() else {
            return;
        };
        if self.state.last_end() != Some(start) {
            return;
        }
        errors.report(
            ParseError::at_span(
                ErrorCode::CodeGluedToNeighbour,
                Span::new(start, start),
                "Bracketed code must be separated from the item before it by a space",
            )
            .with_suggestion("Add a space before the opening bracket"),
        );
    }
}

/// Read one tier's items and return its content and ending.
pub(crate) fn tier_pass(
    source: &str,
    items: impl IntoIterator<Item = Item>,
    errors: &impl ErrorSink,
) -> TierContents {
    items
        .into_iter()
        .fold(Pass::<TierState>::new(source), |pass, item| {
            pass.item(item, errors)
        })
        .finish(errors)
}

impl<'source> Pass<'source, TierState> {
    /// One match over the item kinds, with no catch-all arm. The terminator
    /// and postcode arms exist only in this scope.
    fn item(mut self, item: Item, errors: &impl ErrorSink) -> Self {
        self.require_gap(&item, errors);
        match item {
            Item::Host(host) => self = self.host(host, errors),
            Item::Annotation(mark) => self = self.annotation(mark, errors),
            Item::Replacement { replacement, span } => {
                self = self.replacement(replacement, span, errors);
            }
            Item::Other { content, span } => self = self.other(content, span, errors),
            Item::Bullet { bullet, span } => self = self.bullet(bullet, span, errors),
            Item::Terminator { terminator, span } => {
                self = self.terminator(terminator, span, errors);
            }
            Item::Postcode { postcode, span } => self = self.postcode(postcode, span, errors),
            Item::UnknownCode { code, span } => self = self.unknown_code(code, span, errors),
        }
        self
    }

    /// An unrecognized bracketed code is its own fault wherever it stands,
    /// so E207 before or after the ending, never E782. Refused in written
    /// order: in the content the waiting host closes first; after the
    /// ending it is kept in the tail.
    fn unknown_code(mut self, code: ScopedUnknown, span: Span, errors: &impl ErrorSink) -> Self {
        let refusal = Refusal::UnknownCode(code);
        match &mut self.state {
            TierState::Content(state) => self.core.close_and_refuse(state, span, refusal, errors),
            TierState::Ending(_) => self.core.refuse_in_tail(span, refusal, errors),
        }
        self
    }

    fn host(mut self, host: Host, errors: &impl ErrorSink) -> Self {
        match &mut self.state {
            TierState::Content(state) => self.core.host(state, host, errors),
            TierState::Ending(_) => {
                self.core.refuse_in_tail(
                    host.span,
                    Refusal::AfterEnding(AfterEnding::Content),
                    errors,
                );
            }
        }
        self
    }

    fn annotation(mut self, mark: ParsedAnnotation, errors: &impl ErrorSink) -> Self {
        match &mut self.state {
            TierState::Content(state) => self.core.annotation(state, mark, errors),
            TierState::Ending(_) => {
                self.core.refuse_in_tail(
                    mark.span(),
                    Refusal::AfterEnding(AfterEnding::Annotation),
                    errors,
                );
            }
        }
        self
    }

    fn replacement(
        mut self,
        replacement: Replacement,
        span: Span,
        errors: &impl ErrorSink,
    ) -> Self {
        match &mut self.state {
            TierState::Content(state) => {
                self.core.replacement(state, replacement, span, errors);
            }
            TierState::Ending(_) => {
                self.core.refuse_in_tail(
                    span,
                    Refusal::AfterEnding(AfterEnding::Replacement),
                    errors,
                );
            }
        }
        self
    }

    fn other(mut self, content: UtteranceContent, span: Span, errors: &impl ErrorSink) -> Self {
        match &mut self.state {
            TierState::Content(state) => self.core.other(state, content, errors),
            TierState::Ending(_) => {
                self.core
                    .refuse_in_tail(span, Refusal::AfterEnding(AfterEnding::Content), errors);
            }
        }
        self
    }

    /// A bullet is ordinary content until the ending begins, then the one
    /// terminal bullet.
    fn bullet(mut self, bullet: BulletState, span: Span, errors: &impl ErrorSink) -> Self {
        self.state = match self.state {
            TierState::Content(mut state) => {
                self.core.bullet(&mut state, bullet, errors);
                TierState::Content(state)
            }
            TierState::Ending(EndingPhase::Terminated(pending)) => {
                TierState::Ending(EndingPhase::Closed(pending.bullet(bullet, span)))
            }
            TierState::Ending(EndingPhase::Postcoded(pending)) => {
                TierState::Ending(EndingPhase::Closed(pending.bullet(bullet, span)))
            }
            TierState::Ending(EndingPhase::Closed(pending)) => {
                self.core
                    .refuse_in_tail(span, Refusal::AfterEnding(AfterEnding::Bullet), errors);
                TierState::Ending(EndingPhase::Closed(pending))
            }
        };
        self
    }

    /// The terminator may end a run of content, once.
    fn terminator(mut self, terminator: Terminator, span: Span, errors: &impl ErrorSink) -> Self {
        self.state = match self.state {
            TierState::Content(mut state) => {
                self.core.close_host(&mut state, errors);
                TierState::Ending(EndingPhase::Terminated(TerminatedPending {
                    terminator,
                    end: span.end(),
                }))
            }
            TierState::Ending(phase) => {
                self.core.refuse_in_tail(
                    span,
                    Refusal::AfterEnding(AfterEnding::Terminator),
                    errors,
                );
                TierState::Ending(phase)
            }
        };
        self
    }

    /// A postcode follows the terminator. With none written, it is refused
    /// (E783): the ending type cannot hold a postcode alone.
    fn postcode(mut self, postcode: Postcode, span: Span, errors: &impl ErrorSink) -> Self {
        self.state = match self.state {
            TierState::Content(mut state) => {
                self.core.close_host(&mut state, errors);
                self.core
                    .refuse_in_content(span, Refusal::PostcodeWithoutTerminator, errors);
                TierState::Content(state)
            }
            TierState::Ending(EndingPhase::Terminated(pending)) => {
                TierState::Ending(EndingPhase::Postcoded(pending.postcode(postcode, span)))
            }
            TierState::Ending(EndingPhase::Postcoded(pending)) => {
                TierState::Ending(EndingPhase::Postcoded(pending.postcode(postcode, span)))
            }
            TierState::Ending(EndingPhase::Closed(pending)) => {
                self.core
                    .refuse_in_tail(span, Refusal::AfterEnding(AfterEnding::Postcode), errors);
                TierState::Ending(EndingPhase::Closed(pending))
            }
        };
        self
    }

    fn finish(mut self, errors: &impl ErrorSink) -> TierContents {
        let (ending, bullet) = match self.state {
            TierState::Content(host) => {
                self.core.close(host, errors);
                (TierEnding::Unterminated, None)
            }
            TierState::Ending(phase) => phase.into_model(),
        };
        TierContents {
            content: self.core.content,
            ending,
            bullet,
            trailing: self.core.trailing,
        }
    }
}

/// Read the items enclosed by a group, quotation, phonological or sign
/// group. No ending belongs here.
pub(crate) fn enclosed_pass(
    source: &str,
    items: impl IntoIterator<Item = Item>,
    errors: &impl ErrorSink,
) -> Vec<UtteranceContent> {
    items
        .into_iter()
        .fold(Pass::<HostState>::new(source), |pass, item| {
            pass.item(item, errors)
        })
        .finish(errors)
}

impl<'source> Pass<'source, HostState> {
    /// One match over the item kinds, with no catch-all arm. This scope has no
    /// terminator or postcode state, so those arms can only refuse.
    fn item(mut self, item: Item, errors: &impl ErrorSink) -> Self {
        self.require_gap(&item, errors);
        match item {
            Item::Host(host) => self.core.host(&mut self.state, host, errors),
            Item::Annotation(mark) => self.core.annotation(&mut self.state, mark, errors),
            Item::Replacement { replacement, span } => {
                self.core
                    .replacement(&mut self.state, replacement, span, errors);
            }
            Item::Other { content, .. } => self.core.other(&mut self.state, content, errors),
            Item::Bullet { bullet, .. } => self.core.bullet(&mut self.state, bullet, errors),
            Item::Terminator { span, .. } => self.core.close_and_refuse(
                &mut self.state,
                span,
                Refusal::EndingInsideScope(EndingItem::Terminator),
                errors,
            ),
            Item::Postcode { span, .. } => self.core.close_and_refuse(
                &mut self.state,
                span,
                Refusal::EndingInsideScope(EndingItem::Postcode),
                errors,
            ),
            Item::UnknownCode { code, span } => self.core.close_and_refuse(
                &mut self.state,
                span,
                Refusal::UnknownCode(code),
                errors,
            ),
        }
        self
    }

    fn finish(mut self, errors: &impl ErrorSink) -> Vec<UtteranceContent> {
        self.core.close(self.state, errors);
        self.core.content.extend(
            self.core
                .trailing
                .into_iter()
                .map(UtteranceContent::Unreadable),
        );
        self.core.content
    }
}
