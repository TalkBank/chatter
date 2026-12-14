//! Typed kinds: wrappers classified by kind number, never by name.
//!
//! A concrete kind of a generated grammar is [`KindNode<'t, G, KIND>`], one
//! type per kind number; a generated module names each with an alias such
//! as `WordNode<'t>`. A grammar supertype is a generated enum of its
//! concrete subtypes. Both classify a node by the kind number its symbol is
//! bound to in the admitted grammar, so a node of another grammar that
//! happens to share a kind name is never admitted.
//!
//! A wrapper keeps the admitted grammar with its node, so a kind that has a
//! rule ([`crate::Ruled`]) is walked from its wrapper with no further check:
//! [`KindNode::walk`] and [`SourceBound::walk`] cannot be refused a kind,
//! because the type already is one.
//!
//! # Families
//!
//! A kind wrapper comes in two forms, called families: bare ([`Raw`]), and
//! bound to the source slice it was classified from ([`Bound`]). A generated
//! supertype enum is generic over the family, so `ItemChoice<'t>` holds bare
//! subtype wrappers and `ItemChoice<'t, Bound<'s>>` holds
//! [`SourceBound`] ones: one enum, not two.
//!
//! # Why nothing here can be forged
//!
//! Classification happens inside the runtime. Generated code (and anyone
//! else) is handed a [`Binder`], which the runtime mints for one node and
//! whose only operation is [`Binder::bind`]: ask whether that node is of a
//! concrete kind, and get the wrapper of the binder's family if so. A
//! [`SourceBound`] is made only there, from the binder's own slice, and
//! keeps that slice. So no code outside this crate ever pairs a node with a
//! text: there is no constructor to call and no trait to implement that
//! would do it.

use std::fmt;
use std::marker::PhantomData;

use tree_sitter::{Node, TreeCursor};
use tsgu_kernel::KindId;

use crate::grammar::{GeneratedGrammar, Kind, RuleOf, Ruled};
use crate::node::LanguageNode;
use crate::source::{SourceBindingError, SourceDescendants, SourceSlice};
use crate::walk::{PlacedWalk, RuleParent, place};

/// What only this crate can name: the seals of [`Family`] and
/// [`ConcreteKind`], and the token their hidden constructor asks for.
mod sealed {
    use tsgu_kernel::KindId;

    use crate::grammar::GeneratedGrammar;
    use crate::node::LanguageNode;

    /// Implemented by [`super::Raw`] and [`super::Bound`] only.
    pub trait Family {}

    /// Proof that a call comes from this crate: the type cannot be named,
    /// let alone built, anywhere else.
    pub struct Token(pub(super) ());

    /// Implemented by [`super::KindNode`] of grammar `G` only. `G` is part
    /// of the seal: without it, a crate owning another grammar marker could
    /// declare this grammar's `KindNode` a concrete kind of its own and
    /// have its nodes wrapped as this grammar's.
    pub trait Concrete<'tree, G: GeneratedGrammar>: Sized {
        /// The wrapper of a node whose kind number is `kind`, if this is
        /// that kind. A supertrait's methods can be called through a bound
        /// even when the trait cannot be named, so the token is what keeps
        /// this one to the runtime.
        fn admit(kind: KindId, node: LanguageNode<'tree, G>, token: Token) -> Option<Self>;
    }
}

/// Expose the native node of a typed wrapper.
pub trait AsRawNode<'tree> {
    /// The underlying Tree-sitter node.
    fn raw_node(&self) -> Node<'tree>;
}

impl<'tree> AsRawNode<'tree> for Node<'tree> {
    fn raw_node(&self) -> Self {
        *self
    }
}

/// A concrete kind of grammar `G`: a [`KindNode`] at one kind number.
/// Sealed, so the wrapper of a concrete kind is always the runtime's.
pub trait ConcreteKind<'tree, G: GeneratedGrammar>:
    Copy + fmt::Debug + AsRawNode<'tree> + sealed::Concrete<'tree, G>
{
    /// The kind, as the grammar's catalogue states it: the name
    /// `Node::kind` reports and whether the kind is named. For code that
    /// is generic over the kind; a concrete wrapper has the same constant
    /// as [`KindNode::KIND`].
    const KIND: Kind;
}

/// The form a classified kind takes: bare ([`Raw`]) or bound to its source
/// slice ([`Bound`]). Sealed: these two are the only families.
pub trait Family<'tree, G: GeneratedGrammar>: sealed::Family + Sized {
    /// What a classification in this family starts from: the node, and in
    /// the source-bound family the slice that holds it.
    type Origin: Copy + AsRawNode<'tree>;

    /// The wrapper of concrete kind `K` in this family.
    type Wrapped<K: ConcreteKind<'tree, G>>: Copy + fmt::Debug + AsRawNode<'tree>;

    /// The wrapper of the binder's node, if it is of kind `K`. The same as
    /// [`Binder::bind`], which is how it is usually written.
    fn bind<K: ConcreteKind<'tree, G>>(binder: &Binder<'tree, G, Self>)
    -> Option<Self::Wrapped<K>>;
}

/// The family of bare kind wrappers: a wrapper is the kind type itself.
#[derive(Clone, Copy, Debug)]
pub enum Raw {}

/// The family of kind wrappers bound to a source slice: a wrapper is a
/// [`SourceBound`]. A type only: no value of it exists.
#[derive(Clone, Copy, Debug)]
pub struct Bound<'source>(PhantomData<&'source str>, std::convert::Infallible);

impl sealed::Family for Raw {}
impl sealed::Family for Bound<'_> {}

impl<'tree, G: GeneratedGrammar> Family<'tree, G> for Raw {
    type Origin = LanguageNode<'tree, G>;
    type Wrapped<K: ConcreteKind<'tree, G>> = K;

    fn bind<K: ConcreteKind<'tree, G>>(binder: &Binder<'tree, G, Self>) -> Option<K> {
        K::admit(binder.kind, binder.origin, sealed::Token(()))
    }
}

impl<'tree, 'source, G: GeneratedGrammar> Family<'tree, G> for Bound<'source> {
    type Origin = SourceSlice<'tree, 'source, G>;
    type Wrapped<K: ConcreteKind<'tree, G>> = SourceBound<'tree, 'source, G, K>;

    fn bind<K: ConcreteKind<'tree, G>>(
        binder: &Binder<'tree, G, Self>,
    ) -> Option<SourceBound<'tree, 'source, G, K>> {
        let slice = binder.origin;
        // The wrapper and the slice are of the one node the binder holds.
        K::admit(binder.kind, slice.language_node(), sealed::Token(()))
            .map(|node| SourceBound { node, slice })
    }
}

/// One node about to be classified in family `F`: its kind number, and
/// what the family's wrapper is made from.
///
/// Only the runtime makes one ([`crate::LanguageNode::typed`] and
/// [`SourceSlice::typed`]), each for the node it was asked about.
pub struct Binder<'tree, G: GeneratedGrammar, F: Family<'tree, G>> {
    kind: KindId,
    origin: F::Origin,
}

impl<'tree, G: GeneratedGrammar, F: Family<'tree, G>> Binder<'tree, G, F> {
    /// The binder of a node of the grammar's language whose kind number is
    /// `kind`; `origin` holds that node.
    pub(crate) const fn new(kind: KindId, origin: F::Origin) -> Self {
        Self { kind, origin }
    }

    /// The node's kind number.
    #[must_use]
    pub const fn kind(&self) -> KindId {
        self.kind
    }

    /// The wrapper of this node in family `F`, if the node is of concrete
    /// kind `K`. A generated supertype asks each of its subtypes in turn.
    #[must_use]
    pub fn bind<K: ConcreteKind<'tree, G>>(&self) -> Option<F::Wrapped<K>> {
        F::bind(self)
    }
}

impl<'tree, G: GeneratedGrammar, F: Family<'tree, G>> fmt::Debug for Binder<'tree, G, F> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Binder")
            .field("kind", &self.kind)
            .field("node", &self.origin.raw_node())
            .finish()
    }
}

/// A kind of grammar `G` that a node can be classified as: a concrete kind
/// ([`KindNode`]) or a generated supertype enum.
///
/// It names the kind in every family: `In<Raw>` is the bare wrapper and
/// `In<Bound<'s>>` the source-bound one, so `slice.typed::<WordNode>()`
/// and `node.typed::<WordNode>()` name the same kind and return the form
/// their input can carry.
pub trait FromKind<'tree, G: GeneratedGrammar> {
    /// This kind's wrapper in family `F`.
    type In<F: Family<'tree, G>>;

    /// The wrapper of the binder's node, if it is of this kind.
    fn from_kind<F: Family<'tree, G>>(binder: &Binder<'tree, G, F>) -> Option<Self::In<F>>;
}

/// A node of concrete kind number `KIND` of grammar `G`, with the admitted
/// grammar whose bindings classified it. Only classification makes one, so
/// holding one is holding a node of that kind.
pub struct KindNode<'tree, G: GeneratedGrammar, const KIND: usize> {
    node: LanguageNode<'tree, G>,
}

impl<G: GeneratedGrammar, const KIND: usize> Clone for KindNode<'_, G, KIND> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<G: GeneratedGrammar, const KIND: usize> Copy for KindNode<'_, G, KIND> {}

impl<G: GeneratedGrammar, const KIND: usize> fmt::Debug for KindNode<'_, G, KIND> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("KindNode")
            .field(&KIND)
            .field(&self.node.node())
            .finish()
    }
}

impl<'tree, G: GeneratedGrammar, const KIND: usize> sealed::Concrete<'tree, G>
    for KindNode<'tree, G, KIND>
{
    fn admit(kind: KindId, node: LanguageNode<'tree, G>, _: sealed::Token) -> Option<Self> {
        (kind.0 == KIND).then_some(Self { node })
    }
}

/// The kind at position `at` of a catalogue, if it has that many.
const fn kind_at(mut kinds: &'static [Kind], mut at: usize) -> Option<Kind> {
    while let [first, rest @ ..] = kinds {
        if at == 0 {
            return Some(*first);
        }
        at -= 1;
        kinds = rest;
    }
    None
}

impl<'tree, G: GeneratedGrammar, const KIND: usize> KindNode<'tree, G, KIND> {
    /// The kind, as the grammar's catalogue states it: the name
    /// `Node::kind` reports and whether the kind is named.
    ///
    /// A constant, read from the catalogue when the code that names it is
    /// compiled. A kind number outside the catalogue fails that
    /// compilation; a generated alias never has one.
    pub const KIND: Kind = match kind_at(G::CATALOGUE, KIND) {
        Some(kind) => kind,
        None => panic!("a kind number is outside its grammar's catalogue"),
    };

    /// Forget the kind: this node as a node of the grammar's language.
    #[must_use]
    pub const fn language_node(self) -> LanguageNode<'tree, G> {
        self.node
    }
}

impl<'tree, G: Ruled<KIND>, const KIND: usize> KindNode<'tree, G, KIND> {
    /// Walk this node's children against its kind's rule. Nothing can be
    /// refused: the node is of the rule's kind by its type, the rule's
    /// table is a constant, and the children of a node of the admitted
    /// language are nodes of it.
    #[must_use]
    pub fn walk(
        self,
        cursor: &mut TreeCursor<'tree>,
    ) -> PlacedWalk<LanguageNode<'tree, G>, RuleParent<RuleOf<G, KIND>>> {
        match place(self.node, &RuleOf::<G, KIND>::TABLE, cursor) {
            Ok(walked) => PlacedWalk::of_rule(walked),
            Err(never) => match never {},
        }
    }
}

impl<'tree, G: GeneratedGrammar, const KIND: usize> ConcreteKind<'tree, G>
    for KindNode<'tree, G, KIND>
{
    const KIND: Kind = Self::KIND;
}

impl<'tree, G: GeneratedGrammar, const KIND: usize> FromKind<'tree, G>
    for KindNode<'tree, G, KIND>
{
    type In<F: Family<'tree, G>> = F::Wrapped<Self>;

    fn from_kind<F: Family<'tree, G>>(binder: &Binder<'tree, G, F>) -> Option<F::Wrapped<Self>> {
        binder.bind::<Self>()
    }
}

impl<'tree, G: GeneratedGrammar, const KIND: usize> AsRawNode<'tree> for KindNode<'tree, G, KIND> {
    fn raw_node(&self) -> Node<'tree> {
        self.node.node()
    }
}

/// A concrete kind's wrapper together with the source slice it was
/// classified from.
///
/// Made only by classifying a [`SourceSlice`], and it keeps that slice:
/// its text, its source and [`SourceBound::source_slice`] are the slice's
/// own, never rebuilt from the wrapper.
pub struct SourceBound<'tree, 'source, G: GeneratedGrammar, K> {
    node: K,
    slice: SourceSlice<'tree, 'source, G>,
}

impl<G: GeneratedGrammar, K: Copy> Clone for SourceBound<'_, '_, G, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<G: GeneratedGrammar, K: Copy> Copy for SourceBound<'_, '_, G, K> {}

impl<G: GeneratedGrammar, K: fmt::Debug> fmt::Debug for SourceBound<'_, '_, G, K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SourceBound")
            .field("node", &self.node)
            .field("text", &self.slice.text())
            .finish_non_exhaustive()
    }
}

impl<'tree, 'source, G: GeneratedGrammar, K: Copy> SourceBound<'tree, 'source, G, K> {
    /// The classified wrapper.
    #[must_use]
    pub const fn node(self) -> K {
        self.node
    }

    /// The checked text of that same node.
    #[must_use]
    pub const fn text(self) -> &'source str {
        self.slice.text()
    }

    /// The parse's complete input.
    #[must_use]
    pub const fn source(self) -> &'source str {
        self.slice.source()
    }

    /// Forget the kind: the slice this wrapper was classified from.
    #[must_use]
    pub const fn source_slice(self) -> SourceSlice<'tree, 'source, G> {
        self.slice
    }

    /// Walk this subtree without separating nodes from their source.
    #[must_use]
    pub fn descendants(self) -> SourceDescendants<'tree, 'source, G> {
        self.slice.descendants()
    }
}

impl<'tree, 'source, G: Ruled<KIND>, const KIND: usize>
    SourceBound<'tree, 'source, G, KindNode<'tree, G, KIND>>
{
    /// Walk this node's children against its kind's rule, each child
    /// keeping its checked source text. The kind cannot be refused: it is
    /// the wrapper's type.
    ///
    /// # Errors
    ///
    /// [`SourceBindingError`] when the parser reports a child range that
    /// is not a UTF-8 slice of the source.
    pub fn walk(
        self,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<
        PlacedWalk<SourceSlice<'tree, 'source, G>, RuleParent<RuleOf<G, KIND>>>,
        SourceBindingError,
    > {
        place(self.slice, &RuleOf::<G, KIND>::TABLE, cursor).map(PlacedWalk::of_rule)
    }
}

impl<'tree, G: GeneratedGrammar, K> AsRawNode<'tree> for SourceBound<'tree, '_, G, K> {
    fn raw_node(&self) -> Node<'tree> {
        self.slice.raw_node()
    }
}
