//! The deterministic reconstruction kernel, verified with Verus.
//!
//! A rule body that is one-unambiguous has a deterministic position
//! automaton: from every state, a child kind selects at most one next
//! position. [`Table`] is that automaton, one [`Row`] per position, over
//! constant data. Its checked constructor is a `const fn`, so a generated
//! table is validated in a constant, when the module that states it is
//! compiled. Each
//! transition also names the repeat iteration it begins, if any. The walk
//! places a node's children against the admitted table in one left-to-right
//! pass, recording for each placed child the transition it took:
//!
//! - an extra is recorded as such and never moves the automaton;
//! - an ERROR child goes to the recovery list;
//! - a child whose kind has a transition takes it (a MISSING child is
//!   placed by its kind and recorded as missing);
//! - otherwise the child may skip exactly one required position, if exactly
//!   one such skip reaches a state that accepts it. With no such skip, or
//!   with two different ones, it goes to the recovery list as unexpected:
//!   the kernel never guesses.
//!
//! What Verus proves (run `./verify.sh`): the walk cannot panic or index out
//! of bounds; its placements are exactly the specification [`spec_walk`], one
//! per child in source order; on a child list that is a sentence of the
//! automaton, the placements are that sentence's run, which is unique
//! ([`lemma_run_is_walked`], [`lemma_run_unique`]); and the verdict is
//! [`verdict_spec`]: clean exactly when every child is an extra or placed
//! without recovery and the walk ends in an accepting state, otherwise
//! flagged when the parser marked some child as an ERROR or MISSING, and a
//! disagreement between the table and the parser when it marked none.
//! A clean walk yields its exact accepting run
//! (`lemma_clean_has_accepting_run`), so cleanliness is equivalent to
//! acceptance by the table (`lemma_clean_iff_accepting_run`).
//! [`Table::verdict`] reports that same verdict without building the placed
//! list.
//!
//! The kernel also holds the arithmetic of text edits, which an incremental
//! reparse depends on and a caller must never supply by hand. Verus proves
//! that [`check_edit`] accepts a claimed byte range exactly when it is a
//! sound edit ([`edit_sound`]: every byte outside it is the same in both
//! texts, so applying it to the old text gives the new one,
//! [`lemma_edit_applies`]) and otherwise names the first reason it is not;
//! that [`derive_edit`] returns a sound edit between two whole texts whose
//! common prefix, and then common suffix within what remains of the shorter
//! text, are the longest that end on a character boundary of both; and that
//! the points of either are the rows and columns [`rows`] and [`column`]
//! specify.
//!
//! Everything inside `verus!` is ordinary Rust once the specifications are
//! erased, so the crate builds with a stable toolchain and no Verus.
use vstd::prelude::*;

mod edit;
pub use edit::*;

pub mod catalogue;
pub mod projection;
mod recovery;

verus! {

/// A node kind, as the generated code numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindId(pub usize);

/// A position of one rule's automaton: an occurrence of a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos(pub usize);

/// A repeat group of one rule, as admission numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatId(pub usize);

/// A transition: a child of `kind` fills position `target`.
///
/// `opens` names the outermost repeat whose new iteration this transition
/// begins, if any; every repeat nested inside it that contains `target`
/// begins one too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arc {
    pub kind: KindId,
    pub target: Pos,
    pub opens: Option<RepeatId>,
}

/// One position of a table: its transitions, whether the rule may end
/// there, and whether a skip may pass over it.
///
/// A generated table checks these rows as constants. A table built from
/// local rows borrows them for the duration of the walk.
#[derive(Clone, Copy, Debug)]
pub struct Row<'rows> {
    pub arcs: &'rows [Arc],
    pub accepting: bool,
    pub required: bool,
}

/// Whether a placed child is the parser's own or a zero-width child the
/// parser inserted with its expected kind (lexically MISSING).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lexical {
    Concrete,
    Missing,
}

/// Where the walk stands: before any child, or at the last filled position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Start,
    At(Pos),
}

/// Why a table was refused: a state's transitions are not strictly ordered
/// by kind (so two could accept one kind), or one targets a position that
/// does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableError {
    BadArcs(State),
}

/// The first malformed row at or after `p`, scanning in order.
pub open spec fn first_bad_row(rows: Seq<Row<'_>>, size: int, p: int) -> Option<int>
    decreases rows.len() - p,
{
    if p < 0 || p >= rows.len() {
        None
    } else if !row_ok(rows[p].arcs@, size) {
        Some(p)
    } else {
        first_bad_row(rows, size, p + 1)
    }
}

/// Why [`Table::new`] refuses these inputs, if it does: the first malformed
/// state, in the order the constructor checks them.
pub open spec fn refusal(start: Seq<Arc>, rows: Seq<Row<'_>>) -> Option<TableError> {
    let size = rows.len() as int;
    if !row_ok(start, size) {
        Some(TableError::BadArcs(State::Start))
    } else {
        match first_bad_row(rows, size, 0) {
            Some(p) => Some(TableError::BadArcs(State::At(Pos(p as usize)))),
            None => None,
        }
    }
}

/// Transitions strictly ordered by kind: no kind has two of them.
pub open spec fn sorted(arcs: Seq<Arc>) -> bool {
    forall|i: int, j: int| 0 <= i < j < arcs.len() ==> arcs[i].kind.0 < arcs[j].kind.0
}

/// Every transition targets one of `size` positions.
pub open spec fn in_range(arcs: Seq<Arc>, size: int) -> bool {
    forall|i: int| 0 <= i < arcs.len() ==> (#[trigger] arcs[i]).target.0 < size
}

/// One state's transitions are well formed: deterministic and in range.
pub open spec fn row_ok(arcs: Seq<Arc>, size: int) -> bool {
    sorted(arcs) && in_range(arcs, size)
}

/// The transition a kind takes, scanning from `from`.
pub open spec fn lookup_from(arcs: Seq<Arc>, kind: KindId, from: int) -> Option<Arc>
    decreases arcs.len() - from,
{
    if from < 0 || from >= arcs.len() {
        None
    } else if arcs[from].kind == kind {
        Some(arcs[from])
    } else {
        lookup_from(arcs, kind, from + 1)
    }
}

/// The transition a kind takes among a state's transitions.
pub open spec fn lookup(arcs: Seq<Arc>, kind: KindId) -> Option<Arc> {
    lookup_from(arcs, kind, 0)
}

/// With ordered transitions, any transition on a kind is the one `lookup`
/// finds: this is determinism.
pub proof fn lemma_member(arcs: Seq<Arc>, kind: KindId, at: int, from: int)
    requires
        sorted(arcs),
        0 <= from <= at < arcs.len(),
        arcs[at].kind == kind,
    ensures
        lookup_from(arcs, kind, from) == Some(arcs[at]),
    decreases at - from,
{
    if from < at {
        lemma_member(arcs, kind, at, from + 1);
    }
}

const fn check_arcs(arcs: &[Arc], size: usize) -> (ok: bool)
    ensures
        ok == row_ok(arcs@, size as int),
{
    let mut i: usize = 0;
    while i < arcs.len()
        invariant
            i <= arcs.len(),
            forall|a: int, b: int| 0 <= a < b < i ==> arcs[a].kind.0 < arcs[b].kind.0,
            forall|a: int| 0 <= a < i ==> (#[trigger] arcs[a]).target.0 < size,
        decreases arcs.len() - i,
    {
        if arcs[i].target.0 >= size {
            return false;
        }
        if i > 0 && arcs[i - 1].kind.0 >= arcs[i].kind.0 {
            return false;
        }
        i += 1;
    }
    true
}

const fn find(arcs: &[Arc], kind: KindId) -> (found: Option<Arc>)
    ensures
        found == lookup(arcs@, kind),
        found matches Some(a) ==> exists|j: int| 0 <= j < arcs.len() && arcs[j] == a,
{
    let mut i: usize = 0;
    while i < arcs.len()
        invariant
            i <= arcs.len(),
            lookup(arcs@, kind) == lookup_from(arcs@, kind, i as int),
        decreases arcs.len() - i,
    {
        if arcs[i].kind.0 == kind.0 {
            return Some(arcs[i]);
        }
        i += 1;
    }
    None
}

/// Structural equality of two transitions, for executable code.
const fn same_arc(a: Arc, b: Arc) -> (same: bool)
    ensures
        same == (a == b),
{
    let same_opens = match (a.opens, b.opens) {
        (None, None) => true,
        (Some(x), Some(y)) => x.0 == y.0,
        (None, Some(_)) | (Some(_), None) => false,
    };
    a.kind.0 == b.kind.0 && a.target.0 == b.target.0 && same_opens
}

/// One rule's deterministic position automaton. The private fields and
/// checked constructors ensure every value satisfies [`Table::wf`], which
/// Verus carries as the type's invariant.
#[derive(Debug)]
pub struct Table<'rows> {
    start: &'rows [Arc],
    start_accepting: bool,
    rows: &'rows [Row<'rows>],
}

/// The outcome of scanning a state's successors for a one-position skip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scan {
    Nothing,
    /// Skipping the position reaches the state of the transition.
    One(Pos, Arc),
    /// Two different skips work: the child is not placed.
    Tie,
}

pub open spec fn combine(scan: Scan, next: Option<(Pos, Arc)>) -> Scan {
    match (scan, next) {
        (_, None) => scan,
        (Scan::Nothing, Some(pair)) => Scan::One(pair.0, pair.1),
        (Scan::One(q, a), Some(pair)) => if q == pair.0 && a == pair.1 { scan } else { Scan::Tie },
        (Scan::Tie, Some(_)) => Scan::Tie,
    }
}

impl<'rows> Table<'rows> {
    /// Deterministic, with every target and flag in range.
    #[verifier::type_invariant]
    pub closed spec fn wf(self) -> bool {
        &&& row_ok(self.start@, self.rows.len() as int)
        &&& forall|p: int| 0 <= p < self.rows.len() ==> row_ok(#[trigger] self.rows[p].arcs@, self.rows.len() as int)
    }

    /// The number of positions.
    pub closed spec fn size(self) -> int {
        self.rows.len() as int
    }

    /// The transitions out of a state.
    pub closed spec fn arcs(self, state: State) -> Seq<Arc> {
        match state {
            State::Start => self.start@,
            State::At(p) => if p.0 < self.rows.len() { self.rows[p.0 as int].arcs@ } else { Seq::empty() },
        }
    }

    /// Whether the rule may end in this state.
    pub closed spec fn accepts(self, state: State) -> bool {
        match state {
            State::Start => self.start_accepting,
            State::At(p) => p.0 < self.rows.len() && self.rows[p.0 as int].accepting,
        }
    }

    /// Whether a position is required (a skip may pass over it).
    pub closed spec fn is_required(self, p: Pos) -> bool {
        p.0 < self.rows.len() && self.rows[p.0 as int].required
    }

    pub open spec fn valid(self, state: State) -> bool {
        state matches State::At(p) ==> p.0 < self.size()
    }

    /// Build a table, refusing one that is not deterministic. `start` and
    /// each row's arcs are the transitions out of the start state and that
    /// position, each strictly ordered by kind.
    ///
    /// A `const fn` over constant data, so a generated table can be checked
    /// where it is written: evaluated in a constant, a refusal is an error
    /// of that compilation, and a `Table` constant that exists is one this
    /// function accepted.
    ///
    /// # Errors
    ///
    /// [`TableError::BadArcs`] naming the first state whose transitions are
    /// out of order or out of range.
    pub const fn new(start: &'rows [Arc], start_accepting: bool, rows: &'rows [Row<'rows>]) -> (made: Result<Self, TableError>)
        ensures
            // A table is exactly the automaton its inputs describe: every
            // state's transitions and every flag, read through the same
            // observers the walk uses.
            made matches Ok(table) ==> {
                &&& table.wf()
                &&& table.size() == rows.len()
                &&& table.arcs(State::Start) == start@
                &&& table.accepts(State::Start) == start_accepting
                &&& forall|p: usize| p < rows.len() ==> {
                    &&& #[trigger] table.arcs(State::At(Pos(p))) == rows[p as int].arcs@
                    &&& table.accepts(State::At(Pos(p))) == rows[p as int].accepting
                    &&& table.is_required(Pos(p)) == rows[p as int].required
                }
            },
            // It is refused exactly when the inputs are malformed, and the
            // error names the first malformed state, in the order checked.
            (made is Ok) == (refusal(start@, rows@) is None),
            made matches Err(e) ==> refusal(start@, rows@) == Some(e),
    {
        let size = rows.len();
        if !check_arcs(start, size) {
            return Err(TableError::BadArcs(State::Start));
        }
        let mut p: usize = 0;
        while p < size
            invariant
                p <= size,
                size == rows.len(),
                row_ok(start@, size as int),
                forall|q: int| 0 <= q < p ==> row_ok(#[trigger] rows[q].arcs@, size as int),
                first_bad_row(rows@, size as int, 0) == first_bad_row(rows@, size as int, p as int),
            decreases size - p,
        {
            if !check_arcs(rows[p].arcs, size) {
                return Err(TableError::BadArcs(State::At(Pos(p))));
            }
            p += 1;
        }
        Ok(Self { start, start_accepting, rows })
    }

    /// Every state's transitions are ordered and in range.
    pub proof fn lemma_arcs(self, state: State)
        requires
            self.wf(),
        ensures
            row_ok(self.arcs(state), self.size()),
    {
    }

    const fn arcs_at(&self, state: State) -> (arcs: &[Arc])
        requires
            self.valid(state),
        ensures
            arcs@ == self.arcs(state),
            row_ok(arcs@, self.size()),
    {
        proof {
            use_type_invariant(self);
        }
        match state {
            State::Start => self.start,
            State::At(p) => self.rows[p.0].arcs,
        }
    }

    const fn accepting(&self, state: State) -> (yes: bool)
        requires
            self.valid(state),
        ensures
            yes == self.accepts(state),
    {
        proof {
            use_type_invariant(self);
        }
        match state {
            State::Start => self.start_accepting,
            State::At(p) => self.rows[p.0].accepting,
        }
    }

    /// The skip that successor `j` of a state offers a kind: pass over the
    /// required position it targets, into a state that accepts the kind.
    pub open spec fn via(self, state: State, kind: KindId, j: int) -> Option<(Pos, Arc)> {
        let q = self.arcs(state)[j].target;
        if self.is_required(q) {
            match lookup(self.arcs(State::At(q)), kind) {
                Some(a) => Some((q, a)),
                None => None,
            }
        } else {
            None
        }
    }

    /// The one-position skips among the first `count` successors.
    pub open spec fn scan(self, state: State, kind: KindId, count: int) -> Scan
        decreases count,
    {
        if count <= 0 {
            Scan::Nothing
        } else {
            combine(self.scan(state, kind, count - 1), self.via(state, kind, count - 1))
        }
    }

    /// The skip decision over all of a state's successors.
    pub open spec fn skip_spec(self, state: State, kind: KindId) -> Scan {
        self.scan(state, kind, self.arcs(state).len() as int)
    }

    const fn skip(&self, state: State, kind: KindId) -> (found: Scan)
        requires
            self.valid(state),
        ensures
            found == self.skip_spec(state, kind),
            found matches Scan::One(q, a) ==> q.0 < self.size() && a.target.0 < self.size(),
    {
        proof {
            use_type_invariant(self);
        }
        let arcs = self.arcs_at(state);
        let mut found = Scan::Nothing;
        let mut j: usize = 0;
        while j < arcs.len()
            invariant
                j <= arcs.len(),
                self.wf(),
                arcs@ == self.arcs(state),
                in_range(arcs@, self.size()),
                found == self.scan(state, kind, j as int),
                found matches Scan::One(q, a) ==> q.0 < self.size() && a.target.0 < self.size(),
            decreases arcs.len() - j,
        {
            let q = arcs[j].target;
            if self.rows[q.0].required {
                let inner = self.arcs_at(State::At(q));
                if let Some(a) = find(inner, kind) {
                    found =
                    match found {
                        Scan::Nothing => Scan::One(q, a),
                        Scan::One(q0, a0) => if q0.0 == q.0 && same_arc(a0, a) {
                            Scan::One(q0, a0)
                        } else {
                            Scan::Tie
                        },
                        Scan::Tie => Scan::Tie,
                    };
                }
            }
            j += 1;
        }
        found
    }
}

/// One child, as the kernel observes it. Only a child the rule can place
/// has a kind; the other cases need none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Child {
    /// A child with a kind number. The kind need not be one the table has
    /// a transition on: the walk then lists the child as unexpected, or
    /// places it by one skip.
    Member { kind: KindId, lexical: Lexical },
    /// An ordinary or MISSING child with no kind number at all. Its
    /// lexical form says whether the parser inserted it.
    Foreign { lexical: Lexical },
    /// An ERROR node.
    Error,
    /// An extra, such as a comment, which may appear anywhere.
    Extra,
}

/// What the tree reports about a child besides its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "three independent flags exactly as Tree-sitter reports them; Child::observe turns them into one closed case"
)]
pub struct Marks {
    pub error: bool,
    pub missing: bool,
    pub extra: bool,
}

/// **The classification policy**: ERROR before MISSING before extra; a
/// child with no kind number is foreign.
pub open spec fn observed(kind: Option<KindId>, marks: Marks) -> Child {
    if marks.error {
        Child::Error
    } else if !marks.missing && marks.extra {
        Child::Extra
    } else {
        let lexical = if marks.missing { Lexical::Missing } else { Lexical::Concrete };
        match kind {
            Some(kind) => Child::Member { kind, lexical },
            None => Child::Foreign { lexical },
        }
    }
}

impl Child {
    /// Classify a child from its kind number, if it has one, and the
    /// tree's marks.
    #[must_use]
    pub const fn observe(kind: Option<KindId>, marks: Marks) -> (child: Self)
        ensures
            child == observed(kind, marks),
    {
        if marks.error {
            Self::Error
        } else if !marks.missing && marks.extra {
            Self::Extra
        } else {
            let lexical = if marks.missing { Lexical::Missing } else { Lexical::Concrete };
            match kind {
                Some(kind) => Self::Member { kind, lexical },
                None => Self::Foreign { lexical },
            }
        }
    }
}

/// Why a child is in the recovery list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    Error,
    Unexpected,
}

/// Where one child went. The placements, in child order, are the node's
/// ordered walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Extra,
    /// The child took transition `arc` and fills `arc.target`. `skipped` is
    /// the required position passed over to reach it, if any.
    Placed { arc: Arc, lexical: Lexical, skipped: Option<Pos> },
    Listed(Recovery),
}

/// **The specification of one step**: where a child goes from a state.
pub open spec fn spec_step(table: Table<'_>, state: State, child: Child) -> Placement {
    match child {
        Child::Extra => Placement::Extra,
        Child::Error => Placement::Listed(Recovery::Error),
        Child::Foreign { .. } => Placement::Listed(Recovery::Unexpected),
        Child::Member { kind, lexical } => match lookup(table.arcs(state), kind) {
            Some(a) => Placement::Placed { arc: a, lexical, skipped: None },
            None => match table.skip_spec(state, kind) {
                Scan::One(q, a) => Placement::Placed { arc: a, lexical, skipped: Some(q) },
                _ => Placement::Listed(Recovery::Unexpected),
            },
        },
    }
}

/// The state after a list of placements: the last filled position.
pub open spec fn state_of(placements: Seq<Placement>) -> State
    decreases placements.len(),
{
    if placements.len() == 0 {
        State::Start
    } else {
        match placements.last() {
            Placement::Placed { arc, .. } => State::At(arc.target),
            _ => state_of(placements.drop_last()),
        }
    }
}

/// **The specification of the walk**: each child placed by `spec_step` from
/// the state the earlier placements leave.
pub open spec fn spec_walk(table: Table<'_>, children: Seq<Child>) -> Seq<Placement>
    decreases children.len(),
{
    if children.len() == 0 {
        Seq::empty()
    } else {
        let earlier = spec_walk(table, children.drop_last());
        earlier.push(spec_step(table, state_of(earlier), children.last()))
    }
}

/// A placement that involves no recovery.
pub open spec fn quiet(placement: Placement) -> bool {
    placement matches Placement::Extra || placement matches Placement::Placed {
        lexical: Lexical::Concrete,
        skipped: None,
        ..
    }
}

/// **The specification of the clean flag.**
pub open spec fn clean_spec(table: Table<'_>, placements: Seq<Placement>) -> bool {
    (forall|i: int| 0 <= i < placements.len() ==> quiet(#[trigger] placements[i])) && table.accepts(
        state_of(placements),
    )
}

/// A child the parser itself marks as damaged: an ERROR, or a zero-width
/// MISSING child it inserted.
pub open spec fn marked(child: Child) -> bool {
    child matches Child::Error || child matches Child::Member { lexical: Lexical::Missing, .. }
        || child matches Child::Foreign { lexical: Lexical::Missing }
}

/// What a walk says about a node's children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The children are a sentence of the rule with no recovery.
    Clean,
    /// Not clean, and the parser marked at least one child as damaged: the
    /// parser's own flagged error.
    Flagged,
    /// Not clean, though the parser marked no child: the table and the
    /// parser disagree about this node.
    Disagrees,
}

/// **The specification of the verdict.**
pub open spec fn verdict_spec(table: Table<'_>, children: Seq<Child>) -> Verdict {
    if clean_spec(table, spec_walk(table, children)) {
        Verdict::Clean
    } else if exists|k: int| 0 <= k < children.len() && marked(#[trigger] children[k]) {
        Verdict::Flagged
    } else {
        Verdict::Disagrees
    }
}

/// The observations of the caller's children, in order.
pub open spec fn observations<T>(items: Seq<(T, Child)>) -> Seq<Child> {
    items.map_values(|item: (T, Child)| item.1)
}

/// A node's children walked against a table.
///
/// Each of the caller's children comes with its placement, in source
/// order, beside the walk's verdict. Only [`Table::reconstruct`] builds
/// one, so holding one is holding the walk's contract.
#[derive(Debug)]
pub struct Reconstruction<T> {
    children: Vec<(T, Placement)>,
    verdict: Verdict,
}

impl<T> Reconstruction<T> {
    /// Every child, in source order, with its placement.
    pub closed spec fn child_view(self) -> Seq<(T, Placement)> {
        self.children@
    }

    /// The walk's verdict.
    pub closed spec fn verdict_view(self) -> Verdict {
        self.verdict
    }

    /// Every child, in source order, with its placement.
    #[must_use]
    pub const fn children(&self) -> (children: &[(T, Placement)])
        ensures
            children@ == self.child_view(),
    {
        self.children.as_slice()
    }

    /// The walk's verdict: clean, the parser's flagged error, or a
    /// disagreement between the table and the parser.
    #[must_use]
    pub const fn verdict(&self) -> (verdict: Verdict)
        ensures
            verdict == self.verdict_view(),
    {
        self.verdict
    }
}

impl Table<'_> {
    /// **One step.** Where a child goes from a state: `spec_step`, executed.
    /// A placed child's transition targets a position of the table, so the
    /// state after it is valid.
    const fn place(&self, state: State, child: Child) -> (placement: Placement)
        requires
            self.valid(state),
        ensures
            placement == spec_step(*self, state, child),
            placement matches Placement::Placed { arc, .. } ==> arc.target.0 < self.size(),
    {
        proof {
            use_type_invariant(self);
        }
        match child {
            Child::Extra => Placement::Extra,
            Child::Error => Placement::Listed(Recovery::Error),
            Child::Foreign { .. } => Placement::Listed(Recovery::Unexpected),
            Child::Member { kind, lexical } => match find(self.arcs_at(state), kind) {
                Some(a) => Placement::Placed { arc: a, lexical, skipped: None },
                None => match self.skip(state, kind) {
                    Scan::One(q, a) => Placement::Placed { arc: a, lexical, skipped: Some(q) },
                    Scan::Nothing | Scan::Tie => Placement::Listed(Recovery::Unexpected),
                },
            },
        }
    }

    /// **The verdict alone.** What [`Table::reconstruct`] reports of the
    /// same children, without building the placed list: for a caller that
    /// only asks whether a node's children agree with the table, such as a
    /// check over every node of a tree.
    #[must_use]
    pub const fn verdict(&self, children: &[Child]) -> (verdict: Verdict)
        ensures
            verdict == verdict_spec(*self, children@),
    {
        proof {
            use_type_invariant(self);
        }
        let ghost mut placements: Seq<Placement> = Seq::empty();
        let mut at = State::Start;
        let mut quiet_so_far = true;
        let mut marked_so_far = false;
        let mut i: usize = 0;
        while i < children.len()
            invariant
                i <= children.len(),
                self.wf(),
                placements.len() == i,
                placements == spec_walk(*self, children@.take(i as int)),
                at == state_of(placements),
                self.valid(at),
                quiet_so_far == (forall|k: int| 0 <= k < placements.len() ==> quiet(#[trigger] placements[k])),
                marked_so_far == (exists|k: int| 0 <= k < i && marked(#[trigger] children@[k])),
            decreases children.len() - i,
        {
            let child = children[i];
            let damaged = match child {
                Child::Error => true,
                Child::Member { lexical, .. } | Child::Foreign { lexical } => matches!(lexical, Lexical::Missing),
                Child::Extra => false,
            };
            assert(damaged == marked(child));
            if damaged {
                marked_so_far = true;
            }
            let placement = self.place(at, child);
            match placement {
                Placement::Extra => {},
                Placement::Listed(_) => {
                    quiet_so_far = false;
                },
                Placement::Placed { arc, lexical, skipped } => {
                    if matches!(lexical, Lexical::Missing) || skipped.is_some() {
                        quiet_so_far = false;
                    }
                    at = State::At(arc.target);
                },
            }
            proof {
                let before = placements;
                let prefix = children@.take(i + 1);
                assert(prefix.drop_last() =~= children@.take(i as int));
                assert(prefix.last() == child);
                placements = placements.push(placement);
                assert(placements.drop_last() =~= before);
                assert(forall|k: int| 0 <= k < before.len() ==> placements[k] == before[k]);
            }
            i += 1;
        }
        proof {
            assert(children@.take(i as int) =~= children@);
        }
        let sentence = quiet_so_far && self.accepting(at);
        if sentence {
            Verdict::Clean
        } else if marked_so_far {
            Verdict::Flagged
        } else {
            Verdict::Disagrees
        }
    }

    /// **The walk.** Place every one of the caller's children against the
    /// table, in order, and pair each with its placement.
    ///
    /// Each item pairs a child with its observation, so the two lists
    /// cannot differ in length.
    #[must_use]
    pub fn reconstruct<T: Copy>(&self, items: &[(T, Child)]) -> (out: Reconstruction<T>)
        ensures
            out.child_view().len() == items@.len(),
            forall|k: int| 0 <= k < items@.len() ==> #[trigger] out.child_view()[k] == (
                items@[k].0,
                spec_walk(*self, observations(items@))[k],
            ),
            out.verdict_view() == verdict_spec(*self, observations(items@)),
    {
        proof {
            use_type_invariant(self);
        }
        // Sized once: the walk places every item, so the output is exactly
        // as long as the input and never regrows.
        let mut children: Vec<(T, Placement)> = Vec::with_capacity(items.len());
        let ghost mut placements: Seq<Placement> = Seq::empty();
        let mut state = State::Start;
        let mut all_quiet = true;
        let mut any_marked = false;
        let mut i: usize = 0;
        while i < items.len()
            invariant
                i <= items.len(),
                self.wf(),
                children@.len() == i,
                placements.len() == i,
                placements == spec_walk(*self, observations(items@).take(i as int)),
                forall|k: int| 0 <= k < i ==> #[trigger] children@[k] == (items@[k].0, placements[k]),
                state == state_of(placements),
                self.valid(state),
                all_quiet == (forall|k: int| 0 <= k < placements.len() ==> quiet(#[trigger] placements[k])),
                any_marked == (exists|k: int| 0 <= k < i && marked(#[trigger] items@[k].1)),
            decreases items.len() - i,
        {
            let (item, child) = items[i];
            if matches!(
                child,
                Child::Error | Child::Member { lexical: Lexical::Missing, .. } | Child::Foreign { lexical: Lexical::Missing }
            ) {
                any_marked = true;
            }
            proof {
                if marked(child) {
                    assert(marked(items@[i as int].1));
                }
            }
            let placement = self.place(state, child);
            match placement {
                Placement::Extra => {},
                Placement::Listed(_) => {
                    all_quiet = false;
                },
                Placement::Placed { arc, lexical, skipped } => {
                    if matches!(lexical, Lexical::Missing) || skipped.is_some() {
                        all_quiet = false;
                    }
                    state = State::At(arc.target);
                },
            }
            let ghost before = placements;
            children.push((item, placement));
            proof {
                let prefix = observations(items@).take(i + 1);
                assert(prefix.drop_last() =~= observations(items@).take(i as int));
                assert(prefix.last() == child);
                placements = placements.push(placement);
                assert(placements.drop_last() =~= before);
                assert(forall|k: int| 0 <= k < before.len() ==> placements[k] == before[k]);
            }
            i += 1;
        }
        proof {
            assert(observations(items@).take(i as int) =~= observations(items@));
            let observed = observations(items@);
            assert(forall|k: int| 0 <= k < items@.len() ==> #[trigger] observed[k] == items@[k].1);
            if any_marked {
                let k = choose|k: int| 0 <= k < i && marked(#[trigger] items@[k].1);
                assert(marked(observed[k]));
            } else {
                assert forall|k: int| 0 <= k < observed.len() implies !marked(#[trigger] observed[k]) by {
                    assert(observed[k] == items@[k].1);
                }
            }
        }
        let clean = all_quiet && self.accepting(state);
        let verdict = if clean {
            Verdict::Clean
        } else if any_marked {
            Verdict::Flagged
        } else {
            Verdict::Disagrees
        };
        Reconstruction { children, verdict }
    }
}

/// The state a run reaches: the target of its last transition.
pub open spec fn run_state(run: Seq<Option<Arc>>) -> State
    decreases run.len(),
{
    if run.len() == 0 {
        State::Start
    } else {
        match run.last() {
            Some(a) => State::At(a.target),
            None => run_state(run.drop_last()),
        }
    }
}

pub open spec fn has_arc(arcs: Seq<Arc>, a: Arc) -> bool {
    exists|j: int| 0 <= j < arcs.len() && arcs[j] == a
}

/// `run` is a run of the automaton over `children`: every extra has no
/// transition, and every other child is a member that is not MISSING and
/// takes a transition on its kind out of the state before it. (Whether it is a sentence is `table.accepts` of
/// `run_state(run)`.)
pub open spec fn is_run(table: Table<'_>, children: Seq<Child>, run: Seq<Option<Arc>>) -> bool
    decreases children.len(),
{
    children.len() == run.len() && (children.len() == 0 || {
        &&& is_run(table, children.drop_last(), run.drop_last())
        &&& match (children.last(), run.last()) {
            (Child::Extra, None) => true,
            (Child::Member { kind, lexical: Lexical::Concrete }, Some(a)) => a.kind == kind && has_arc(
                table.arcs(run_state(run.drop_last())),
                a,
            ),
            _ => false,
        }
    })
}

/// The placements a run describes.
pub open spec fn of_run(run: Seq<Option<Arc>>) -> Seq<Placement> {
    Seq::new(
        run.len(),
        |i: int|
            match run[i] {
                Some(a) => Placement::Placed { arc: a, lexical: Lexical::Concrete, skipped: None },
                None => Placement::Extra,
            },
    )
}

/// **Soundness on sentences.** If the children have a run, the walk's
/// placements are that run, and the walk is clean exactly when the run ends
/// in an accepting state.
pub proof fn lemma_run_is_walked(table: Table<'_>, children: Seq<Child>, run: Seq<Option<Arc>>)
    requires
        table.wf(),
        is_run(table, children, run),
    ensures
        spec_walk(table, children) == of_run(run),
        state_of(spec_walk(table, children)) == run_state(run),
        clean_spec(table, spec_walk(table, children)) == table.accepts(run_state(run)),
    decreases children.len(),
{
    if children.len() == 0 {
        assert(spec_walk(table, children) =~= of_run(run));
    } else {
        lemma_run_is_walked(table, children.drop_last(), run.drop_last());
        let earlier = spec_walk(table, children.drop_last());
        let state = state_of(earlier);
        let child = children.last();
        let step = spec_step(table, state, child);
        if let (Some(a), Child::Member { kind, .. }) = (run.last(), child) {
            let arcs = table.arcs(state);
            let j = choose|j: int| 0 <= j < arcs.len() && arcs[j] == a;
            table.lemma_arcs(state);
            lemma_member(arcs, kind, j, 0);
            assert(step == Placement::Placed { arc: a, lexical: Lexical::Concrete, skipped: None });
        }
        assert(earlier.push(step).drop_last() =~= earlier);
        assert(of_run(run) =~= of_run(run.drop_last()).push(step));
    }
    assert(forall|i: int| 0 <= i < run.len() ==> quiet(#[trigger] of_run(run)[i]));
}

/// **A run is unique**: determinism leaves no choice.
pub proof fn lemma_run_unique(
    table: Table<'_>,
    children: Seq<Child>,
    one: Seq<Option<Arc>>,
    two: Seq<Option<Arc>>,
)
    requires
        table.wf(),
        is_run(table, children, one),
        is_run(table, children, two),
    ensures
        one == two,
{
    lemma_run_is_walked(table, children, one);
    lemma_run_is_walked(table, children, two);
    assert forall|i: int| 0 <= i < one.len() implies one[i] == two[i] by {
        assert(of_run(one)[i] == of_run(two)[i]);
    }
    assert(one =~= two);
}

/// A successful lookup names an actual transition of the requested kind.
proof fn lemma_lookup_finds_arc(arcs: Seq<Arc>, kind: KindId, from: int, arc: Arc)
    requires
        0 <= from,
        lookup_from(arcs, kind, from) == Some(arc),
    ensures
        has_arc(arcs, arc),
        arc.kind == kind,
    decreases arcs.len() - from,
{
    if arcs[from].kind != kind {
        lemma_lookup_finds_arc(arcs, kind, from + 1, arc);
    }
}

/// Recover the run from a quiet walk. A quiet prefix may still need
/// more children before its state is accepting.
proof fn lemma_quiet_walk_has_run(table: Table<'_>, children: Seq<Child>) -> (run: Seq<Option<Arc>>)
    requires
        forall|i: int| 0 <= i < spec_walk(table, children).len() ==>
            quiet(#[trigger] spec_walk(table, children)[i]),
    ensures
        is_run(table, children, run),
        of_run(run) == spec_walk(table, children),
        run_state(run) == state_of(spec_walk(table, children)),
    decreases children.len(),
{
    let placements = spec_walk(table, children);
    if children.len() == 0 {
        let empty = Seq::empty();
        assert(of_run(empty) =~= placements);
        return empty;
    }

    let prefix = children.drop_last();
    let earlier = spec_walk(table, prefix);
    let state = state_of(earlier);
    let child = children.last();
    let step = spec_step(table, state, child);
    assert forall|i: int| 0 <= i < earlier.len() implies quiet(#[trigger] earlier[i]) by {
        assert(placements[i] == earlier[i]);
    }
    assert(quiet(placements[earlier.len() as int]));
    let taken = match (child, step) {
        (Child::Extra, Placement::Extra) => None,
        (Child::Member { kind, lexical: Lexical::Concrete }, Placement::Placed { arc, .. }) => {
            let arcs = table.arcs(state);
            lemma_lookup_finds_arc(arcs, kind, 0, arc);
            Some(arc)
        },
        _ => {
            assert(false);
            None
        },
    };
    let prior = lemma_quiet_walk_has_run(table, prefix);
    let run = prior.push(taken);
    assert(run.drop_last() =~= prior);
    assert(placements.drop_last() =~= earlier);
    assert(of_run(run) =~= placements);
    run
}

/// A clean verdict supplies an accepting run, with the exact arcs and
/// extras recorded by the walk.
pub proof fn lemma_clean_has_accepting_run(
    table: Table<'_>,
    children: Seq<Child>,
) -> (run: Seq<Option<Arc>>)
    requires
        verdict_spec(table, children) == Verdict::Clean,
    ensures
        is_run(table, children, run),
        table.accepts(run_state(run)),
        of_run(run) == spec_walk(table, children),
{
    lemma_quiet_walk_has_run(table, children)
}

/// A table judges a child list clean exactly when it has an accepting run.
/// For admitted tables, `lemma_run_unique` gives uniqueness of that run.
pub proof fn lemma_clean_iff_accepting_run(table: Table<'_>, children: Seq<Child>)
    requires
        table.wf(),
    ensures
        (verdict_spec(table, children) == Verdict::Clean) == (exists|run: Seq<Option<Arc>>|
            #[trigger] is_run(table, children, run) && table.accepts(run_state(run))),
{
    if verdict_spec(table, children) == Verdict::Clean {
        let run = lemma_clean_has_accepting_run(table, children);
        assert(is_run(table, children, run) && table.accepts(run_state(run)));
    } else if exists|run: Seq<Option<Arc>>| #[trigger] is_run(table, children, run)
        && table.accepts(run_state(run))
    {
        let run = choose|run: Seq<Option<Arc>>| #[trigger] is_run(table, children, run)
            && table.accepts(run_state(run));
        lemma_run_is_walked(table, children, run);
    }
}

} // verus!

#[cfg(test)]
mod tests;
