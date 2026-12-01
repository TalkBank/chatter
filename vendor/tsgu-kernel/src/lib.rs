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
//! [`prepare`] holds two decisions of grammar preparation that the generator
//! makes (which alias is a symbol's default, and whether a rule body can
//! match nothing), each proved against its specification.
//!
//! Everything inside `verus!` is ordinary Rust once the specifications are
//! erased, so the crate builds with a stable toolchain and no Verus.
use vstd::prelude::*;

pub mod prepare;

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
/// The transitions are constant data: a table is written down once, by a
/// generator, and checked where it is written (see [`Table::new`]).
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub arcs: &'static [Arc],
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
pub open spec fn first_bad_row(rows: Seq<Row>, size: int, p: int) -> Option<int>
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
pub open spec fn refusal(start: Seq<Arc>, rows: Seq<Row>) -> Option<TableError> {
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
pub struct Table {
    start: &'static [Arc],
    start_accepting: bool,
    rows: &'static [Row],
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

impl Table {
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
    pub const fn new(start: &'static [Arc], start_accepting: bool, rows: &'static [Row]) -> (made: Result<Self, TableError>)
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
pub open spec fn spec_step(table: Table, state: State, child: Child) -> Placement {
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
pub open spec fn spec_walk(table: Table, children: Seq<Child>) -> Seq<Placement>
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
pub open spec fn clean_spec(table: Table, placements: Seq<Placement>) -> bool {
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
pub open spec fn verdict_spec(table: Table, children: Seq<Child>) -> Verdict {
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

impl Table {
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
        let mut children: Vec<(T, Placement)> = Vec::new();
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
pub open spec fn is_run(table: Table, children: Seq<Child>, run: Seq<Option<Arc>>) -> bool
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
pub proof fn lemma_run_is_walked(table: Table, children: Seq<Child>, run: Seq<Option<Arc>>)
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
    table: Table,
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

/// A claim about how an old text became a new one, in bytes: the bytes
/// `start..old_end` of the old text were replaced by the bytes
/// `start..new_end` of the new one, and nothing else changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteEdit {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

/// A row and a column of a text, both counted in bytes: the row is the
/// number of line feeds before an offset, the column the bytes since the
/// last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BytePoint {
    pub row: usize,
    pub column: usize,
}

/// An edit with the point of each of its three offsets, as
/// [`check_edit`] and [`derive_edit`] return it. Its fields are public so a
/// caller can read them; a value built by hand carries neither proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedEdit {
    pub range: ByteEdit,
    pub start: BytePoint,
    pub old_end: BytePoint,
    pub new_end: BytePoint,
}

/// Why a claimed edit was refused: the first of these that holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// The offsets are not ordered `start <= old_end` and `start <= new_end`.
    Unordered,
    /// The edit reaches past the end of the old text or of the new one.
    OutOfBounds,
    /// The old length, less the removed bytes, plus the inserted bytes, is
    /// not the new length.
    LengthMismatch,
    /// The bytes the edit says are unchanged (before its start, and after
    /// its end) differ between the two texts.
    Diverges,
}

/// The first `n` bytes of both texts are the same.
pub open spec fn same_prefix(old: Seq<u8>, new: Seq<u8>, n: int) -> bool {
    &&& 0 <= n <= old.len()
    &&& n <= new.len()
    &&& forall|i: int| 0 <= i < n ==> #[trigger] old[i] == new[i]
}

/// The last `k` bytes of both texts are the same.
pub open spec fn same_suffix(old: Seq<u8>, new: Seq<u8>, k: int) -> bool {
    &&& 0 <= k <= old.len()
    &&& k <= new.len()
    &&& forall|j: int| old.len() - k <= j < old.len() ==> #[trigger] old[j] == new[j - old.len() + new.len()]
}

/// **The specification of a sound edit**: its offsets are ordered and in
/// bounds, and every byte outside it is the same in both texts. Replacing
/// `old[start..old_end]` by `new[start..new_end]` then turns `old` into
/// `new` ([`lemma_edit_applies`]).
pub open spec fn edit_sound(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit) -> bool {
    &&& edit.start <= edit.old_end <= old.len()
    &&& edit.start <= edit.new_end <= new.len()
    &&& old.len() - edit.old_end == new.len() - edit.new_end
    &&& same_prefix(old, new, edit.start as int)
    &&& same_suffix(old, new, old.len() - edit.old_end)
}

/// **A sound edit, applied to the old text, is the new text.**
pub proof fn lemma_edit_applies(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit)
    requires
        edit_sound(old, new, edit),
    ensures
        new == old.subrange(0, edit.start as int) + new.subrange(edit.start as int, edit.new_end as int)
            + old.subrange(edit.old_end as int, old.len() as int),
{
    let applied = old.subrange(0, edit.start as int) + new.subrange(edit.start as int, edit.new_end as int)
        + old.subrange(edit.old_end as int, old.len() as int);
    assert(applied.len() == new.len());
    assert forall|j: int| 0 <= j < new.len() implies applied[j] == new[j] by {
        if j < edit.start {
            assert(old[j] == new[j]);
        } else if j >= edit.new_end {
            let at = j - new.len() + old.len();
            assert(old[at] == new[at - old.len() + new.len()]);
        }
    }
    assert(applied =~= new);
}

/// **The specification of the check**: why a claimed edit is refused, if it
/// is. `None` exactly when the edit is sound.
pub open spec fn edit_refusal(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit) -> Option<EditError> {
    if edit.start > edit.old_end || edit.start > edit.new_end {
        Some(EditError::Unordered)
    } else if edit.old_end > old.len() || edit.new_end > new.len() {
        Some(EditError::OutOfBounds)
    } else if old.len() - edit.old_end != new.len() - edit.new_end {
        Some(EditError::LengthMismatch)
    } else if !(same_prefix(old, new, edit.start as int) && same_suffix(old, new, old.len() - edit.old_end)) {
        Some(EditError::Diverges)
    } else {
        None
    }
}

/// **The specification of a row**: the line feeds among the first `at`
/// bytes.
pub open spec fn rows(text: Seq<u8>, at: int) -> int
    decreases at,
{
    if at <= 0 {
        0
    } else {
        rows(text, at - 1) + if text[at - 1] == 10u8 { 1int } else { 0int }
    }
}

/// **The specification of a column**: the bytes since the last line feed
/// among the first `at` bytes.
pub open spec fn column(text: Seq<u8>, at: int) -> int
    decreases at,
{
    if at <= 0 {
        0
    } else if text[at - 1] == 10u8 {
        0
    } else {
        column(text, at - 1) + 1
    }
}

/// The point of offset `at` of a text.
pub open spec fn point_is(text: Seq<u8>, at: int, point: BytePoint) -> bool {
    point.row == rows(text, at) && point.column == column(text, at)
}

/// The points of a placed edit are those of its offsets: the start and the
/// old end in the old text, the new end in the new one.
pub open spec fn placed(old: Seq<u8>, new: Seq<u8>, edit: PlacedEdit) -> bool {
    &&& point_is(old, edit.range.start as int, edit.start)
    &&& point_is(old, edit.range.old_end as int, edit.old_end)
    &&& point_is(new, edit.range.new_end as int, edit.new_end)
}

/// The point of offset `to`, continued from the point of an earlier offset
/// `from` of the same text.
const fn advance(text: &[u8], from: usize, to: usize, at: BytePoint) -> (reached: BytePoint)
    requires
        from <= to <= text.len(),
        point_is(text@, from as int, at),
        at.row <= from,
        at.column <= from,
    ensures
        point_is(text@, to as int, reached),
        reached.row <= to,
        reached.column <= to,
{
    let mut row = at.row;
    let mut col = at.column;
    let mut i = from;
    while i < to
        invariant
            from <= i <= to,
            to <= text.len(),
            row == rows(text@, i as int),
            col == column(text@, i as int),
            row <= i,
            col <= i,
        decreases to - i,
    {
        if text[i] == 10u8 {
            row += 1;
            col = 0;
        } else {
            col += 1;
        }
        i += 1;
    }
    BytePoint { row, column: col }
}

/// The three points of a sound edit, each computed from its text.
const fn place_edit(old: &[u8], new: &[u8], range: ByteEdit) -> (edit: PlacedEdit)
    requires
        range.start <= range.old_end <= old.len(),
        range.new_end <= new.len(),
    ensures
        edit.range == range,
        placed(old@, new@, edit),
{
    let origin = BytePoint { row: 0, column: 0 };
    let start = advance(old, 0, range.start, origin);
    let old_end = advance(old, range.start, range.old_end, start);
    let new_end = advance(new, 0, range.new_end, origin);
    PlacedEdit { range, start, old_end, new_end }
}

/// Whether the first `n` bytes of both texts are the same.
const fn prefix_agrees(old: &[u8], new: &[u8], n: usize) -> (yes: bool)
    requires
        n <= old.len(),
        n <= new.len(),
    ensures
        yes == same_prefix(old@, new@, n as int),
{
    let mut i: usize = 0;
    while i < n
        invariant
            i <= n,
            n <= old.len(),
            n <= new.len(),
            same_prefix(old@, new@, i as int),
        decreases n - i,
    {
        if old[i] != new[i] {
            assert(old@[i as int] != new@[i as int]);
            return false;
        }
        i += 1;
    }
    true
}

/// Whether the last `k` bytes of both texts are the same.
const fn suffix_agrees(old: &[u8], new: &[u8], k: usize) -> (yes: bool)
    requires
        k <= old.len(),
        k <= new.len(),
    ensures
        yes == same_suffix(old@, new@, k as int),
{
    let mut i: usize = 0;
    while i < k
        invariant
            i <= k,
            k <= old.len(),
            k <= new.len(),
            same_suffix(old@, new@, i as int),
        decreases k - i,
    {
        if old[old.len() - 1 - i] != new[new.len() - 1 - i] {
            assert(old@[old.len() - 1 - i] != new@[(old.len() - 1 - i) - old.len() + new.len()]);
            return false;
        }
        i += 1;
    }
    true
}

/// **The check.** Whether a claimed edit turns `old` into `new`, with its
/// points if it does and the first reason it does not otherwise.
///
/// # Errors
///
/// The [`edit_refusal`] of an edit that is not sound.
pub const fn check_edit(old: &[u8], new: &[u8], claim: ByteEdit) -> (checked: Result<PlacedEdit, EditError>)
    ensures
        checked is Ok <==> edit_sound(old@, new@, claim),
        match checked {
            Ok(edit) => edit.range == claim && placed(old@, new@, edit),
            Err(why) => edit_refusal(old@, new@, claim) == Some(why),
        },
{
    if claim.start > claim.old_end || claim.start > claim.new_end {
        return Err(EditError::Unordered);
    }
    if claim.old_end > old.len() || claim.new_end > new.len() {
        return Err(EditError::OutOfBounds);
    }
    if old.len() - claim.old_end != new.len() - claim.new_end {
        return Err(EditError::LengthMismatch);
    }
    if !(prefix_agrees(old, new, claim.start) && suffix_agrees(old, new, old.len() - claim.old_end)) {
        return Err(EditError::Diverges);
    }
    Ok(place_edit(old, new, claim))
}

/// A byte that continues a UTF-8 character rather than beginning one.
pub open spec fn continues(byte: u8) -> bool {
    byte & 0xC0 == 0x80
}

/// An offset where a character may begin: the end of the text, or a byte
/// that does not continue a character.
pub open spec fn boundary(text: Seq<u8>, at: int) -> bool {
    at == text.len() || (0 <= at < text.len() && !continues(text[at]))
}

const fn is_boundary(text: &[u8], at: usize) -> (yes: bool)
    requires
        at <= text.len(),
    ensures
        yes == boundary(text@, at as int),
{
    at == text.len() || text[at] & 0xC0 != 0x80
}

/// **The specification of the derived prefix**: no longer common prefix
/// ends on a character boundary of both texts.
pub open spec fn prefix_maximal(old: Seq<u8>, new: Seq<u8>, start: int) -> bool {
    forall|p: int| start < p && #[trigger] same_prefix(old, new, p) ==> !(boundary(old, p) && boundary(new, p))
}

/// **The specification of the derived suffix**: within what the prefix
/// left of the shorter text, no longer common suffix begins on a character
/// boundary of both texts.
pub open spec fn suffix_maximal(old: Seq<u8>, new: Seq<u8>, edit: ByteEdit) -> bool {
    forall|k: int|
        old.len() - edit.old_end < k && k + edit.start <= old.len() && k + edit.start <= new.len()
            && #[trigger] same_suffix(old, new, k) ==> !(boundary(old, old.len() - k) && boundary(
            new,
            new.len() - k,
        ))
}

/// **The derived edit.** The edit between two whole texts.
///
/// It is what lies between their longest common prefix and, in what that
/// leaves of the shorter text, their longest common suffix, each cut back
/// to an offset that is a character boundary in both texts (or to
/// nothing). The suffix is searched only past the prefix, so the two never
/// overlap.
#[must_use]
pub const fn derive_edit(old: &[u8], new: &[u8]) -> (edit: PlacedEdit)
    ensures
        edit_sound(old@, new@, edit.range),
        placed(old@, new@, edit),
        edit.range.start == 0 || (boundary(old@, edit.range.start as int) && boundary(new@, edit.range.start as int)),
        boundary(old@, edit.range.old_end as int) && boundary(new@, edit.range.new_end as int),
        prefix_maximal(old@, new@, edit.range.start as int),
        suffix_maximal(old@, new@, edit.range),
{
    let shorter = if old.len() < new.len() { old.len() } else { new.len() };
    let mut start: usize = 0;
    while start < shorter && old[start] == new[start]
        invariant
            start <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_prefix(old@, new@, start as int),
        decreases shorter - start,
    {
        start += 1;
    }
    let ghost longest = start as int;
    assert forall|p: int| longest < p implies !#[trigger] same_prefix(old@, new@, p) by {
        if p <= old.len() && p <= new.len() {
            assert(old@[longest] != new@[longest]);
        }
    }
    while start > 0 && !(is_boundary(old, start) && is_boundary(new, start))
        invariant
            start <= longest,
            longest <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_prefix(old@, new@, start as int),
            forall|p: int| start < p <= longest ==> !(#[trigger] boundary(old@, p) && boundary(new@, p)),
        decreases start,
    {
        start -= 1;
    }
    let mut kept: usize = 0;
    while kept < shorter - start && old[old.len() - 1 - kept] == new[new.len() - 1 - kept]
        invariant
            kept <= shorter - start,
            start <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_suffix(old@, new@, kept as int),
        decreases shorter - start - kept,
    {
        kept += 1;
    }
    let ghost furthest = kept as int;
    assert forall|k: int| furthest < k && k <= shorter - start implies !#[trigger] same_suffix(old@, new@, k) by {
        let at = old.len() - 1 - furthest;
        assert(old@[at] != new@[at - old.len() + new.len()]);
    }
    while kept > 0 && !(is_boundary(old, old.len() - kept) && is_boundary(new, new.len() - kept))
        invariant
            kept <= furthest,
            furthest <= shorter - start,
            start <= shorter,
            shorter <= old.len(),
            shorter <= new.len(),
            same_suffix(old@, new@, kept as int),
            forall|k: int|
                kept < k <= furthest ==> !(#[trigger] boundary(old@, old.len() - k) && boundary(new@, new.len() - k)),
        decreases kept,
    {
        kept -= 1;
    }
    let range = ByteEdit { start, old_end: old.len() - kept, new_end: new.len() - kept };
    place_edit(old, new, range)
}

} // verus!

impl core::fmt::Display for EditError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::Unordered => "the edit's byte offsets are out of order",
            Self::OutOfBounds => "the edit reaches past the end of a text",
            Self::LengthMismatch => "the edit does not turn the old length into the new one",
            Self::Diverges => "the bytes outside the edit differ between the two texts",
        })
    }
}

impl core::error::Error for EditError {}

#[cfg(test)]
mod tests;
