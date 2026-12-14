//! Source ownership: a parse made through an admitted grammar, paired with
//! the exact text it parsed.
//!
//! A [`GrammarParser`] owns its native parser, and [`Grammar::admit`] is
//! the only way to make one, so the parser's language is the admitted one
//! and no configuration of a caller's (included ranges, a language of its
//! own) reaches a parse. A [`ParsedSource<G>`] therefore proves that its
//! tree is of `G`'s admitted language, and every [`SourceSlice`] drawn from
//! it carries that grammar's symbol bindings.
//!
//! Incremental reuse goes through consuming transitions that take byte
//! ranges or nothing at all, never Tree-sitter's row-and-column points:
//!
//! ```text
//! ParsedSource --edit(ByteEdit, new) / edit_to(new)--> EditedTree
//! EditedTree   --edit(ByteEdit, newer) / edit_to(newer)--> EditedTree   (any number of times)
//! EditedTree   --reparse(parser)--> ParsedSource
//! ```
//!
//! [`ParsedSource::edit`] checks a caller's [`ByteEdit`] against both
//! texts; [`ParsedSource::edit_to`] derives the edit from the two texts and
//! cannot fail. Both are the verified kernel's ([`tsgu_kernel::check_edit`],
//! [`tsgu_kernel::derive_edit`]), which also computes every point.
//! [`EditedTree::reparse`] is then the only way to parse with an old tree.
//!
//! A [`ParsedSource`] borrows its text, which suits one pass over a file. A
//! [`Document`] is the long-lived form: it owns its text and its tree
//! together, and replacing the text is one consuming step that derives or
//! checks the edit, reparses with the old tree and keeps the new text.
//!
//! ```text
//! GrammarParser --open(String)--> Document
//! Document --replace(String, parser) / replace_with(ByteEdit, String, parser)--> Document
//!                                    (or Unreplaced: the old document, intact, and the text back)
//! ```

use std::fmt;
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use tree_sitter::{InputEdit, Node, ParseOptions, ParseState, Parser, Point, Tree, TreeCursor};
use tsgu_kernel::{ByteEdit, BytePoint, EditError, PlacedEdit, check_edit, derive_edit};

use crate::grammar::{GeneratedGrammar, Grammar, GrammarError, RuleOf, Ruled};
use crate::kinds::{Binder, Bound, FromKind};
use crate::node::LanguageNode;
use crate::walk::{ErrorParent, PlacedWalk, place};

/// A tree of an admitted grammar's language, paired with the exact source
/// its parser read.
///
/// The only constructors are a [`GrammarParser`]'s parses and the reparse
/// of an [`EditedTree`].
#[derive(Debug)]
pub struct ParsedSource<'source, G: GeneratedGrammar> {
    grammar: Grammar<G>,
    tree: Tree,
    source: &'source str,
}

/// The caller's execution policy for one parse.
///
/// Interruption is cooperative: Tree-sitter chooses when it calls the
/// callback, and a small parse may finish without calling it. A caller may
/// check a deadline there, but this API does not promise a hard execution
/// bound.
pub enum ParseControl<'control, Reason> {
    /// Complete the parse without installing an interruption callback.
    RunToCompletion,
    /// Let the callback stop parsing and retain its reason in the outcome.
    ///
    /// A panic in the callback is caught before it reaches Tree-sitter's
    /// native code (unwinding through it would abort the process): the
    /// parse stops, the parser is reset, and the panic resumes once the
    /// parse has returned.
    Interruptible(&'control mut dyn FnMut(&ParseState) -> ControlFlow<Reason>),
}

/// Whether one parse produced a source-associated tree.
#[derive(Debug)]
pub enum ParseOutcome<'source, G: GeneratedGrammar, Reason> {
    /// A completed tree paired with exactly the source parsed in this session.
    Complete(ParsedSource<'source, G>),
    /// The caller stopped the parse. No partial tree is exposed.
    Interrupted(Reason),
    /// The native parser returned no tree. This is not a grammar rejection
    /// or a claim that the source has an error.
    Unavailable,
    /// The edited tree offered for reuse was parsed with another compiled
    /// language than this parser's (another build of the same grammar),
    /// whose trees this parser cannot read. Nothing was parsed.
    ForeignTree,
}

/// A tree whose edits have each been applied and checked against the text
/// before and the text after: the only input a parse can reuse.
#[derive(Debug)]
pub struct EditedTree<'source, G: GeneratedGrammar> {
    grammar: Grammar<G>,
    tree: Tree,
    source: &'source str,
}

/// A parser of grammar `G`'s admitted language.
///
/// It owns its native parser, which [`Grammar::admit`] made and gave that
/// language and nothing else: no caller's included ranges or other
/// configuration can be in effect, because no caller ever holds the native
/// parser. The cooperative [`ParseControl`] is the one execution policy.
pub struct GrammarParser<G: GeneratedGrammar> {
    parser: Parser,
    grammar: Grammar<G>,
}

impl<G: GeneratedGrammar> fmt::Debug for GrammarParser<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GrammarParser")
            .field("grammar", &self.grammar)
            .finish_non_exhaustive()
    }
}

/// Why an interruptible parse stopped early.
enum Stop<Reason> {
    /// The callback returned its reason.
    Interrupted(Reason),
    /// The callback panicked; the payload resumes after the parse.
    Panicked(Box<dyn std::any::Any + Send + 'static>),
}

impl<G: GeneratedGrammar> GrammarParser<G> {
    /// A native parser already given `grammar`'s admitted language.
    pub(crate) const fn new(parser: Parser, grammar: Grammar<G>) -> Self {
        Self { parser, grammar }
    }

    /// The grammar this parser parses with.
    #[must_use]
    pub const fn grammar(&self) -> &Grammar<G> {
        &self.grammar
    }

    /// Another parser of the same admission, for a caller that parses on
    /// several threads: it shares this parser's [`Grammar`] (the kind
    /// bindings are not computed again), so trees of either parser are
    /// read by the same bindings and either can reparse the other's.
    ///
    /// # Errors
    ///
    /// [`GrammarError::Incompatible`] when the native parser will not take
    /// the language. This asks the question admission already answered
    /// for the same compiled language, so the refusal is not expected.
    /// Tree-sitter offers no way to copy a configured parser, and its
    /// `set_language` is fallible on every call, so no type can carry
    /// admission's answer to a second native parser; the refusal is
    /// reported rather than assumed away.
    pub fn another(&self) -> Result<Self, GrammarError> {
        let language = self.grammar.language();
        let mut parser = Parser::new();
        parser
            .set_language(language)
            .map_err(|_| GrammarError::Incompatible {
                abi: language.abi_version(),
            })?;
        Ok(Self::new(parser, self.grammar.clone()))
    }

    /// Parse `text` into a [`Document`], which owns it.
    ///
    /// # Errors
    ///
    /// [`Unopened`], giving the text back, when the native parser returns
    /// no tree.
    pub fn open(&mut self, text: String) -> Result<Document<G>, Unopened> {
        let tree = match self.run::<std::convert::Infallible>(
            &text,
            None,
            ParseControl::RunToCompletion,
        ) {
            ParseOutcome::Complete(ParsedSource { tree, .. }) => Some(tree),
            ParseOutcome::Interrupted(never) => match never {},
            ParseOutcome::Unavailable | ParseOutcome::ForeignTree => None,
        };
        match tree {
            Some(tree) => Ok(Document {
                grammar: self.grammar.clone(),
                tree,
                text,
            }),
            None => Err(Unopened { text }),
        }
    }

    /// Parse `source` to completion. `None` when the native parser returns
    /// no tree.
    pub fn parse<'source>(&mut self, source: &'source str) -> Option<ParsedSource<'source, G>> {
        complete(self.parse_with_control(source, ParseControl::RunToCompletion))
    }

    /// Parse `source` under an explicit execution policy.
    ///
    /// Interruption retains the caller's reason and resets the parser
    /// before returning, so its next use cannot resume a different
    /// document. Only completion constructs a source association; ERROR
    /// and MISSING nodes in a completed tree remain readable.
    pub fn parse_with_control<'source, Reason>(
        &mut self,
        source: &'source str,
        control: ParseControl<'_, Reason>,
    ) -> ParseOutcome<'source, G, Reason> {
        self.run(source, None, control)
    }

    fn run<'source, Reason>(
        &mut self,
        source: &'source str,
        old_tree: Option<&Tree>,
        control: ParseControl<'_, Reason>,
    ) -> ParseOutcome<'source, G, Reason> {
        // What the callback asked for: keep going, stop with its reason, or
        // stop because it panicked (the payload resumes after the parse).
        let mut stop: Option<Stop<Reason>> = None;
        let tree = match control {
            ParseControl::RunToCompletion => self.parser.parse(source, old_tree),
            ParseControl::Interruptible(check) => {
                let mut progress =
                    |state: &ParseState| match catch_unwind(AssertUnwindSafe(|| check(state))) {
                        Ok(ControlFlow::Continue(())) => ControlFlow::Continue(()),
                        Ok(ControlFlow::Break(reason)) => {
                            stop = Some(Stop::Interrupted(reason));
                            ControlFlow::Break(())
                        }
                        Err(payload) => {
                            stop = Some(Stop::Panicked(payload));
                            ControlFlow::Break(())
                        }
                    };
                self.parser.parse_with_options(
                    &mut |offset, _| source.as_bytes().get(offset..).unwrap_or_default(),
                    old_tree,
                    Some(ParseOptions::new().progress_callback(&mut progress)),
                )
            }
        };
        match (tree, stop) {
            (_, Some(Stop::Panicked(payload))) => {
                self.parser.reset();
                resume_unwind(payload)
            }
            (_, Some(Stop::Interrupted(reason))) => {
                self.parser.reset();
                ParseOutcome::Interrupted(reason)
            }
            (Some(tree), None) => ParseOutcome::Complete(ParsedSource {
                grammar: self.grammar.clone(),
                tree,
                source,
            }),
            (None, None) => {
                self.parser.reset();
                ParseOutcome::Unavailable
            }
        }
    }
}

/// The completed parse of a run that cannot be interrupted.
fn complete<G: GeneratedGrammar>(
    outcome: ParseOutcome<'_, G, std::convert::Infallible>,
) -> Option<ParsedSource<'_, G>> {
    match outcome {
        ParseOutcome::Complete(parsed) => Some(parsed),
        ParseOutcome::Interrupted(never) => match never {},
        ParseOutcome::Unavailable | ParseOutcome::ForeignTree => None,
    }
}

/// The Tree-sitter edit of an edit the kernel checked or derived. The only
/// place an `InputEdit` is built, and it copies the kernel's numbers.
const fn input_edit(edit: PlacedEdit) -> InputEdit {
    const fn point(point: BytePoint) -> Point {
        Point::new(point.row, point.column)
    }
    let range = edit.range();
    InputEdit {
        start_byte: range.start,
        old_end_byte: range.old_end,
        new_end_byte: range.new_end,
        start_position: point(edit.start()),
        old_end_position: point(edit.old_end()),
        new_end_position: point(edit.new_end()),
    }
}

/// Apply to `tree`, which is of text `old`, the edit `claim` says turns
/// `old` into `new`.
fn apply_claimed(tree: &mut Tree, old: &str, new: &str, claim: ByteEdit) -> Result<(), EditError> {
    let edit = check_edit(old.as_bytes(), new.as_bytes(), claim)?;
    tree.edit(&input_edit(edit));
    Ok(())
}

/// Apply to `tree`, which is of text `old`, the edit between `old` and
/// `new`.
fn apply_derived(tree: &mut Tree, old: &str, new: &str) {
    tree.edit(&input_edit(derive_edit(old.as_bytes(), new.as_bytes())));
}

impl<'source, G: GeneratedGrammar> ParsedSource<'source, G> {
    /// The exact input the parser read.
    #[must_use]
    pub const fn source(&self) -> &'source str {
        self.source
    }

    /// The grammar whose language parsed this tree.
    #[must_use]
    pub const fn grammar(&self) -> &Grammar<G> {
        &self.grammar
    }

    /// Root of this parse, as a node of the grammar's language: the parse
    /// went through the grammar, so no check is needed. Its lifetime
    /// prevents an edit while nodes are borrowed.
    #[must_use]
    pub fn root_node(&self) -> LanguageNode<'_, G> {
        LanguageNode::admitted(self.tree.root_node(), &self.grammar)
    }

    /// The root, bound to its source.
    ///
    /// # Errors
    ///
    /// Rejects an unreadable root source range.
    pub fn root(&self) -> Result<SourceSlice<'_, 'source, G>, SourceBindingError> {
        SourceSlice::from_canonical(self.tree.root_node(), self.source, &self.grammar)
    }

    /// Apply a claimed edit to the tree and pair it with `new_source`, for
    /// an incremental reparse. The claim is checked against both sources:
    /// its offsets are ordered and in bounds, it turns the old length into
    /// the new one, and the bytes it leaves alone are equal in both. Its
    /// row and column points are computed from the texts.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the claim does not relate the two sources. The
    /// old parse is consumed either way: a caller that is refused parses
    /// the new source afresh.
    pub fn edit(self, claim: ByteEdit, new_source: &str) -> Result<EditedTree<'_, G>, EditError> {
        self.unedited().edit(claim, new_source)
    }

    /// Edit the tree to `new_source`, for an incremental reparse, with the
    /// edit derived from the two texts: everything between their longest
    /// common prefix and suffix. For a caller that holds only the old and
    /// the new text. It cannot fail, because nothing is claimed.
    #[must_use]
    pub fn edit_to(self, new_source: &str) -> EditedTree<'_, G> {
        self.unedited().edit_to(new_source)
    }

    /// This parse as the start of a chain of edits: no edit applied yet.
    fn unedited(self) -> EditedTree<'source, G> {
        let Self {
            grammar,
            tree,
            source,
        } = self;
        EditedTree {
            grammar,
            tree,
            source,
        }
    }
}

impl<'source, G: GeneratedGrammar> EditedTree<'source, G> {
    /// The newest source: the text the next edit starts from, and the one
    /// a reparse reads.
    #[must_use]
    pub const fn source(&self) -> &'source str {
        self.source
    }

    /// Apply a further claimed edit, from the newest source to
    /// `newer_source`, checked against those two texts.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the claim does not relate the two sources. The
    /// edited tree is consumed either way.
    pub fn edit(self, claim: ByteEdit, newer_source: &str) -> Result<EditedTree<'_, G>, EditError> {
        let Self {
            grammar,
            mut tree,
            source,
        } = self;
        apply_claimed(&mut tree, source, newer_source, claim)?;
        Ok(EditedTree {
            grammar,
            tree,
            source: newer_source,
        })
    }

    /// Apply the edit between the newest source and `newer_source`,
    /// derived from the two texts.
    #[must_use]
    pub fn edit_to(self, newer_source: &str) -> EditedTree<'_, G> {
        let Self {
            grammar,
            mut tree,
            source,
        } = self;
        apply_derived(&mut tree, source, newer_source);
        EditedTree {
            grammar,
            tree,
            source: newer_source,
        }
    }

    /// Reparse the newest source, reusing the edited tree, to completion.
    /// `None` as [`ParseOutcome::Unavailable`] and
    /// [`ParseOutcome::ForeignTree`] describe.
    #[must_use]
    pub fn reparse(self, parser: &mut GrammarParser<G>) -> Option<ParsedSource<'source, G>> {
        complete(self.reparse_with_control(parser, ParseControl::RunToCompletion))
    }

    /// Reparse the newest source, reusing the edited tree, under an
    /// explicit execution policy. An interrupted or unavailable reparse
    /// consumes the edited tree; the caller parses afresh.
    ///
    /// A tree is reused only by a parser of the compiled language that
    /// parsed it. Two admissions of grammar `G` may be of two builds of the
    /// grammar; a tree of the other build is
    /// [`ParseOutcome::ForeignTree`].
    pub fn reparse_with_control<Reason>(
        self,
        parser: &mut GrammarParser<G>,
        control: ParseControl<'_, Reason>,
    ) -> ParseOutcome<'source, G, Reason> {
        if parser.grammar.language() == self.grammar.language() {
            parser.run(self.source, Some(&self.tree), control)
        } else {
            ParseOutcome::ForeignTree
        }
    }
}

/// A text and its tree, owned together: the long-lived form of a parse.
///
/// An editor's document keeps its text across many edits, and between an
/// edit and the reparse somebody must own both the old tree and the new
/// text. A [`ParsedSource`] borrows its text, so holding one beside the
/// text it borrows would need a self-referential value. A `Document` owns
/// a `String` and the tree parsed from exactly that string. Its fields are
/// private and nothing sets one without the other: [`GrammarParser::open`]
/// makes it from a parse of its text, and [`Document::replace`] and
/// [`Document::replace_with`] make the next one from a reparse of the new
/// text, so a document's tree is never paired with any text but its own.
///
/// The text is a `String` because that is what a caller assembling or
/// editing text already holds: it is moved in, never copied, and
/// [`Document::into_text`] moves it back out.
pub struct Document<G: GeneratedGrammar> {
    grammar: Grammar<G>,
    tree: Tree,
    text: String,
}

impl<G: GeneratedGrammar> fmt::Debug for Document<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Document")
            .field("grammar", &self.grammar)
            .field("text", &self.text)
            .finish_non_exhaustive()
    }
}

/// A text that could not be opened: the native parser returned no tree.
#[derive(Debug)]
pub struct Unopened {
    /// The text, given back.
    pub text: String,
}

impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the native parser returned no tree for the text")
    }
}

impl std::error::Error for Unopened {}

/// Why a document's text was not replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceRefusal {
    /// The claimed edit does not relate the document's text to the new
    /// one ([`Document::replace_with`] only).
    Edit(EditError),
    /// The native parser returned no tree.
    Unavailable,
    /// The parser is of another compiled language than the document's
    /// tree (another build of the grammar).
    ForeignParser,
}

/// A replacement that did not happen. Nothing is lost: the document is as
/// it was, and the new text comes back with the reason.
pub struct Unreplaced<G: GeneratedGrammar> {
    /// The document, unchanged and usable.
    pub document: Document<G>,
    /// The text that was offered.
    pub text: String,
    /// Why it was not taken.
    pub reason: ReplaceRefusal,
}

impl<G: GeneratedGrammar> fmt::Debug for Unreplaced<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Unreplaced")
            .field("document", &self.document)
            .field("text", &self.text)
            .field("reason", &self.reason)
            .finish()
    }
}

impl<G: GeneratedGrammar> fmt::Display for Unreplaced<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.reason {
            ReplaceRefusal::Edit(error) => write!(
                formatter,
                "the claimed edit does not relate the two texts: {error:?}"
            ),
            ReplaceRefusal::Unavailable => {
                formatter.write_str("the native parser returned no tree for the new text")
            }
            ReplaceRefusal::ForeignParser => {
                formatter.write_str("the parser is of another compiled language than the document")
            }
        }
    }
}

impl<G: GeneratedGrammar> std::error::Error for Unreplaced<G> {}

impl<G: GeneratedGrammar> Document<G> {
    /// The document's text: exactly what its tree was parsed from.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The grammar whose language parsed this document.
    #[must_use]
    pub const fn grammar(&self) -> &Grammar<G> {
        &self.grammar
    }

    /// The root, bound to the document's text. The slice borrows the
    /// document, so the document cannot be replaced while slices of it are
    /// in use.
    ///
    /// # Errors
    ///
    /// Rejects an unreadable root source range.
    pub fn root(&self) -> Result<SourceSlice<'_, '_, G>, SourceBindingError> {
        SourceSlice::from_canonical(self.tree.root_node(), &self.text, &self.grammar)
    }

    /// The root, as a node of the grammar's language.
    #[must_use]
    pub fn root_node(&self) -> LanguageNode<'_, G> {
        LanguageNode::admitted(self.tree.root_node(), &self.grammar)
    }

    /// Give up the tree and take the text back.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }

    /// Replace the text with `text`, reparsing with the old tree. The edit
    /// between the two texts is derived by the verified kernel
    /// ([`tsgu_kernel::derive_edit`]), so nothing is claimed and nothing
    /// about the edit can be wrong.
    ///
    /// # Errors
    ///
    /// [`Unreplaced`], holding this document unchanged and `text`, when the
    /// native parser returns no tree or `parser` is of another compiled
    /// language.
    pub fn replace(
        self,
        text: String,
        parser: &mut GrammarParser<G>,
    ) -> Result<Self, Unreplaced<G>> {
        // The old tree is edited as a copy (a reference-counted handle), so
        // a refusal leaves this document exactly as it was.
        let mut edited = self.tree.clone();
        apply_derived(&mut edited, &self.text, &text);
        self.reparsed(&edited, text, parser)
    }

    /// As [`Self::replace`], for a caller that knows the edit: `claim` is
    /// checked against both texts by the verified kernel
    /// ([`tsgu_kernel::check_edit`]) before anything is reparsed.
    ///
    /// # Errors
    ///
    /// [`Unreplaced`], holding this document unchanged and `text`, when the
    /// claim does not relate the two texts, the native parser returns no
    /// tree, or `parser` is of another compiled language.
    pub fn replace_with(
        self,
        claim: ByteEdit,
        text: String,
        parser: &mut GrammarParser<G>,
    ) -> Result<Self, Unreplaced<G>> {
        let mut edited = self.tree.clone();
        match apply_claimed(&mut edited, &self.text, &text, claim) {
            Ok(()) => self.reparsed(&edited, text, parser),
            Err(error) => Err(Unreplaced {
                document: self,
                text,
                reason: ReplaceRefusal::Edit(error),
            }),
        }
    }

    /// The document of `text`, parsed by `parser` reusing `edited`, which
    /// is this document's tree with the edit to `text` applied.
    fn reparsed(
        self,
        edited: &Tree,
        text: String,
        parser: &mut GrammarParser<G>,
    ) -> Result<Self, Unreplaced<G>> {
        if parser.grammar.language() != self.grammar.language() {
            return Err(Unreplaced {
                document: self,
                text,
                reason: ReplaceRefusal::ForeignParser,
            });
        }
        let tree = match parser.run::<std::convert::Infallible>(
            &text,
            Some(edited),
            ParseControl::RunToCompletion,
        ) {
            ParseOutcome::Complete(ParsedSource { tree, .. }) => Some(tree),
            ParseOutcome::Interrupted(never) => match never {},
            ParseOutcome::Unavailable | ParseOutcome::ForeignTree => None,
        };
        match tree {
            Some(tree) => Ok(Self {
                grammar: self.grammar,
                tree,
                text,
            }),
            None => Err(Unreplaced {
                document: self,
                text,
                reason: ReplaceRefusal::Unavailable,
            }),
        }
    }
}

/// A node of a parse made through an admitted grammar, with its checked
/// UTF-8 source slice and the grammar's bindings.
pub struct SourceSlice<'tree, 'source, G: GeneratedGrammar> {
    node: Node<'tree>,
    source: &'source str,
    text: &'source str,
    grammar: &'tree Grammar<G>,
}

impl<G: GeneratedGrammar> Clone for SourceSlice<'_, '_, G> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<G: GeneratedGrammar> Copy for SourceSlice<'_, '_, G> {}

impl<G: GeneratedGrammar> fmt::Debug for SourceSlice<'_, '_, G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SourceSlice")
            .field("node", &self.node)
            .field("text", &self.text)
            .finish_non_exhaustive()
    }
}

impl<'tree, 'source, G: GeneratedGrammar> SourceSlice<'tree, 'source, G> {
    /// Bind a node obtained from the owner or its canonical cursor.
    fn from_canonical(
        node: Node<'tree>,
        source: &'source str,
        grammar: &'tree Grammar<G>,
    ) -> Result<Self, SourceBindingError> {
        let text = source
            .get(node.byte_range())
            .ok_or(SourceBindingError::InvalidRange)?;
        Ok(Self {
            node,
            source,
            text,
            grammar,
        })
    }

    /// The native node.
    pub(crate) const fn raw(self) -> Node<'tree> {
        self.node
    }

    /// The admitted grammar whose parse this slice belongs to.
    #[must_use]
    pub const fn grammar(self) -> &'tree Grammar<G> {
        self.grammar
    }

    /// This slice as a native ERROR, the only input a recovered view reads.
    /// `None` for any other node.
    #[must_use]
    pub fn error(self) -> Option<ErrorSource<'tree, 'source, G>> {
        self.node.is_error().then_some(ErrorSource(self))
    }

    /// Preorder traversal including this node and all its descendants,
    /// ERROR and MISSING ones included. The private cursor cannot be reset
    /// to a foreign tree or leave this root.
    #[must_use]
    pub fn descendants(self) -> SourceDescendants<'tree, 'source, G> {
        SourceDescendants {
            cursor: self.node.walk(),
            source: self.source,
            grammar: self.grammar,
            state: SourceTraversalState::Ready,
        }
    }

    /// This node without its source: a node of the grammar's language.
    #[must_use]
    pub const fn language_node(self) -> LanguageNode<'tree, G> {
        LanguageNode::admitted(self.node, self.grammar)
    }

    /// Classify this node as kind `K`, by its kind number, without losing
    /// its source: a concrete kind gives a [`crate::SourceBound`] holding
    /// this slice, a supertype its enum of them. `None` when the node is
    /// not of `K`'s kind; that does not discard the slice or certify
    /// syntax validity.
    #[must_use]
    pub fn typed<K: FromKind<'tree, G>>(self) -> Option<K::In<Bound<'source>>> {
        let kind = self.grammar.kind_of(self.node)?;
        K::from_kind(&Binder::<G, Bound<'source>>::new(kind, self))
    }

    /// Descend while retaining the source, ERROR and MISSING children
    /// included. Tree-sitter resets the supplied cursor to this canonical
    /// parent, so a cursor from another tree cannot introduce foreign
    /// children. A bad range is an error item, never silently omitted.
    pub fn children<'cursor>(
        &'cursor self,
        cursor: &'cursor mut TreeCursor<'tree>,
    ) -> impl ExactSizeIterator<Item = Result<Self, SourceBindingError>> + 'cursor
    where
        'tree: 'cursor,
        'source: 'cursor,
    {
        self.node
            .children(cursor)
            .map(move |node| Self::from_canonical(node, self.source, self.grammar))
    }

    /// Text at this node's range.
    #[must_use]
    pub const fn text(self) -> &'source str {
        self.text
    }

    /// The complete input, for source-coordinate diagnostics.
    #[must_use]
    pub const fn source(self) -> &'source str {
        self.source
    }
}

impl<'tree, G: GeneratedGrammar> crate::kinds::AsRawNode<'tree> for SourceSlice<'tree, '_, G> {
    fn raw_node(&self) -> Node<'tree> {
        self.node
    }
}

/// A source slice whose node is a native ERROR: the only input of a
/// recovered view. Made only by [`SourceSlice::error`].
pub struct ErrorSource<'tree, 'source, G: GeneratedGrammar>(SourceSlice<'tree, 'source, G>);

impl<G: GeneratedGrammar> Clone for ErrorSource<'_, '_, G> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<G: GeneratedGrammar> Copy for ErrorSource<'_, '_, G> {}

impl<G: GeneratedGrammar> fmt::Debug for ErrorSource<'_, '_, G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("ErrorSource").field(&self.0).finish()
    }
}

impl<'tree, 'source, G: GeneratedGrammar> ErrorSource<'tree, 'source, G> {
    /// The native ERROR node.
    #[must_use]
    pub const fn raw_node(self) -> Node<'tree> {
        self.0.node
    }

    /// The ERROR's node, checked text, and input.
    #[must_use]
    pub const fn source_slice(self) -> SourceSlice<'tree, 'source, G> {
        self.0
    }

    /// Read the ERROR's children in the positions of the grammar's rule
    /// for kind number `KIND`, through the bindings of the grammar that
    /// parsed it. The walk's verdict is [`crate::Recovered`]: the parent
    /// stays an ERROR.
    ///
    /// # Errors
    ///
    /// [`SourceBindingError`] when the parser reports a child range that
    /// is not a UTF-8 slice of the source.
    pub fn recover<const KIND: usize>(
        self,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<
        PlacedWalk<SourceSlice<'tree, 'source, G>, ErrorParent<RuleOf<G, KIND>>>,
        SourceBindingError,
    >
    where
        G: Ruled<KIND>,
    {
        place(self.0, &RuleOf::<G, KIND>::TABLE, cursor).map(PlacedWalk::of_error)
    }
}

/// A cursor-backed, source-bound preorder walk, including its starting
/// node. An unreadable range is an error item, never a skipped node.
pub struct SourceDescendants<'tree, 'source, G: GeneratedGrammar> {
    cursor: TreeCursor<'tree>,
    source: &'source str,
    grammar: &'tree Grammar<G>,
    state: SourceTraversalState,
}

/// Where a preorder walk stands.
enum SourceTraversalState {
    /// The starting node is next.
    Ready,
    /// The cursor's node was yielded; move before yielding again.
    Advance,
    /// Every node was yielded.
    Exhausted,
}

impl<'tree, 'source, G: GeneratedGrammar> Iterator for SourceDescendants<'tree, 'source, G> {
    type Item = Result<SourceSlice<'tree, 'source, G>, SourceBindingError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.state {
            SourceTraversalState::Exhausted => return None,
            SourceTraversalState::Ready => self.state = SourceTraversalState::Advance,
            SourceTraversalState::Advance => {
                if !self.cursor.goto_first_child() {
                    while !self.cursor.goto_next_sibling() {
                        if !self.cursor.goto_parent() {
                            self.state = SourceTraversalState::Exhausted;
                            return None;
                        }
                    }
                }
            }
        }
        Some(SourceSlice::from_canonical(
            self.cursor.node(),
            self.source,
            self.grammar,
        ))
    }
}

impl<G: GeneratedGrammar> std::iter::FusedIterator for SourceDescendants<'_, '_, G> {}

/// The parser returned a range that cannot be read as UTF-8 in its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceBindingError {
    /// A byte offset is out of bounds or falls inside a code point.
    InvalidRange,
}

impl fmt::Display for SourceBindingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("node range is not a UTF-8 source slice")
    }
}

impl std::error::Error for SourceBindingError {}
