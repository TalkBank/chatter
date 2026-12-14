//! Walked child lists, typed by their origin.
//!
//! A walk is a node's children placed against one rule's table. Where the
//! node came from decides what the walk's verdict can be, so the origin is
//! a type parameter of [`PlacedWalk`]:
//!
//! - [`RuleParent<R>`]: the node is of rule `R`'s kind, which its kind
//!   wrapper's type states ([`crate::KindNode::walk`],
//!   [`crate::SourceBound::walk`]). Its verdict is the
//!   kernel's [`Verdict`]: clean, the parser's flagged error, or a
//!   disagreement between the generated table and the parser.
//! - [`ErrorParent<R>`]: the node is a native ERROR whose children are read
//!   in `R`'s positions so a consumer can keep reading a damaged document.
//!   The parser already flagged the parent, so the verdict is [`Recovered`]:
//!   always flagged, with the child list's own verdict inside, and never
//!   clean or a disagreement at the top.
//!
//! A generated view of rule `R` holds a `PlacedWalk<T, RuleParent<R>>` or a
//! `PlacedWalk<T, ErrorParent<R>>`, so neither a walk of another rule nor a
//! recovered walk can be wrapped as an ordinary view.

use std::fmt;
use std::marker::PhantomData;

use std::convert::Infallible;

use smallvec::SmallVec;
use tree_sitter::{Node, TreeCursor};
use tsgu_kernel::{Child, Placement, Reconstruction, Table, Verdict};

/// How many observed children a walk holds without allocating. Most nodes
/// of a typical grammar have one child, and few have more than four.
const INLINE_CHILDREN: usize = 4;

use crate::grammar::{GeneratedGrammar, Grammar};
use crate::node::LanguageNode;
use crate::scope::Scope;
use crate::source::{SourceBindingError, SourceSlice};

/// The origin of a walk whose node is of rule `R`'s kind. A type only: no
/// value of it exists.
pub struct RuleParent<R>(PhantomData<fn() -> R>);

/// The origin of a walk whose node is a native ERROR read in rule `R`'s
/// positions. A type only: no value of it exists.
pub struct ErrorParent<R>(PhantomData<fn() -> R>);

impl<R> fmt::Debug for RuleParent<R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RuleParent")
    }
}

impl<R> fmt::Debug for ErrorParent<R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ErrorParent")
    }
}

/// The verdict of a walk over a native ERROR's children: the parser
/// flagged the parent, whatever its children are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recovered {
    children: Verdict,
}

impl Recovered {
    /// The verdict of the child list read in the rule's positions. A clean
    /// child list does not make the ERROR parent clean.
    #[must_use]
    pub const fn children(self) -> Verdict {
        self.children
    }
}

/// A node's children, walked against one rule's table; `O` is the walk's
/// origin, [`RuleParent`] or [`ErrorParent`].
pub struct PlacedWalk<T, O> {
    source: T,
    reconstruction: Reconstruction<T>,
    origin: PhantomData<O>,
}

impl<T: fmt::Debug, O> fmt::Debug for PlacedWalk<T, O> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PlacedWalk")
            .field("source", &self.source)
            .field("reconstruction", &self.reconstruction)
            .finish()
    }
}

impl<T, R> PlacedWalk<T, RuleParent<R>> {
    /// A walk of a node checked to be of rule `R`'s kind.
    pub(crate) fn of_rule((source, reconstruction): (T, Reconstruction<T>)) -> Self {
        Self {
            source,
            reconstruction,
            origin: PhantomData,
        }
    }

    /// The verified walk's verdict: clean, the parser's flagged error, or a
    /// disagreement with the parser.
    #[must_use]
    pub const fn verdict(&self) -> Verdict {
        self.reconstruction.verdict()
    }
}

impl<T, R> PlacedWalk<T, ErrorParent<R>> {
    /// A walk of a native ERROR's children in rule `R`'s positions.
    pub(crate) fn of_error((source, reconstruction): (T, Reconstruction<T>)) -> Self {
        Self {
            source,
            reconstruction,
            origin: PhantomData,
        }
    }

    /// Always flagged by the ERROR parent, with the child list's verdict.
    #[must_use]
    pub const fn verdict(&self) -> Recovered {
        Recovered {
            children: self.reconstruction.verdict(),
        }
    }
}

impl<T: Copy, O> PlacedWalk<T, O> {
    /// The node whose children were walked.
    #[must_use]
    pub const fn source(&self) -> T {
        self.source
    }

    /// Every child, in source order, with its placement.
    #[must_use]
    pub const fn children(&self) -> &[(T, Placement)] {
        self.reconstruction.children()
    }

    /// The root scope of this walk's verified placements.
    #[must_use]
    pub const fn scope(&self) -> Scope<'_, T> {
        Scope::of(&self.reconstruction)
    }
}

/// How a walk reads its input.
///
/// An input is a node that carries the proof of its language, with its
/// children as the same kind of input. Two types are one: a
/// [`LanguageNode`], whose children are language nodes and cannot be
/// refused, and a [`SourceSlice`], whose children keep their source and
/// checked text. Not exported: no other type can be walked.
///
/// Children are read through a [`TreeCursor`] the caller owns: one cursor
/// serves a whole lowering, because [`Node::children`] resets it to the
/// parent it is given. The cursor is borrowed only while a node's children
/// are visited, never held by the walk's result.
pub trait Children<'t, G: GeneratedGrammar>: Copy {
    /// Why a child could not be read; uninhabited for a [`LanguageNode`].
    type Refusal;

    /// The node whose children are walked.
    fn node(self) -> Node<'t>;
    /// The admitted grammar whose language made this node. Both inputs
    /// carry it, so a walk never chooses between bindings.
    fn grammar(self) -> &'t Grammar<G>;
    /// Visit every child, in order, as the same kind of input, reading them
    /// through `cursor`, which is reset to this input's node.
    fn visit_children(
        self,
        cursor: &mut TreeCursor<'t>,
        visit: impl FnMut(Self),
    ) -> Result<(), Self::Refusal>;
}

/// Place the children of `source` against `table`, classifying each child
/// through the bindings of the grammar `source` carries, reading them through
/// `cursor`.
///
/// The caller has established what the node is: of the table's rule's
/// kind, or a native ERROR read in that rule's positions. The cursor is the
/// caller's, so a lowering walks a whole document with one allocation.
pub fn place<'t, G: GeneratedGrammar, T: Children<'t, G>>(
    source: T,
    table: &Table<'_>,
    cursor: &mut TreeCursor<'t>,
) -> Result<(T, Reconstruction<T>), T::Refusal> {
    let grammar = source.grammar();
    // The observed children are scratch: the kernel copies each into the
    // walk it returns. Most nodes have a few children, so they stay inline
    // and observing them allocates nothing; a longer list spills to the
    // heap once.
    let mut items: SmallVec<[(T, Child); INLINE_CHILDREN]> = SmallVec::new();
    source.visit_children(cursor, |child| {
        items.push((child, grammar.observe(child.node())));
    })?;
    Ok((source, table.reconstruct(&items)))
}

impl<'t, G: GeneratedGrammar> Children<'t, G> for LanguageNode<'t, G> {
    type Refusal = Infallible;

    fn node(self) -> Node<'t> {
        Self::node(self)
    }

    fn grammar(self) -> &'t Grammar<G> {
        Self::grammar(self)
    }

    fn visit_children(
        self,
        cursor: &mut TreeCursor<'t>,
        visit: impl FnMut(Self),
    ) -> Result<(), Infallible> {
        let (node, grammar) = (Self::node(self), Self::grammar(self));
        // A child is of its parent's tree, so of its parent's language.
        node.children(cursor)
            .map(|child| Self::admitted(child, grammar))
            .for_each(visit);
        Ok(())
    }
}

impl<'t, G: GeneratedGrammar> Children<'t, G> for SourceSlice<'t, '_, G> {
    type Refusal = SourceBindingError;

    fn node(self) -> Node<'t> {
        self.raw()
    }

    fn grammar(self) -> &'t Grammar<G> {
        Self::grammar(self)
    }

    fn visit_children(
        self,
        cursor: &mut TreeCursor<'t>,
        mut visit: impl FnMut(Self),
    ) -> Result<(), SourceBindingError> {
        for child in self.children(cursor) {
            visit(child?);
        }
        Ok(())
    }
}
