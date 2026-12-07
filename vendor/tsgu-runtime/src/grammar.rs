//! A generated grammar, and its admission against a compiled language.
//!
//! A generated module states its grammar as data: the sorted catalogue of
//! visible kinds (a kind's index is its kind number), and one table per
//! admitted rule.
//!
//! - **Tables are checked where they are written.** A rule is a kind number
//!   with a table: the module implements [`Ruled<KIND>`] for its grammar
//!   marker, and [`RuleOf::TABLE`] is the verified kernel's
//!   [`Table::new`] evaluated on that data as a constant. A table the
//!   kernel refuses is therefore an error of the module's own compilation,
//!   and a rule's walk reads its table as a constant: there is nothing to
//!   look up, so nothing can be missing.
//! - **Kinds are bound once per language.** [`Grammar::admit`] compares a
//!   compiled language's visible kinds with the catalogue and binds every
//!   symbol of the language to its kind number. Every later question about
//!   a node's kind is a lookup of its symbol in those bindings: never a
//!   comparison of kind names, which two grammars may share.
//!
//! ```text
//! impl Ruled<5> for Generated { DATA }  --RuleOf::<Generated, 5>::TABLE (const: Table::new)-->  &'static Table<'static>
//! Language --Grammar::admit--> (Grammar<G>, GrammarParser<G>)
//! ```

use std::convert::Infallible;
use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc as Shared;

use tree_sitter::{Language, Node, Parser};
use tsgu_kernel::{Arc, Child, KindId, Marks, Pos, RepeatId, Row, Table, TableError};

use crate::node::LanguageNode;
use crate::source::GrammarParser;

/// A node kind as Tree-sitter reports it: its name, and whether it is
/// named. Ordered by name, then unnamed before named, which is the order
/// of a generated catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Kind {
    /// The name `Node::kind` reports.
    pub name: &'static str,
    /// Whether `Node::is_named` holds.
    pub named: bool,
}

impl Kind {
    /// A named kind.
    #[must_use]
    pub const fn named(name: &'static str) -> Self {
        Self { name, named: true }
    }

    /// An anonymous kind: a literal token or an anonymous alias.
    #[must_use]
    pub const fn anonymous(name: &'static str) -> Self {
        Self { name, named: false }
    }
}

/// One transition of a rule's table, as a generated module writes it.
///
/// A child of kind number `kind` fills position `target`, beginning a new
/// iteration of the repeat `opens` if any. The three numbers are the
/// kernel's own types, so a position can never be written where a kind
/// number or a repeat belongs.
#[must_use]
pub const fn arc(kind: KindId, target: Pos, opens: Option<RepeatId>) -> Arc {
    Arc {
        kind,
        target,
        opens,
    }
}

/// One rule's table, as generated data.
///
/// The transitions from the start state, whether the empty child list is a
/// sentence, and one kernel [`Row`] per position. Nothing reads it
/// unchecked: its only reader is [`RuleOf::TABLE`].
#[derive(Clone, Copy, Debug)]
pub struct RuleData {
    /// The transitions from the start state, ordered by kind number.
    pub start: &'static [Arc],
    /// Whether the empty child list is a sentence of the rule.
    pub start_accepting: bool,
    /// One row per position.
    pub rows: &'static [Row<'static>],
}

/// The kind number of a kind given as `(name, named)`: its index in the
/// sorted catalogue.
fn catalogue_number<G: GeneratedGrammar>((name, named): (&str, bool)) -> Option<KindId> {
    G::CATALOGUE
        .binary_search_by(|kind| (kind.name, kind.named).cmp(&(name, named)))
        .ok()
        .map(KindId)
}

/// What a generated module states about its grammar. Implemented by the
/// module's grammar marker type (an uninhabited enum) and by nothing else.
pub trait GeneratedGrammar: Sized + 'static {
    /// Every visible kind of the generating grammar, sorted; a kind's index
    /// is its kind number.
    const CATALOGUE: &'static [Kind];

    /// Every rule that has a view, each as [`RuleEntry::of`] its kind
    /// number: what the clean-tree check walks. A rule's own walk does not
    /// read this list (its table is a constant of its type), so a rule
    /// missing here is only unchecked by [`LanguageNode::agreement`].
    const RULES: &'static [RuleEntry];
}

/// The grammar `Self` has a rule for the nodes of kind number `KIND`.
///
/// A generated module implements this for its grammar marker, once per
/// admitted rule; it is the one statement of that rule's table. Only the
/// crate that declares the marker can: no other crate may implement a
/// trait of this crate for a type of that one. Everything typed by a rule
/// asks for it, so a walk, a view or a recovery of a kind the grammar has
/// no rule for does not compile.
pub trait Ruled<const KIND: usize>: GeneratedGrammar {
    /// The rule's table, as data.
    const DATA: RuleData;
}

/// The rule of grammar `G` for nodes of kind number `KIND`, as a type.
///
/// A walk of such a node is typed by it, so a walk of one rule can never be
/// read as a view of another. A type only: no value of it exists.
pub struct RuleOf<G, const KIND: usize>(PhantomData<fn() -> G>, Infallible);

impl<G, const KIND: usize> fmt::Debug for RuleOf<G, KIND> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "RuleOf<{KIND}>")
    }
}

impl<G: Ruled<KIND>, const KIND: usize> RuleOf<G, KIND> {
    /// The rule's table, checked by the verified kernel.
    ///
    /// A constant: [`Table::new`] runs when code that uses this rule is
    /// compiled, on the data its grammar states. If the kernel refuses the
    /// data (a state's transitions not strictly ordered by kind, which
    /// includes two on one kind, or a transition to a position the rule
    /// lacks), or the kind number is outside the grammar's catalogue, that
    /// compilation fails. A constant of a generic type is evaluated where
    /// it is used; a generated module uses every rule's in one item of its
    /// own, so checking the module checks them all. So this value exists
    /// only as a table the kernel accepted, for a kind the grammar has.
    pub const TABLE: Table<'static> = {
        assert!(
            KIND < G::CATALOGUE.len(),
            "a generated rule names a kind number outside its grammar's catalogue: regenerate the views module"
        );
        match Table::new(G::DATA.start, G::DATA.start_accepting, G::DATA.rows) {
            Ok(table) => table,
            Err(TableError::BadArcs(_)) => panic!(
                "the verified kernel refuses a generated rule table: regenerate the views module"
            ),
        }
    };
}

/// One rule in a grammar's list of rules: its kind number and its checked
/// table, both read from the rule's own [`Ruled`] implementation, so the
/// list states nothing a second time.
#[derive(Clone, Copy, Debug)]
pub struct RuleEntry {
    kind: KindId,
    table: &'static Table<'static>,
}

impl RuleEntry {
    /// The entry of grammar `G`'s rule for kind number `KIND`.
    #[must_use]
    pub const fn of<G: Ruled<KIND>, const KIND: usize>() -> Self {
        Self {
            kind: KindId(KIND),
            table: &RuleOf::<G, KIND>::TABLE,
        }
    }
}

/// A compiled language that is not the generating grammar, with the first
/// difference found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrammarError {
    /// A visible kind of the generating grammar that the language lacks.
    MissingKind(Kind),
    /// A visible kind of the language that the generating grammar lacks.
    ExtraKind {
        /// The kind's name.
        name: String,
        /// Whether it is named.
        named: bool,
    },
    /// The language reports a kind table it cannot name.
    Unreadable,
    /// This build of Tree-sitter cannot parse with the language: its ABI
    /// version is outside the range the library reads.
    Incompatible {
        /// The language's ABI version.
        abi: usize,
    },
    /// The generated catalogue is not strictly ordered by name and then
    /// unnamed before named, so a kind's index is not its number: a
    /// generator defect, never a property of the language.
    Unordered(Kind),
}

impl fmt::Display for GrammarError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingKind(kind) => write!(
                formatter,
                "the language lacks the grammar's kind {:?} (named: {})",
                kind.name, kind.named
            ),
            Self::ExtraKind { name, named } => write!(
                formatter,
                "the language has kind {name:?} (named: {named}), which the grammar lacks"
            ),
            Self::Unreadable => {
                formatter.write_str("the language reports an unreadable kind table")
            }
            Self::Incompatible { abi } => write!(
                formatter,
                "this Tree-sitter build cannot parse with a language of ABI version {abi}"
            ),
            Self::Unordered(kind) => write!(
                formatter,
                "the generated catalogue is out of order at kind {:?} (named: {})",
                kind.name, kind.named
            ),
        }
    }
}

impl std::error::Error for GrammarError {}

/// A native node of another compiled language than the one a grammar was
/// admitted against. Only [`Grammar::node`] reports it: every other input
/// of a view already carries the proof of its language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignLanguage;

impl fmt::Display for ForeignLanguage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the node belongs to another compiled language")
    }
}

impl std::error::Error for ForeignLanguage {}

/// What the clean-tree check found under one root.
#[derive(Debug)]
pub struct Agreement<'t, G: GeneratedGrammar> {
    /// How many nodes of a kind with a rule were walked.
    pub checked: usize,
    /// Each walked node whose children are not a sentence of its rule
    /// although the parser marked none of them as an ERROR or MISSING: a
    /// disagreement between the generated module and the parser. Each is a
    /// node of the admitted language, so its view, its kind wrapper and its
    /// own check start from it with no further admission.
    pub disagreements: Vec<LanguageNode<'t, G>>,
}

/// The generating grammar `G`, admitted against one compiled language.
///
/// Cheap to clone: the admission is shared. Every [`crate::ParsedSource`]
/// holds a clone, so its slices carry the bindings that classify them.
pub struct Grammar<G: GeneratedGrammar> {
    admitted: Shared<Admitted<G>>,
}

/// What admission established, once.
struct Admitted<G: GeneratedGrammar> {
    language: Language,
    /// Each symbol's kind number; a symbol that is not visible, and every
    /// symbol past the kind table (such as ERROR), has none.
    kinds: Vec<Option<KindId>>,
    /// Each kind number's checked table, if the kind has a listed rule:
    /// what the clean-tree check reads, since it meets kinds as numbers.
    tables: Vec<Option<&'static Table<'static>>>,
    grammar: PhantomData<fn() -> G>,
}

impl<G: GeneratedGrammar> Clone for Grammar<G> {
    fn clone(&self) -> Self {
        Self {
            admitted: Shared::clone(&self.admitted),
        }
    }
}

impl<G: GeneratedGrammar> fmt::Debug for Grammar<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Grammar")
            .field("language", &self.admitted.language.name())
            .field("kinds", &G::CATALOGUE.len())
            .field("rules", &G::RULES.len())
            .finish()
    }
}

impl<G: GeneratedGrammar> Grammar<G> {
    /// Admit a compiled language whose visible kinds are the generating
    /// grammar's and bind its symbols to kind numbers.
    ///
    /// The second value is the grammar's parser: the native parser that
    /// took the language during this admission, which is the proof that
    /// one can. A parser is made only here and by
    /// [`GrammarParser::another`], so none is ever configured with a
    /// language that was not admitted. A caller that needs several parsers
    /// (one per thread, say) calls `another` on this one: they share this
    /// admission. A caller that parses nothing drops it.
    ///
    /// # Errors
    ///
    /// Refuses a language with any other set of visible kinds, naming the
    /// first kind found on one side only, and a language this build of
    /// Tree-sitter cannot parse with.
    pub fn admit(language: &Language) -> Result<(Self, GrammarParser<G>), GrammarError> {
        // A kind's number is its index only in a strictly ordered
        // catalogue; everything below searches it on that ground.
        let disorder = G::CATALOGUE.windows(2).find_map(|pair| match pair {
            [earlier, later] if earlier >= later => Some(*later),
            _ => None,
        });
        if let Some(kind) = disorder {
            return Err(GrammarError::Unordered(kind));
        }
        let count =
            u16::try_from(language.node_kind_count()).map_err(|_| GrammarError::Unreadable)?;
        // The language's visible kinds, as (name, named), and each symbol's
        // kind number in the catalogue.
        let mut visible: Vec<(&str, bool)> = Vec::new();
        let mut kinds = Vec::with_capacity(usize::from(count));
        for symbol in 0..count {
            let name = language
                .node_kind_for_id(symbol)
                .ok_or(GrammarError::Unreadable)?;
            let kind = (name, language.node_kind_is_named(symbol));
            let bound = if language.node_kind_is_visible(symbol) {
                visible.push(kind);
                catalogue_number::<G>(kind)
            } else {
                None
            };
            kinds.push(bound);
        }
        visible.sort_unstable();
        visible.dedup();
        // Both lists are sorted and free of repeats, so each side
        // containing the other is equality.
        if let Some(&kind) = G::CATALOGUE
            .iter()
            .find(|kind| visible.binary_search(&(kind.name, kind.named)).is_err())
        {
            return Err(GrammarError::MissingKind(kind));
        }
        if let Some(&(name, named)) = visible
            .iter()
            .find(|&&kind| catalogue_number::<G>(kind).is_none())
        {
            return Err(GrammarError::ExtraKind {
                name: name.to_owned(),
                named,
            });
        }
        // The parser this admission returns: a language no parser can
        // take is refused here, before anything is parsed.
        let mut parser = Parser::new();
        parser
            .set_language(language)
            .map_err(|_| GrammarError::Incompatible {
                abi: language.abi_version(),
            })?;
        // Each listed rule's table under its kind number. `RuleOf::TABLE`
        // has already held every kind number to the catalogue.
        let mut tables: Vec<Option<&'static Table<'static>>> = vec![None; G::CATALOGUE.len()];
        for entry in G::RULES {
            if let Some(slot) = tables.get_mut(entry.kind.0) {
                *slot = Some(entry.table);
            }
        }
        let grammar = Self {
            admitted: Shared::new(Admitted {
                language: language.clone(),
                kinds,
                tables,
                grammar: PhantomData,
            }),
        };
        let parser = GrammarParser::new(parser, grammar.clone());
        Ok((grammar, parser))
    }

    /// The admitted language.
    #[must_use]
    pub fn language(&self) -> &Language {
        &self.admitted.language
    }

    /// **The one admission of a native node.** Check that `node` is of the
    /// admitted language and keep that fact as a type: everything a raw
    /// node can then be asked (its kind wrapper, a rule's view, the
    /// clean-tree check) starts from the [`LanguageNode`], with no second
    /// check and no way to skip the first.
    ///
    /// # Errors
    ///
    /// Refuses a node of another compiled language.
    pub fn node<'t>(&'t self, node: Node<'t>) -> Result<LanguageNode<'t, G>, ForeignLanguage> {
        if *node.language() == self.admitted.language {
            Ok(LanguageNode::admitted(node, self))
        } else {
            Err(ForeignLanguage)
        }
    }

    /// A node's kind number, through this admission's symbol bindings. The
    /// node must be of the admitted language.
    pub(crate) fn kind_of(&self, node: Node<'_>) -> Option<KindId> {
        self.admitted
            .kinds
            .get(usize::from(node.kind_id()))
            .copied()
            .flatten()
    }

    /// The checked table of the rule whose nodes have this kind number, if
    /// the kind has a listed rule.
    pub(crate) fn table(&self, kind: KindId) -> Option<&'static Table<'static>> {
        self.admitted.tables.get(kind.0).copied().flatten()
    }

    /// What the kernel reads of one child of a node of the admitted
    /// language: its kind number and the parser's marks.
    pub(crate) fn observe(&self, node: Node<'_>) -> Child {
        let marks = Marks {
            error: node.is_error(),
            missing: node.is_missing(),
            extra: node.is_extra(),
        };
        Child::observe(self.kind_of(node), marks)
    }

    /// **The clean-tree check** of a native tree: [`Grammar::node`], then
    /// [`LanguageNode::agreement`].
    ///
    /// # Errors
    ///
    /// Refuses a tree of another compiled language.
    pub fn agreement<'t>(&'t self, root: Node<'t>) -> Result<Agreement<'t, G>, ForeignLanguage> {
        self.node(root).map(LanguageNode::agreement)
    }
}
