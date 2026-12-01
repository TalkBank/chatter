//! A native node, admitted once as a node of the grammar's language.
//!
//! A [`tree_sitter::Node`] says nothing about which compiled language made
//! it, and a kind number is only meaningful through the symbol bindings of
//! the language that did. [`Grammar::node`] is the one place that question
//! is asked of a raw node; its answer is a [`LanguageNode`], which carries
//! the grammar whose bindings read it. Views, kind wrappers and the
//! clean-tree check all start from one, so none of them checks the language
//! again and none can be reached without the check.

use std::fmt;

use tree_sitter::Node;
use tsgu_kernel::{Child, Verdict};

use crate::grammar::{Agreement, GeneratedGrammar, Grammar};
use crate::kinds::{AsRawNode, Binder, FromKind, Raw};

/// A native node of the language grammar `G` was admitted against, with
/// that admission's bindings.
///
/// Made by [`Grammar::node`] (which checks the language), by
/// [`crate::ParsedSource::root_node`] (whose parse went through the
/// grammar), and for the children of a walked node (which are of their
/// parent's tree).
pub struct LanguageNode<'tree, G: GeneratedGrammar> {
    node: Node<'tree>,
    grammar: &'tree Grammar<G>,
}

impl<G: GeneratedGrammar> Clone for LanguageNode<'_, G> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<G: GeneratedGrammar> Copy for LanguageNode<'_, G> {}

impl<G: GeneratedGrammar> fmt::Debug for LanguageNode<'_, G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("LanguageNode")
            .field(&self.node)
            .finish()
    }
}

impl<G: GeneratedGrammar> PartialEq for LanguageNode<'_, G> {
    /// The same node of the same tree.
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
    }
}

impl<G: GeneratedGrammar> Eq for LanguageNode<'_, G> {}

impl<'tree, G: GeneratedGrammar> LanguageNode<'tree, G> {
    /// A node already known to be of `grammar`'s admitted language.
    pub(crate) const fn admitted(node: Node<'tree>, grammar: &'tree Grammar<G>) -> Self {
        Self { node, grammar }
    }

    /// The native node.
    #[must_use]
    pub const fn node(self) -> Node<'tree> {
        self.node
    }

    /// The admitted grammar whose bindings read this node.
    #[must_use]
    pub const fn grammar(self) -> &'tree Grammar<G> {
        self.grammar
    }

    /// Classify this node as kind `K`, by its kind number. `None` when the
    /// node is not of `K`'s kind (an ERROR and a hidden symbol are of none).
    #[must_use]
    pub fn typed<K: FromKind<'tree, G>>(self) -> Option<K::In<Raw>> {
        let kind = self.grammar.kind_of(self.node)?;
        K::from_kind(&Binder::<G, Raw>::new(kind, self))
    }

    /// **The clean-tree check.** Walk every node of this subtree whose kind
    /// has a rule, and collect each whose verdict is a disagreement. A list
    /// the parser marked with an ERROR or a MISSING is its own flagged
    /// error, never a disagreement, so on a tree of the generating grammar
    /// there are none.
    ///
    /// The whole check uses one buffer of observations and two cursors: the
    /// traversal's, and one that is reset to each ruled node to read its
    /// children. The kernel's [`tsgu_kernel::Table::verdict`] reads the
    /// buffer without building a placed list, so no node allocates.
    #[must_use]
    pub fn agreement(self) -> Agreement<'tree, G> {
        let mut found = Agreement {
            checked: 0,
            disagreements: Vec::new(),
        };
        let mut observed: Vec<Child> = Vec::new();
        let mut cursor = self.node.walk();
        let mut children = self.node.walk();
        loop {
            let node = cursor.node();
            let table = self
                .grammar
                .kind_of(node)
                .and_then(|kind| self.grammar.table(kind));
            if let Some(table) = table {
                found.checked += 1;
                observed.clear();
                children.reset(node);
                if children.goto_first_child() {
                    loop {
                        observed.push(self.grammar.observe(children.node()));
                        if !children.goto_next_sibling() {
                            break;
                        }
                    }
                }
                match table.verdict(&observed) {
                    // A node of this subtree, so of this tree's language.
                    Verdict::Disagrees => {
                        found.disagreements.push(Self::admitted(node, self.grammar));
                    }
                    Verdict::Clean | Verdict::Flagged => {}
                }
            }
            if cursor.goto_first_child() {
                continue;
            }
            loop {
                if cursor.goto_next_sibling() {
                    break;
                }
                if !cursor.goto_parent() {
                    return found;
                }
            }
        }
    }
}

impl<'tree, G: GeneratedGrammar> AsRawNode<'tree> for LanguageNode<'tree, G> {
    fn raw_node(&self) -> Node<'tree> {
        self.node
    }
}
