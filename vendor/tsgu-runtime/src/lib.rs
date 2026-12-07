//! The grammar-independent runtime of the typed views that TSGU generates.
//!
//! A generated views module describes ONE grammar and nothing else: its
//! catalogue of visible kinds, one table per admitted rule (as constant
//! data), an implementation of [`GeneratedGrammar`], one view module per
//! rule and an alias per concrete kind. Everything that is the same for
//! every grammar lives here, written once:
//!
//! - [`Grammar`]: a compiled [`tree_sitter::Language`] admitted against a
//!   generated catalogue, with every symbol bound to its kind number.
//!   Admission also returns the grammar's parser, the one that took the
//!   language.
//! - Rules ([`Ruled`], [`RuleOf`]): a rule is a kind number with a table,
//!   and [`RuleOf::TABLE`] is the verified kernel's check of that table
//!   ([`tsgu_kernel`]), evaluated as a constant when the generated module
//!   is compiled.
//! - The walk ([`KindNode::walk`], [`SourceBound::walk`]) and its result,
//!   [`PlacedWalk`], whose origin parameter says whether the walked parent
//!   was a node of the rule ([`RuleParent`]) or a native ERROR read in the
//!   rule's positions ([`ErrorParent`]). The two origins have different
//!   verdict types, so a projection over an ERROR can never report itself
//!   clean.
//! - Source ownership ([`GrammarParser`], [`ParsedSource`], [`SourceSlice`],
//!   [`SourceBound`]): a parse made through an admitted grammar's own
//!   parser, so every slice carries the proof of its language, and kinds
//!   are classified by kind number through that grammar's symbol bindings,
//!   never by name. A raw node is admitted once, as a [`LanguageNode`].
//! - Edits ([`ByteEdit`], [`EditedTree`]): byte ranges checked, or derived
//!   from the two texts, by the verified kernel, which computes every
//!   row-and-column point; edits chain before one reparse.
//! - The projector ([`scope`]) every view reads its children through.
//!
//! # How the pieces connect
//!
//! ```text
//! Language --Grammar::admit--> Result<(Grammar<G>, GrammarParser<G>), GrammarError>
//!   GrammarParser --another--> Result<GrammarParser<G>, GrammarError>   (the same admission)
//!   GrammarParser --open(String)--> Result<Document<G>, Unopened>
//!   Document --replace | replace_with--> Result<Document<G>, Unreplaced<G>>   (owns its text and tree)
//!   GrammarParser --parse--> Option<ParsedSource<G>>
//!   ParsedSource --root--> Result<SourceSlice<G>, SourceBindingError>
//!   ParsedSource --root_node--> LanguageNode<G>
//!   Node --Grammar::node--> Result<LanguageNode<G>, ForeignLanguage>   (the one check of a raw node's language)
//!   SourceSlice  --typed::<K>--> Option<K::In<Bound>>   (a SourceBound, or a supertype enum of them)
//!   LanguageNode --typed::<K>--> Option<K::In<Raw>>     (the kind wrapper itself)
//!   KindNode<G, KIND>              --walk--> PlacedWalk<LanguageNode, RuleParent<RuleOf<G, KIND>>>
//!   SourceBound<KindNode<G, KIND>> --walk--> Result<PlacedWalk<SourceSlice, RuleParent<RuleOf<G, KIND>>>, SourceBindingError>
//!   SourceSlice --error--> Option<ErrorSource<G>> --recover::<KIND>--> Result<PlacedWalk<_, ErrorParent<RuleOf<G, KIND>>>, SourceBindingError>
//!   LanguageNode --agreement--> Agreement<G>            (the clean-tree check)
//!   ParsedSource --edit | edit_to--> EditedTree<G> --edit | edit_to-->* EditedTree<G> --reparse--> Option<ParsedSource<G>>
//! ```
//!
//! Each arrow is the only way to make the value on its right, so a value of
//! a type is evidence of every check on the path to it.
//!
//! # Distribution
//!
//! Nothing is published before 2027. A consumer vendors this crate and
//! `tsgu-kernel` with `tree-sitter-grammar-utils vendor-runtime` (the
//! committed bytes plus a stamp listing each file's git blob id) and depends
//! on this one by path; publication later changes the dependency lines, not
//! the API. Two things tie a generated module to this crate:
//!
//! - it asserts [`CONTRACT`] at compile time, so a module and a runtime
//!   whose names and signatures were not made for each other do not build;
//! - it records the commit of the generator that wrote it
//!   (`PRODUCER_REVISION`), and `vendor-runtime --verify --module` requires
//!   the vendored copies of this crate and the kernel to be of that same
//!   commit, which also covers a change of behaviour the contract number
//!   does not move for.
//!
//! A generated module re-exports this crate whole, so its consumer names
//! the module and never this crate.

mod grammar;
mod kinds;
mod node;
pub mod scope;
mod source;
mod walk;

pub use grammar::{
    Agreement, ForeignLanguage, GeneratedGrammar, Grammar, GrammarError, Kind, RuleData, RuleEntry,
    RuleOf, Ruled, arc,
};
pub use kinds::{
    AsRawNode, Binder, Bound, ConcreteKind, Family, FromKind, KindNode, Raw, SourceBound,
};
pub use node::LanguageNode;
pub use source::{
    Document, EditedTree, ErrorSource, GrammarParser, ParseControl, ParseOutcome, ParsedSource,
    ReplaceRefusal, SourceBindingError, SourceDescendants, SourceSlice, Unopened, Unreplaced,
};
pub use walk::{ErrorParent, PlacedWalk, Recovered, RuleParent};

/// The verified kernel's types that a generated module and a consumer name:
/// the numbers of a rule's table, what a walk reports of each child, and
/// the byte range of an edit.
pub use tsgu_kernel::{
    Arc, ByteEdit, EditError, KindId, Lexical, Placement, Pos, Recovery, RepeatId, Row, Verdict,
};

/// The version of the surface a generated views module is written against:
/// the names and signatures of this crate that generated code uses.
///
/// The generator writes the number it was built for into every module it
/// emits, as a constant assertion against this one, so a module compiled
/// against a runtime of another contract fails to build with a message
/// saying so. It changes whenever generated code would have to, and only
/// then: a change of behaviour behind an unchanged signature is caught by
/// the producer revision instead (see the crate notes).
pub const CONTRACT: u32 = 7;

/// What may cross threads, held by the compiler: an implementation below
/// exists only if its type meets the trait's bounds, for every grammar.
///
/// - [`Grammar`] is `Send + Sync`: one admission is shared by every thread.
/// - [`GrammarParser`] is `Send`: one per thread, moved in
///   ([`GrammarParser::another`]). It is not shared: parsing takes it by
///   `&mut`.
/// - [`Document`] and [`ParsedSource`] are `Send + Sync`: a parsed text can
///   be moved to, or read from, another thread.
///
/// Slices, nodes and views borrow a document or a parse and follow it.
mod threading {
    use crate::{Document, GeneratedGrammar, Grammar, GrammarParser, ParsedSource};

    #[expect(
        dead_code,
        reason = "never called: it exists so that its implementations are type-checked"
    )]
    trait Moved: Send {}
    #[expect(
        dead_code,
        reason = "never called: it exists so that its implementations are type-checked"
    )]
    trait Shared: Send + Sync {}

    impl<G: GeneratedGrammar> Shared for Grammar<G> {}
    impl<G: GeneratedGrammar> Moved for GrammarParser<G> {}
    impl<G: GeneratedGrammar> Shared for Document<G> {}
    impl<G: GeneratedGrammar> Shared for ParsedSource<'_, G> {}
}
