//! The one place that knows which content variants contain other content.
//!
//! # Why this exists
//!
//! Every walker over CHAT content needs the same three facts about an item: is
//! it a word, is it a retrace, and does it enclose further content. Until this
//! module, each walker answered them with its own hand-written match, and the
//! copies drifted. `validation::retrace::visit` recursed into `PhoGroup` and
//! `SinGroup`; its sibling `marker_on_marker` listed both as leaves. E377
//! therefore stopped firing inside `‹...›`, and nothing could have caught it:
//! the two walkers shared no definition of "container", so there was no
//! artifact for the compiler or a test to find the disagreement in.
//!
//! One owner makes that disagreement unrepresentable for its consumers.
//! The CA delimiter collector now uses this walk and `WordRef::words` for both
//! top-level and nested content, alongside the existing structural consumers.
//! Underline leaves retain marker direction and optional source location, so
//! underline validation also uses this owner rather than re-deriving containers.
//! Source indexing reads the same walk with nesting, borrowed freecodes and
//! borrowed internal bullets.
//!
//! Migrating them is not mechanical, and the reason was worth recording: `Word`
//! and `Container` were payload-free, while the walkers that would adopt them
//! need `&Word` (to validate its annotations) or need to know WHICH container
//! they are in (so a tier domain can skip `PhoGroup` but not `Quotation`).
//!
//! **Those payloads are settled** (`WordRef`, `GroupRef`, `RetraceRef`,
//! `LeafRef`), so the type is PUBLIC as of v0.11.0. It was `pub(crate)` while
//! they were unsettled, and that privacy had a cost this crate does not pay
//! but its consumers do: every downstream walker re-derived the container set
//! by hand, and two of them were wrong within a day of v0.10.0 adding
//! `AnnotatedRetrace`. One dropped a retrace out of an utterance-segmentation
//! pass, reviving a stranding bug on a real corpus; the other stopped
//! descending into annotated retraces entirely. Both compiled clean, because a
//! hand-written match with a catch-all cannot notice a new variant. Public,
//! this type turns that class into a compile error at every consumer.
//!
//! # Why one classification instead of three predicates
//!
//! Three accessors (`is_word`, `as_retrace`, `container_content`) would each
//! need their own exhaustive match to be safe, and the natural way to write
//! them, `matches!(self, Self::Word(_) | ...)`, is NOT exhaustive: a future
//! `EmphasizedWord` variant would silently answer "not a word". A single
//! method returning a closed sum type needs one exhaustive match per enum and
//! forces a decision about every new variant at the point it is added.
//!
//! It also lets the type say something the old walkers only did by accident: a
//! retrace IS a container over the material it retraces, so [`Retrace`] carries
//! the node and the caller reaches its content through it.

// Design rule 3, enforced by the compiler rather than by prose: a `_` arm over
// a content enum means a future variant compiles clean and answers wrong.
// Added per file as each is cleaned; `audit_content_catch_alls` lists the rest.
#![deny(clippy::wildcard_enum_match_arm)]
use std::ops::ControlFlow;

use crate::model::annotation::ContentAnnotation;
use crate::model::{
    Annotated, BracketedContent, BracketedItem, Group, PhoGroup, Quotation, ReplacedWord, Retrace,
    RetraceContent, SinGroup, UtteranceContent, Word,
};

/// A model node that CARRIES scoped annotations.
///
/// # Why a trait rather than an arm per variant
///
/// The first version of the annotation accessor decided each variant by hand,
/// and got `ReplacedWord` wrong: it answered "no annotations" for
/// `dog [: cat] [* p:w]`, whose annotations two rendering paths and the
/// alignment units already read. Nothing objected, because a hand-written arm
/// list is a mapping from variant to answer with no tie to whether that node
/// actually has the field.
///
/// One implementation per node TYPE moves the answer to where the field is.
/// A node that carries annotations implements this and cannot be given `&[]`
/// by a distracted caller; a node that does not carry them has no impl to
/// write, so `&[]` at the call site is checkable by looking at one struct.
///
/// Implemented for both annotation carriers, which wrap the same
/// `Vec<ContentAnnotation>` in two different newtypes
/// (`AnnotatedContentAnnotations`, `ReplacedWordAnnotations`); that duplication
/// is why the two were never connected in the first place.
pub(crate) trait ScopedAnnotated {
    /// The annotations scoped to this node, empty when it carries none.
    fn scoped_annotations(&self) -> &[ContentAnnotation];
}

impl<T> ScopedAnnotated for Annotated<T> {
    fn scoped_annotations(&self) -> &[ContentAnnotation] {
        &self.scoped_annotations
    }
}

impl ScopedAnnotated for ReplacedWord {
    fn scoped_annotations(&self) -> &[ContentAnnotation] {
        &self.scoped_annotations
    }
}

/// What a content item is, structurally, to something walking the tree.
///
/// Deliberately coarse. This answers "how do I traverse and classify this
/// item", not "what is it"; callers that need the payload of a specific
/// variant still match on the enum itself.
#[derive(Debug, Clone, Copy)]
pub enum ContentStructure<'a> {
    /// A word, in any of its forms. Untranscribed material (`xxx`, `yyy`,
    /// `www`) lowers as a word and is deliberately included; whether that
    /// counts is the caller's question, not this classification's.
    Word(WordRef<'a>),
    /// A retrace, which is also a container: the material it retraces is its
    /// own `content`.
    Retrace(RetraceRef<'a>),
    /// A container that is not a retrace, keeping its kind and payload.
    Group(GroupRef<'a>),
    /// A leaf enclosing no further content: events, pauses, actions, CA
    /// markers, bullets, freecodes, and the long-feature and nonvocal
    /// delimiters.
    Leaf(LeafRef<'a>),
}

/// The two spellings of a retrace, each keeping its payload.
///
/// `Retrace(&Retrace)` reached the annotated spelling through
/// `&annotated.inner`, DISCARDING the annotations that follow the marker. That
/// is this module's own Shape C: a total function silently dropping
/// information, in the type whose job is to be the one owner. It is also why
/// a downstream session profiler had to hand-roll a `carries_annotations`
/// walker in August 2026: the owner could not answer the question.
#[derive(Debug, Clone, Copy)]
pub enum RetraceRef<'a> {
    /// `<a b> [/]`
    Bare(&'a Retrace),
    /// `<a b> [/] [* p:w]`
    Annotated(&'a Annotated<Retrace>),
}

impl<'a> RetraceRef<'a> {
    /// The annotations scoped to this retrace.
    ///
    /// Every ref type answers this, so a consumer holding one does not have to
    /// route back through [`ContentStructure`] or re-match the enum, which is
    /// the hand-rolled walk this module exists to remove.
    #[inline]
    #[must_use]
    pub fn scoped_annotations(self) -> &'a [ContentAnnotation] {
        match self {
            Self::Annotated(annotated) => annotated.scoped_annotations(),
            Self::Bare(_) => &[],
        }
    }

    /// The retrace node itself, in either spelling.
    ///
    /// Use [`Self::location`] rather than `inner().location` to locate the
    /// construct. When located, the annotated spelling's span includes its
    /// annotations; the inner retrace's span does not.
    #[inline]
    #[must_use]
    pub const fn inner(self) -> &'a Retrace {
        match self {
            Self::Bare(retrace) => retrace,
            Self::Annotated(annotated) => &annotated.inner,
        }
    }

    /// Where this retrace is, INCLUDING its annotations when it has them.
    #[inline]
    #[must_use]
    pub const fn location(self) -> crate::Location {
        match self {
            Self::Bare(retrace) => retrace.location,
            Self::Annotated(annotated) => annotated.location,
        }
    }
}

/// The two spellings of a quotation, each keeping its payload.
///
/// Mirrors [`RetraceRef`], and for a reason paid for in a shipped bug. Until
/// 2026-08-27 these were two SIBLING variants of [`GroupRef`], `Quotation` and
/// `AnnotatedQuotation`, so "is this a quotation" was a two-arm question that
/// every caller had to spell out and that nothing forced anyone to spell in
/// full. `matches!(group, GroupRef::Quotation(_))` compiles and silently
/// answers "no" for half the quotations that exist.
///
/// Two callers wrote that list. `alignment::helpers::descent` named both
/// spellings; the nesting rule's `has_nested_quotation` (E372, retired on
/// 2026-12-02 when nested quotations were ruled legal) named one. The
/// annotated spelling was introduced by the same release that added scoped
/// annotations to quotations, and the nesting rule was never taught about it,
/// so E372 stopped firing the moment either quotation carried an annotation:
///
/// ```text
/// *CHI:    “a “b” c” .              reported E372
/// *CHI:    “a “b” c” [//] hello .    reported NOTHING
/// *CHI:    “a “b” [% note] c” .      reported NOTHING
/// ```
///
/// A STRUCT, not an enum, for the reason [`LeafRef`] below spells out: an enum
/// would name IDENTITY while encoding ANNOTATION STATE, so
/// `matches!(q, QuotationRef::Bare(_))` would be the same half-answer one
/// level down, and a consumer would silently miss the annotated spelling
/// exactly as `GroupRef` did. Both facts are fields, so neither can be read as
/// the other, and there is no arm to forget.
#[derive(Debug, Clone, Copy)]
pub struct QuotationRef<'a> {
    /// The quotation itself, whichever spelling carried it.
    pub quotation: &'a Quotation,
    /// The annotations scoped to it, empty when it carries none.
    pub annotations: &'a [ContentAnnotation],
    /// Where the construct is, INCLUDING its annotations when it has them.
    ///
    /// Not `quotation.span`, and the difference is load-bearing: the annotated
    /// spelling's own span covers the annotations and the inner one does not.
    /// `GroupRef::span` drew that distinction by hand before this type existed,
    /// so folding the spellings without carrying it would have narrowed every
    /// annotated quotation's reported location, silently.
    pub location: crate::Location,
}

impl<'a> QuotationRef<'a> {
    /// A quotation carrying no annotations.
    #[inline]
    const fn bare(quotation: &'a Quotation) -> Self {
        Self {
            quotation,
            annotations: &[],
            location: quotation.location,
        }
    }

    /// A quotation carrying its own scoped annotations.
    #[inline]
    fn annotated(annotated: &'a Annotated<Quotation>) -> Self {
        Self {
            quotation: &annotated.inner,
            annotations: annotated.scoped_annotations(),
            location: annotated.location,
        }
    }
}

/// Required annotation evidence for an angle-bracket group.
///
/// Present annotations borrow the admitted nonempty wrapper. Missing syntax is
/// explicit recovery, not an empty slice that callers might treat as valid.
#[derive(Debug, Clone, Copy)]
pub enum AngleAnnotations<'a> {
    /// No annotation followed this angle group.
    Missing,
    /// At least one scoped annotation was admitted for this group.
    Present(&'a crate::model::AnnotatedContentAnnotations),
}

impl<'a> AngleAnnotations<'a> {
    /// Annotation contents for language and alignment traversal.
    #[must_use]
    pub fn as_slice(self) -> &'a [ContentAnnotation] {
        match self {
            Self::Missing => &[],
            Self::Present(annotations) => annotations,
        }
    }
}

/// An angle group, independently retaining its required annotation state.
///
/// Group identity remains one struct: a consumer asking whether this is an
/// angle group cannot accidentally omit its annotated spelling. The annotation
/// field distinguishes missing recovery from admitted nonempty annotations.
#[derive(Debug, Clone, Copy)]
pub struct AngleRef<'a> {
    /// The group itself, whichever spelling carried it.
    pub group: &'a Group,
    /// Whether this group's required annotations are present.
    pub annotations: AngleAnnotations<'a>,
    /// Where the construct is, INCLUDING its annotations when it has them.
    pub location: crate::Location,
}

impl<'a> AngleRef<'a> {
    /// A group whose required annotations are missing.
    #[inline]
    const fn bare(group: &'a Group) -> Self {
        Self {
            group,
            annotations: AngleAnnotations::Missing,
            location: group.location,
        }
    }

    /// A group carrying its own admitted scoped annotations.
    #[inline]
    const fn annotated(annotated: &'a Annotated<Group>) -> Self {
        Self {
            group: &annotated.inner,
            annotations: AngleAnnotations::Present(&annotated.scoped_annotations),
            location: annotated.location,
        }
    }

    /// Missing annotation syntax remains invalid without parser provenance.
    pub(crate) fn validate_recovery(self, errors: &impl crate::ErrorSink) {
        match self.annotations {
            AngleAnnotations::Missing => errors.report(crate::ParseError::at_location(
                crate::ErrorCode::MissingRequiredElement,
                self.location,
                "Angle-bracket group requires a following annotation",
            )),
            AngleAnnotations::Present(_) => {}
        }
    }
}

/// Whether a leaf is audible material or notation, retaining payloads for validation.
///
/// A CHAT fact, so the model owns it. It was written out per variant in
/// `validation::retrace::collection`, twice, once per content enum, sixteen
/// arms that had to agree and were bound by nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeafContent<'a> {
    /// Spoken events: audible material.
    Spoken,
    /// A pause, distinguished for phonological-group validation.
    Pause,
    /// Another speaker's word: lexical validation applies, main-speaker alignment does not.
    Interposed(&'a Word),
    /// An overlap boundary whose index requires lexical validation.
    OverlapPoint(&'a super::OverlapPoint),
    /// Inline code attached at its written position.
    Freecode(&'a super::Freecode),
    /// Internal timing bullet, including any rejected input it retains.
    InternalBullet(&'a super::BulletState),
    /// Separators, actions, and the long-feature and nonvocal delimiters.
    Notation,
    /// A stretch neither parser could read, kept as written: what it holds
    /// (words or not) is unknown, so a rule about what an item holds cannot
    /// decide over it.
    Unreadable(&'a super::UnreadableContent),
    /// Underline opening marker, with a location when source-derived.
    UnderlineBegin(crate::Location),
    /// Underline closing marker, with a location when source-derived.
    UnderlineEnd(crate::Location),
}

/// A leaf: content that encloses nothing further.
///
/// A STRUCT, not an enum, and that is the whole point. Two independent facts
/// are true of every leaf, and the predecessor `Unannotated | Event | Action`
/// made one of them the discriminant and hid the other: it named IDENTITY
/// while encoding ANNOTATION STATE, so a bare `&=laughs` was `Unannotated` and
/// a consumer matching `Event` silently missed the commoner spelling. Both
/// facts are fields now, so neither can be read as the other.
#[derive(Debug, Clone, Copy)]
pub struct LeafRef<'a> {
    /// Audible material or notation, including underline direction/location.
    pub content: LeafContent<'a>,
    /// The annotations scoped to it, empty when it carries none.
    pub annotations: &'a [ContentAnnotation],
    /// Where the leaf is, INCLUDING its annotations when it has them
    /// (`Unlocated` for a constructed or imported value). Every leaf type
    /// records its own location, so this is never a fallback.
    pub location: crate::Location,
}

impl<'a> LeafRef<'a> {
    /// A leaf carrying no annotations, at `location`.
    const fn bare(content: LeafContent<'a>, location: crate::Location) -> Self {
        Self {
            content,
            annotations: &[],
            location,
        }
    }

    /// A leaf carrying `annotated`'s annotations, located by its span, which
    /// covers them.
    fn annotated<T>(content: LeafContent<'a>, annotated: &'a crate::model::Annotated<T>) -> Self {
        Self {
            content,
            annotations: annotated.scoped_annotations(),
            location: annotated.location,
        }
    }
}

/// The three spellings of a word, each keeping its payload.
///
/// [`ContentStructure::Word`] was payload-free in its first version, and that
/// is what blocked every migration onto this type: `temporal::has_transcribed_content`
/// needs the `&Word` to ask whether it is untranscribed, and
/// `main_tier::word_recursion` now uses this view to preserve each word form's
/// validation. It establishes the annotation-selected language scope, validates
/// bare/annotated word payloads, and delegates replaced words to their own
/// `Validate` implementation. Unknown-annotation checks have a separate shared
/// traversal owner; flattening replaced words here would still lose their
/// replacement-specific rules.
///
/// `Replaced` deliberately keeps the `ReplacedWord` rather than flattening to
/// its surface word: `dog [: cat]` contributes BOTH the produced form and the
/// target, and which one a caller wants is caller-specific. [`WordRef::words`]
/// is there for callers that want all of them.
#[derive(Debug, Clone, Copy)]
pub enum WordRef<'a> {
    /// `dog`
    Bare(&'a Word),
    /// `dog [* p:w]`
    Annotated(&'a Annotated<Word>),
    /// `dog [: cat]`
    Replaced(&'a ReplacedWord),
}

impl WordRef<'_> {
    /// Where this word is.
    ///
    /// Infallible: all three spellings carry a span. Added 2026-08-26 because
    /// the LSP was answering this question by matching all 28 `UtteranceContent`
    /// variants itself, in five byte-identical copies, which meant a new
    /// variant was classified once here and once there and the two could
    /// disagree where nothing would notice.
    #[inline]
    #[must_use]
    pub const fn location(self) -> crate::Location {
        match self {
            Self::Bare(word) => word.location,
            Self::Annotated(annotated) => annotated.location,
            Self::Replaced(replaced) => replaced.location,
        }
    }
}

impl<'a> WordRef<'a> {
    /// Every `Word` this item contributes, produced form first.
    ///
    /// For a replacement that is the surface form followed by the target's
    /// words, because a caller asking "is there a real word here" should see
    /// both and a caller asking "what was said" should take the first.
    #[inline]
    pub fn words(self) -> impl Iterator<Item = &'a Word> {
        let (head, tail) = match self {
            Self::Bare(word) => (word, None),
            Self::Annotated(annotated) => (&annotated.inner, None),
            Self::Replaced(replaced) => (&replaced.word, Some(&replaced.replacement.words)),
        };
        std::iter::once(head).chain(tail.into_iter().flatten())
    }
}

/// The kinds of container that are not retraces, each keeping its payload.
///
/// `Container(&BracketedContent)` erased the kind, and that erasure is what
/// blocked the second wave of migrations onto this type. Two real callers
/// needed it, both of them bugs at the time of writing:
///
/// - the nesting rule's `has_nested_quotation` (E372, since retired) had to
///   know a QUOTATION from any other container, and could not, so
///   `“a <“b”> [/] c”` reported nothing while `“I said “hello” there”`
///   reported E372.
/// - `alignment::helpers::walk` skips `PhoGroup` and `SinGroup` for the Pho and
///   Sin tier domains but not `Quotation`, and inspects an annotated group's
///   annotations to decide whether it is retrace-like. Eight copies of the
///   container set live there waiting on this.
///
/// `Angle` and `Quotation` each carry BOTH spellings, bare and annotated, as a
/// struct rather than as sibling variants. The reason once recorded here for
/// keeping them apart was "a caller that must read the annotations cannot get
/// them from a flattened `&BracketedContent`", which argued against FLATTENING
/// and never applied: neither was flattened, and [`AngleRef`] and
/// [`QuotationRef`] hand the annotations over as a field. Two sibling variants
/// made `matches!(group, GroupRef::Angle(_))` silently answer "no" for
/// `<a b> [xyz]`, which is the bug [`QuotationRef`] documents.
///
/// Both main-tier and bracketed content retain bare angle groups as recovery;
/// each group's required annotation state remains independently available.
#[derive(Debug, Clone, Copy)]
pub enum GroupRef<'a> {
    /// `<...>`, with or without scoped annotations.
    Angle(AngleRef<'a>),
    /// A quotation, in either spelling. ONE variant on purpose; see
    /// [`QuotationRef`] for the bug that two of them shipped.
    Quotation(QuotationRef<'a>),
    /// A phonological group.
    Pho(&'a PhoGroup),
    /// A sign or gesture group.
    Sin(&'a SinGroup),
}

impl<'a> GroupRef<'a> {
    /// The annotations scoped to this group.
    #[inline]
    #[must_use]
    pub fn scoped_annotations(self) -> &'a [ContentAnnotation] {
        match self {
            Self::Angle(group) => group.annotations.as_slice(),
            Self::Quotation(quotation) => quotation.annotations,
            Self::Pho(_) | Self::Sin(_) => &[],
        }
    }

    /// The content this group encloses.
    #[inline]
    #[must_use]
    pub const fn content(self) -> &'a BracketedContent {
        match self {
            Self::Angle(group) => &group.group.content,
            Self::Quotation(quotation) => &quotation.quotation.content,
            Self::Pho(group) => &group.content,
            Self::Sin(group) => &group.content,
        }
    }
}

impl<'a> ContentStructure<'a> {
    /// The content this item encloses, if any.
    ///
    /// Folds the two container-bearing variants together for walkers that only
    /// need to recurse and do not care which kind of container they are in.
    #[inline]
    #[must_use]
    pub fn enclosed(self) -> Option<&'a [BracketedItem]> {
        match self {
            Self::Retrace(retrace) => Some(retrace.inner().content.items()),
            Self::Group(group) => Some(group.content().content.as_slice()),
            Self::Word(_) | Self::Leaf(_) => None,
        }
    }
}

/// What a visitor wants to happen after the item it was just handed: walk
/// on into what it encloses, or stop the traversal.
///
/// An enum rather than a `bool` so each visitor's answer names its intent
/// at the call site. A third state, `Skip` (leave this item's contents and
/// carry on with its siblings), served the nested-quotation rule alone,
/// which answered for a quotation's whole subtree; it went with that rule
/// (E372, retired on 2026-12-02), since no visitor left needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Descend {
    /// Walk what this item encloses.
    Into,
    /// Stop the traversal entirely.
    Stop,
}

/// Where a node occurs relative to the root of a structural walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentNesting {
    /// The original item supplied to the walk.
    TopLevel,
    /// An item inside the original item's content.
    Nested,
}

impl ContentStructure<'_> {
    /// Visit this item, then whatever it encloses, outermost first.
    ///
    /// # Why descent has ONE owner
    ///
    /// This module already owns which variants contain content
    /// ([`Self::enclosed`]); the walk over them was written out four times
    /// anyway, in `any_word`, in `validation::retrace::visit::visit_structure`,
    /// and twice in the nested-quotation rule (E372, since retired). Every one
    /// of them was the same
    /// `enclosed()` loop with a different action at the node, and every one is
    /// a place the next container variant would be a silent omission.
    ///
    /// Recursive and closure-driven rather than an `Iterator`, deliberately: an
    /// iterator over a tree needs an explicit stack, and this runs per utterance
    /// of every file in a six-figure corpus. This allocates nothing.
    /// [`Descend::Stop`] ends the traversal. To carry a value out when the
    /// walk stops, use [`Self::try_walk`].
    pub fn walk(self, visit: &mut impl FnMut(Self) -> Descend) {
        let (ControlFlow::Continue(()) | ControlFlow::Break(())) =
            self.try_walk(&mut |item, _| match visit(item) {
                Descend::Into => ControlFlow::Continue(()),
                Descend::Stop => ControlFlow::Break(()),
            });
    }

    /// Visit each node with its nesting. A break returns its payload across
    /// every enclosing level without visiting later nodes.
    pub fn try_walk<B>(
        self,
        visit: &mut impl FnMut(Self, ContentNesting) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        self.walk_inner(ContentNesting::TopLevel, visit)
    }

    fn walk_inner<B>(
        self,
        nesting: ContentNesting,
        visit: &mut impl FnMut(Self, ContentNesting) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        visit(self, nesting)?;
        if let Some(content) = self.enclosed() {
            for item in content {
                item.structure().walk_inner(ContentNesting::Nested, visit)?;
            }
        }
        ControlFlow::Continue(())
    }

    /// Where this item is, including its annotations when it has them.
    ///
    /// Infallible: every item, leaves included, records its own location
    /// (`Unlocated` only for a constructed or imported value). Until
    /// 2026-11-26 a leaf answered `None` here, on the belief that events,
    /// pauses and the delimiters record none; each of them does.
    #[inline]
    #[must_use]
    pub const fn location(self) -> crate::Location {
        match self {
            Self::Word(word) => word.location(),
            Self::Retrace(retrace) => retrace.location(),
            Self::Group(group) => group.location(),
            Self::Leaf(leaf) => leaf.location,
        }
    }

    /// Whether any word beneath this item satisfies `predicate`.
    ///
    /// # Why this is here and not written out at each caller
    ///
    /// Two validators wanted the same recursion, each with a different word
    /// predicate, and each hand-rolled it:
    ///
    /// - `retrace::without_words::contains_word`: is there ANY word
    /// - `temporal::has_transcribed_content`: any word that is transcribed
    ///
    /// That is the same duplicated-traversal shape this module exists to end,
    /// one level up: the module owns "which variants contain content", and the
    /// callers were each re-deriving "walk them all and test the leaves". A
    /// question about containers rather than words walks with
    /// [`Self::walk`] directly.
    pub fn any_word(self, predicate: &impl Fn(&Word) -> bool) -> bool {
        self.try_walk(&mut |structure, _| match structure {
            Self::Word(word) if word.words().any(predicate) => ControlFlow::Break(()),
            Self::Word(_) | Self::Retrace(_) | Self::Group(_) | Self::Leaf(_) => {
                ControlFlow::Continue(())
            }
        })
        .is_break()
    }

    /// Whether this item is, or encloses, an unreadable stretch, over which
    /// a rule about what the item holds cannot decide.
    pub fn holds_unreadable(self) -> bool {
        self.try_walk(&mut |structure, _| match structure {
            Self::Leaf(leaf) if matches!(leaf.content, LeafContent::Unreadable(_)) => {
                ControlFlow::Break(())
            }
            Self::Word(_) | Self::Retrace(_) | Self::Group(_) | Self::Leaf(_) => {
                ControlFlow::Continue(())
            }
        })
        .is_break()
    }
}

impl<'a> ContentStructure<'a> {
    /// The annotations scoped to THIS item, empty when it carries none.
    ///
    /// One owner for the annotation axis, which this type used to answer
    /// inconsistently: an annotated group kept its annotations, an annotated
    /// retrace had them dropped on the way in, and an annotated event or
    /// action became a payload-free `Other`. A downstream crate wanting "does
    /// this carry annotations" therefore had to hand-roll a 22-arm match, and
    /// did.
    ///
    /// Scoped to the item itself, NOT to anything beneath it: a caller asking
    /// about a container's contents walks [`ContentStructure::enclosed`].
    #[must_use]
    pub fn scoped_annotations(self) -> &'a [ContentAnnotation] {
        match self {
            Self::Word(word) => word.scoped_annotations(),
            Self::Retrace(retrace) => retrace.scoped_annotations(),
            Self::Group(group) => group.scoped_annotations(),
            Self::Leaf(leaf) => leaf.annotations,
        }
    }
}

impl<'a> WordRef<'a> {
    /// The annotations scoped to this word.
    ///
    /// Delegates to `ScopedAnnotated` for both carriers. `Bare` is the only
    /// spelling with no impl to call, and `Word` has no annotations field, so
    /// the empty slice there is a fact about the struct rather than a decision
    /// made here. The predecessor decided all three by hand and answered wrong
    /// for `Replaced`.
    #[inline]
    #[must_use]
    pub fn scoped_annotations(self) -> &'a [ContentAnnotation] {
        match self {
            Self::Annotated(annotated) => annotated.scoped_annotations(),
            Self::Replaced(replaced) => replaced.scoped_annotations(),
            Self::Bare(_) => &[],
        }
    }
}

/// A notation leaf (separators, bullets, freecodes, actions, the long-feature
/// and nonvocal delimiters) carrying no annotations, at `location`.
const fn notation<'a>(location: crate::Location) -> ContentStructure<'a> {
    ContentStructure::Leaf(LeafRef::bare(LeafContent::Notation, location))
}

impl UtteranceContent {
    /// Classify this item for traversal. See [`ContentStructure`].
    ///
    /// `#[inline]` because this is called once per content item on the hottest
    /// walk in the crate, and `[profile.release]` here deliberately carries no
    /// LTO, so a cross-codegen-unit call would not be inlined on its own.
    #[inline]
    #[must_use]
    pub fn structure(&self) -> ContentStructure<'_> {
        match self {
            Self::Word(word) => ContentStructure::Word(WordRef::Bare(word)),
            Self::AnnotatedWord(annotated) => ContentStructure::Word(WordRef::Annotated(annotated)),
            Self::ReplacedWord(replaced) => ContentStructure::Word(WordRef::Replaced(replaced)),
            Self::Retrace(retrace) => ContentStructure::Retrace(RetraceRef::Bare(retrace)),
            Self::AnnotatedRetrace(annotated) => {
                ContentStructure::Retrace(RetraceRef::Annotated(annotated))
            }
            Self::AnnotatedEvent(annotated) => {
                ContentStructure::Leaf(LeafRef::annotated(LeafContent::Spoken, annotated))
            }
            Self::Action(action) => {
                ContentStructure::Leaf(LeafRef::bare(LeafContent::Notation, action.location))
            }
            Self::AnnotatedAction(annotated) => {
                ContentStructure::Leaf(LeafRef::annotated(LeafContent::Notation, annotated))
            }
            Self::Group(group) => ContentStructure::Group(GroupRef::Angle(AngleRef::bare(group))),
            Self::AnnotatedGroup(annotated) => {
                ContentStructure::Group(GroupRef::Angle(AngleRef::annotated(annotated)))
            }
            Self::AnnotatedQuotation(annotated) => {
                ContentStructure::Group(GroupRef::Quotation(QuotationRef::annotated(annotated)))
            }
            Self::Quotation(quotation) => {
                ContentStructure::Group(GroupRef::Quotation(QuotationRef::bare(quotation)))
            }
            Self::UnderlineBegin(marker) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::UnderlineBegin(marker.location()),
                marker.location(),
            )),
            Self::UnderlineEnd(marker) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::UnderlineEnd(marker.location()),
                marker.location(),
            )),
            Self::PhoGroup(group) => ContentStructure::Group(GroupRef::Pho(group)),
            Self::SinGroup(group) => ContentStructure::Group(GroupRef::Sin(group)),
            // Listed rather than caught by `_`: a catch-all here would route a
            // future container variant to "leaf", which is the exact drift this
            // module exists to end.
            Self::OverlapPoint(point) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::OverlapPoint(point),
                point.location,
            )),
            Self::OtherSpokenEvent(event) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::Interposed(event.word()),
                event.location,
            )),
            Self::Pause(pause) => {
                ContentStructure::Leaf(LeafRef::bare(LeafContent::Pause, pause.location))
            }
            Self::Event(event) => {
                ContentStructure::Leaf(LeafRef::bare(LeafContent::Spoken, event.location))
            }
            Self::Unreadable(stretch) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::Unreadable(stretch),
                stretch.location,
            )),
            Self::OrphanAnnotation(orphan) => notation(orphan.location()),
            Self::Freecode(freecode) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::Freecode(freecode),
                freecode.location,
            )),
            Self::Separator(separator) => notation(separator.location()),
            Self::InternalBullet(bullet) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::InternalBullet(bullet),
                bullet.location(),
            )),
            Self::LongFeatureBegin(begin) => notation(begin.location),
            Self::LongFeatureEnd(end) => notation(end.location),
            Self::NonvocalBegin(begin) => notation(begin.location),
            Self::NonvocalEnd(end) => notation(end.location),
            Self::NonvocalSimple(simple) => notation(simple.location),
        }
    }
}

impl BracketedItem {
    /// Classify this item for traversal. See [`ContentStructure`].
    #[inline]
    #[must_use]
    pub fn structure(&self) -> ContentStructure<'_> {
        match self {
            Self::Word(word) => ContentStructure::Word(WordRef::Bare(word)),
            Self::AnnotatedWord(annotated) => ContentStructure::Word(WordRef::Annotated(annotated)),
            Self::ReplacedWord(replaced) => ContentStructure::Word(WordRef::Replaced(replaced)),
            Self::Group(group) => ContentStructure::Group(GroupRef::Angle(AngleRef::bare(group))),
            Self::Retrace(retrace) => ContentStructure::Retrace(RetraceRef::Bare(retrace)),
            Self::AnnotatedRetrace(annotated) => {
                ContentStructure::Retrace(RetraceRef::Annotated(annotated))
            }
            Self::AnnotatedGroup(annotated) => {
                ContentStructure::Group(GroupRef::Angle(AngleRef::annotated(annotated)))
            }
            Self::AnnotatedQuotation(annotated) => {
                ContentStructure::Group(GroupRef::Quotation(QuotationRef::annotated(annotated)))
            }
            Self::Quotation(quotation) => {
                ContentStructure::Group(GroupRef::Quotation(QuotationRef::bare(quotation)))
            }
            Self::UnderlineBegin(marker) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::UnderlineBegin(marker.location()),
                marker.location(),
            )),
            Self::UnderlineEnd(marker) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::UnderlineEnd(marker.location()),
                marker.location(),
            )),
            Self::PhoGroup(group) => ContentStructure::Group(GroupRef::Pho(group)),
            Self::SinGroup(group) => ContentStructure::Group(GroupRef::Sin(group)),
            Self::AnnotatedEvent(annotated) => {
                ContentStructure::Leaf(LeafRef::annotated(LeafContent::Spoken, annotated))
            }
            Self::AnnotatedAction(annotated) => {
                ContentStructure::Leaf(LeafRef::annotated(LeafContent::Notation, annotated))
            }
            // Exhaustive for the same reason as above.
            Self::OverlapPoint(point) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::OverlapPoint(point),
                point.location,
            )),
            Self::OtherSpokenEvent(event) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::Interposed(event.word()),
                event.location,
            )),
            Self::Pause(pause) => {
                ContentStructure::Leaf(LeafRef::bare(LeafContent::Pause, pause.location))
            }
            Self::Event(event) => {
                ContentStructure::Leaf(LeafRef::bare(LeafContent::Spoken, event.location))
            }
            Self::Unreadable(stretch) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::Unreadable(stretch),
                stretch.location,
            )),
            Self::Action(action) => notation(action.location),
            Self::OrphanAnnotation(orphan) => notation(orphan.location()),
            Self::Freecode(freecode) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::Freecode(freecode),
                freecode.location,
            )),
            Self::Separator(separator) => notation(separator.location()),
            Self::InternalBullet(bullet) => ContentStructure::Leaf(LeafRef::bare(
                LeafContent::InternalBullet(bullet),
                bullet.location(),
            )),
            Self::LongFeatureBegin(begin) => notation(begin.location),
            Self::LongFeatureEnd(end) => notation(end.location),
            Self::NonvocalBegin(begin) => notation(begin.location),
            Self::NonvocalEnd(end) => notation(end.location),
            Self::NonvocalSimple(simple) => notation(simple.location),
        }
    }
}

/// Which kind of container a group is, independent of how it is borrowed.
///
/// [`GroupRef`] encodes this in its variants, which is right for a `Copy` view
/// whose callers want the payload. A walker that only needs to DECIDE (does
/// this tier domain descend into a phonological group?) wants the kind alone,
/// and [`GroupMut`] cannot spell it as variants without repeating the payload
/// split six times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// `<...>`, annotated or not.
    Angle,
    /// A quotation, annotated or not.
    Quotation,
    /// A phonological group.
    Pho,
    /// A sign or gesture group.
    Sin,
}

impl GroupRef<'_> {
    /// Source location of the group, or `Unlocated` for a constructed/imported value.
    #[inline]
    #[must_use]
    pub const fn location(self) -> crate::Location {
        match self {
            Self::Angle(group) => group.location,
            Self::Quotation(quotation) => quotation.location,
            Self::Pho(group) => group.location,
            Self::Sin(group) => group.location,
        }
    }
}

impl GroupRef<'_> {
    /// Which kind of container this is.
    #[inline]
    #[must_use]
    pub const fn kind(self) -> GroupKind {
        match self {
            Self::Angle(_) => GroupKind::Angle,
            Self::Quotation(_) => GroupKind::Quotation,
            Self::Pho(_) => GroupKind::Pho,
            Self::Sin(_) => GroupKind::Sin,
        }
    }
}

/// A container reached through `&mut`: its kind, its annotations, and the
/// content it encloses.
///
/// # Why this is not `ContentStructure` with `&mut` substituted
///
/// [`ContentStructure`] is `Copy` and its accessors take `self`, which a
/// unique borrow cannot do twice. A walker needs BOTH the annotations that
/// gate the descent and the content to descend into, so this hands over all
/// three facts at once ([`Self::into_parts`]) rather than offering three
/// accessors of which only the first is callable.
///
/// That is also the property worth having: the content cannot be obtained
/// while forgetting the annotations and the kind that decide whether to use
/// it. The four `_mut` walkers each wrote a container arm PER VARIANT applying
/// different gate rules, and the arms drifted: `walk/bracketed.rs` shipped
/// four ungated `AnnotatedQuotation` arms on 2026-08-26 while `count.rs` gated
/// the same variant, so the two disagreed about one node.
///
/// # It supplies FACTS, not policy
///
/// Deliberately no `should_descend(domain)` method. `TierDomain` is an
/// alignment concept and this module answers "what shape is this", exactly as
/// [`ContentStructure`]'s own header says. The gates stay with the walkers
/// that own them; what changes is that they are written once per walker
/// instead of once per container variant.
#[derive(Debug)]
pub struct GroupMut<'a> {
    kind: GroupKind,
    scoped_annotations: &'a [ContentAnnotation],
    content: &'a mut BracketedContent,
}

impl<'a> GroupMut<'a> {
    /// The kind, the annotations scoped to this group, and its content.
    ///
    /// The annotations are empty for the unannotated spellings, matching
    /// [`GroupRef::scoped_annotations`]. The two references borrow DISJOINT
    /// fields, which is what makes handing out a shared and a unique borrow
    /// together sound.
    #[inline]
    #[must_use]
    pub const fn into_parts(
        self,
    ) -> (GroupKind, &'a [ContentAnnotation], &'a mut BracketedContent) {
        (self.kind, self.scoped_annotations, self.content)
    }
}

/// A content item that encloses further content, reached through `&mut`.
///
/// Retraces are separate from groups for the same reason [`ContentStructure`]
/// separates them: their descent is gated by the tier domain alone, never by
/// annotations, and a walker that conflated the two would apply the wrong
/// rule.
#[derive(Debug)]
pub enum ContainerMut<'a> {
    /// A group, quotation, or phonological/sign group.
    Group(GroupMut<'a>),
    /// A retrace; the material it retraces is its content, one bare item or
    /// a group.
    Retrace(&'a mut RetraceContent),
}

impl UtteranceContent {
    /// The content this item encloses, reached mutably, or `None` for a leaf.
    ///
    /// The mutable counterpart of [`ContentStructure::enclosed`], except that
    /// it keeps the kind and annotations `enclosed` discards, because those
    /// are what every caller's descent gate reads.
    #[inline]
    pub fn container_mut(&mut self) -> Option<ContainerMut<'_>> {
        match self {
            Self::Group(group) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Angle,
                scoped_annotations: &[],
                content: &mut group.content,
            })),
            Self::AnnotatedGroup(annotated) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Angle,
                scoped_annotations: &annotated.scoped_annotations,
                content: &mut annotated.inner.content,
            })),
            Self::Quotation(quotation) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Quotation,
                scoped_annotations: &[],
                content: &mut quotation.content,
            })),
            Self::AnnotatedQuotation(annotated) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Quotation,
                scoped_annotations: &annotated.scoped_annotations,
                content: &mut annotated.inner.content,
            })),
            Self::PhoGroup(group) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Pho,
                scoped_annotations: &[],
                content: &mut group.content,
            })),
            Self::SinGroup(group) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Sin,
                scoped_annotations: &[],
                content: &mut group.content,
            })),
            Self::Retrace(retrace) => Some(ContainerMut::Retrace(&mut retrace.content)),
            Self::AnnotatedRetrace(annotated) => {
                Some(ContainerMut::Retrace(&mut annotated.inner.content))
            }
            // Leaves. Listed rather than `_ =>` so a new container variant is a
            // compile error here, which is the whole reason this module exists.
            Self::Word(_)
            | Self::OverlapPoint(_)
            | Self::AnnotatedWord(_)
            | Self::ReplacedWord(_)
            | Self::Event(_)
            | Self::AnnotatedEvent(_)
            | Self::Action(_)
            | Self::AnnotatedAction(_)
            | Self::Pause(_)
            | Self::OrphanAnnotation(_)
            | Self::Unreadable(_)
            | Self::Freecode(_)
            | Self::Separator(_)
            | Self::InternalBullet(_)
            | Self::LongFeatureBegin(_)
            | Self::LongFeatureEnd(_)
            | Self::UnderlineBegin(_)
            | Self::UnderlineEnd(_)
            | Self::NonvocalBegin(_)
            | Self::NonvocalEnd(_)
            | Self::NonvocalSimple(_)
            | Self::OtherSpokenEvent(_) => None,
        }
    }
}

impl BracketedItem {
    /// The content this item encloses, reached mutably, or `None` for a leaf.
    ///
    /// The bracketed counterpart of [`UtteranceContent::container_mut`]. Both
    /// bare and annotated group variants retain their content; this model view
    /// does not certify which spellings the parser admits as valid CHAT.
    #[inline]
    pub fn container_mut(&mut self) -> Option<ContainerMut<'_>> {
        match self {
            Self::Group(group) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Angle,
                scoped_annotations: &[],
                content: &mut group.content,
            })),
            Self::AnnotatedGroup(annotated) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Angle,
                scoped_annotations: &annotated.scoped_annotations,
                content: &mut annotated.inner.content,
            })),
            Self::Quotation(quotation) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Quotation,
                scoped_annotations: &[],
                content: &mut quotation.content,
            })),
            Self::AnnotatedQuotation(annotated) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Quotation,
                scoped_annotations: &annotated.scoped_annotations,
                content: &mut annotated.inner.content,
            })),
            Self::PhoGroup(group) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Pho,
                scoped_annotations: &[],
                content: &mut group.content,
            })),
            Self::SinGroup(group) => Some(ContainerMut::Group(GroupMut {
                kind: GroupKind::Sin,
                scoped_annotations: &[],
                content: &mut group.content,
            })),
            Self::Retrace(retrace) => Some(ContainerMut::Retrace(&mut retrace.content)),
            Self::AnnotatedRetrace(annotated) => {
                Some(ContainerMut::Retrace(&mut annotated.inner.content))
            }
            // Leaves, listed rather than `_ =>` for the reason above.
            Self::Word(_)
            | Self::OverlapPoint(_)
            | Self::AnnotatedWord(_)
            | Self::ReplacedWord(_)
            | Self::Event(_)
            | Self::AnnotatedEvent(_)
            | Self::Pause(_)
            | Self::Action(_)
            | Self::AnnotatedAction(_)
            | Self::Separator(_)
            | Self::InternalBullet(_)
            | Self::OrphanAnnotation(_)
            | Self::Unreadable(_)
            | Self::Freecode(_)
            | Self::LongFeatureBegin(_)
            | Self::LongFeatureEnd(_)
            | Self::UnderlineBegin(_)
            | Self::UnderlineEnd(_)
            | Self::NonvocalBegin(_)
            | Self::NonvocalEnd(_)
            | Self::NonvocalSimple(_)
            | Self::OtherSpokenEvent(_) => None,
        }
    }
}

#[cfg(test)]
mod container_mut_tests {
    use super::*;
    use crate::model::{BracketedContent, Group, Quotation};

    /// The unannotated spellings report NO annotations, which is what makes the
    /// four `_mut` walkers' collapse behaviour-preserving.
    ///
    /// SURVIVES a type: the walkers replaced their per-variant container arms with one gate
    /// per RULE, and the bare `Group` / `Quotation` arms previously had NO gate
    /// at all. They now route through `descent::descends_into_group`, whose
    /// annotation arm reduces to `domain == Mor && annotations.iter().any(..)`.
    /// That is `false` for an empty slice, so the collapse preserves the
    /// unconditional descent, and
    /// this pins the empty-slice half of that argument at the source. A type
    /// cannot state it: `&'a [ContentAnnotation]` admits both empty and not.
    /// Guards: Bare angle and quotation containers expose empty annotation slices.
    /// Kind: contract
    /// Not a type: `ContainerMut` borrows owned nested content and exposes group-kind-specific
    ///   annotation slices. Runtime variant dispatch must preserve unconditional descent and
    ///   distinguish angle from quotation kinds.
    /// State: none
    /// Concurrency: none
    #[test]
    fn unannotated_containers_carry_no_annotations() -> Result<(), Box<dyn std::error::Error>> {
        let mut bare_group = UtteranceContent::Group(Group::new(
            crate::Location::Unlocated,
            BracketedContent::new(crate::model::NonEmptyVec::new(
                BracketedItem::Word(Box::new(Word::new(
                    crate::Location::Unlocated,
                    crate::WordText::from(crate::word_text!("dog")),
                ))),
                [],
            )),
        ));
        let Some(ContainerMut::Group(group)) = bare_group.container_mut() else {
            return Err("a bare group is a container".into());
        };
        let (kind, annotations, _) = group.into_parts();
        assert_eq!(kind, GroupKind::Angle);
        assert!(annotations.is_empty(), "a bare group gates on nothing");

        let mut bare_quotation = UtteranceContent::Quotation(Quotation::new(
            crate::Location::Unlocated,
            BracketedContent::new(crate::model::NonEmptyVec::new(
                BracketedItem::Word(Box::new(Word::new(
                    crate::Location::Unlocated,
                    crate::WordText::from(crate::word_text!("dog")),
                ))),
                [],
            )),
        ));
        let Some(ContainerMut::Group(group)) = bare_quotation.container_mut() else {
            return Err("a bare quotation is a container".into());
        };
        let (kind, annotations, _) = group.into_parts();
        assert_eq!(
            kind,
            GroupKind::Quotation,
            "a quotation is not an angle group"
        );
        assert!(annotations.is_empty(), "a bare quotation gates on nothing");
        Ok(())
    }

    /// A leaf is not a container, so a walker cannot descend into one.
    /// Guards: A pause leaf exposes no mutable nested container.
    /// Kind: contract
    /// Not a type: `ContainerMut` borrows owned nested content and exposes group-kind-specific
    ///   annotation slices. The dynamic `UtteranceContent` projection must withhold container access
    ///   for a pause variant.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_leaf_has_no_container() {
        let mut pause = UtteranceContent::Pause(crate::model::Pause::new(
            crate::Location::Unlocated,
            crate::model::PauseDuration::Short,
        ));
        assert!(pause.container_mut().is_none());
    }
}
