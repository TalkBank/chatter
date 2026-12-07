//! The kernel called from ordinary, unverified Rust, on the worked examples
//! of the recovery proposal: `seq(star, name, colon, body, newline)`.
use crate::{
    Arc, Child, KindId, Lexical, Placement, Pos, Recovery, Row, Table, TableError, Verdict,
};

const STAR: KindId = KindId(0);
const NAME: KindId = KindId(1);
const COLON: KindId = KindId(2);
const BODY: KindId = KindId(3);
const NEWLINE: KindId = KindId(4);
/// A kind on no arc of the rule.
const JUNK: KindId = KindId(9);

/// A child of this kind in its ordinary form.
const fn member(kind: KindId) -> Child {
    Child::Member {
        kind,
        lexical: Lexical::Concrete,
    }
}

/// The transition into position `at`, which takes the kind of that number.
const fn arc(at: usize) -> Arc {
    Arc {
        kind: KindId(at),
        target: Pos(at),
        opens: None,
    }
}

/// A required position with these transitions out of it; the rule may end
/// there exactly when it has none.
const fn row(arcs: &'static [Arc]) -> Row<'static> {
    Row {
        arcs,
        accepting: arcs.is_empty(),
        required: true,
    }
}

/// The transitions out of the start state of the five-member sequence.
const LINE_START: &[Arc] = &[arc(0)];

/// Its positions: position `i` takes kind `i`, every position is required,
/// and only the last accepts.
const LINE_ROWS: &[Row<'static>] = &[
    row(&[arc(1)]),
    row(&[arc(2)]),
    row(&[arc(3)]),
    row(&[arc(4)]),
    row(&[]),
];

/// The automaton of the five-member sequence, checked as a generated module
/// checks its tables: in a constant, so this crate compiles only if
/// [`Table::new`] accepts it.
const LINE_RULE: Table<'static> = match Table::new(LINE_START, false, LINE_ROWS) {
    Ok(table) => table,
    Err(TableError::BadArcs(_)) => panic!("the worked example's table is malformed"),
};

/// The walk's placements, in child order, and its verdict.
struct Walked {
    placements: Vec<Placement>,
    verdict: Verdict,
}

fn run(children: &[Child]) -> Walked {
    let items: Vec<((), Child)> = children.iter().map(|&child| ((), child)).collect();
    let out = LINE_RULE.reconstruct(&items);
    Walked {
        placements: out
            .children()
            .iter()
            .map(|&((), placement)| placement)
            .collect(),
        verdict: out.verdict(),
    }
}

fn placed(at: usize) -> Placement {
    Placement::Placed {
        arc: arc(at),
        lexical: Lexical::Concrete,
        skipped: None,
    }
}

/// Guards: the proposal's rows: a clean sentence fills each position in turn
///   and is clean; an ERROR is listed and its neighbours keep their
///   positions; after an ERROR in place of `body`, `newline` is placed by one
///   skip over `body`; a deleted `name` is passed over by one skip; a foreign
///   child is listed as unexpected; a MISSING `body` fills its position as
///   lexically missing. A clean sentence is Clean; a list with an ERROR or
///   a MISSING child, of the rule's kinds or not, is the parser's Flagged
///   error; a list the parser marked nowhere that is still not a sentence
///   is a Disagreement.
/// Kind: policy
/// Not a type: which placement a list gets is the adopted recovery reading;
///   the proofs pin the walk to `spec_walk`, and these worked rows pin
///   `spec_walk` to the proposal's table. Run on the stable build with
///   specifications erased, they also show that build is the verified program.
/// State: none
/// Concurrency: none
#[test]
fn the_proposal_rows() {
    let error = Child::Error;
    let listed = Placement::Listed(Recovery::Error);

    let out = run(&[
        member(STAR),
        member(NAME),
        member(COLON),
        member(BODY),
        member(NEWLINE),
    ]);
    assert_eq!(out.placements, (0..5).map(placed).collect::<Vec<_>>());
    assert_eq!(out.verdict, Verdict::Clean);

    let out = run(&[
        member(STAR),
        member(NAME),
        member(COLON),
        error,
        member(BODY),
        member(NEWLINE),
    ]);
    assert_eq!(
        out.placements,
        vec![
            placed(0),
            placed(1),
            placed(2),
            listed,
            placed(3),
            placed(4)
        ]
    );
    assert_eq!(out.verdict, Verdict::Flagged);

    let out = run(&[
        member(STAR),
        member(NAME),
        member(COLON),
        error,
        member(NEWLINE),
    ]);
    let skip = Placement::Placed {
        arc: arc(4),
        lexical: Lexical::Concrete,
        skipped: Some(Pos(3)),
    };
    assert_eq!(
        out.placements,
        vec![placed(0), placed(1), placed(2), listed, skip]
    );
    assert_eq!(out.verdict, Verdict::Flagged);

    let out = run(&[member(STAR), member(COLON), member(BODY), member(NEWLINE)]);
    let skip = Placement::Placed {
        arc: arc(2),
        lexical: Lexical::Concrete,
        skipped: Some(Pos(1)),
    };
    assert_eq!(out.placements, vec![placed(0), skip, placed(3), placed(4)]);
    assert_eq!(out.verdict, Verdict::Disagrees);

    let out = run(&[
        member(STAR),
        member(NAME),
        member(JUNK),
        member(COLON),
        member(BODY),
        member(NEWLINE),
    ]);
    assert_eq!(out.placements[2], Placement::Listed(Recovery::Unexpected));
    assert_eq!(out.placements[3], placed(2));
    assert_eq!(out.verdict, Verdict::Disagrees);

    let out = run(&[
        member(STAR),
        member(NAME),
        Child::Foreign {
            lexical: Lexical::Missing,
        },
        member(COLON),
        member(BODY),
        member(NEWLINE),
    ]);
    assert_eq!(out.placements[2], Placement::Listed(Recovery::Unexpected));
    assert_eq!(out.verdict, Verdict::Flagged);

    let out = run(&[
        member(STAR),
        member(NAME),
        member(COLON),
        Child::Member {
            kind: BODY,
            lexical: Lexical::Missing,
        },
        member(NEWLINE),
    ]);
    assert_eq!(
        out.placements[3],
        Placement::Placed {
            arc: arc(3),
            lexical: Lexical::Missing,
            skipped: None,
        }
    );
    assert_eq!(out.verdict, Verdict::Flagged);
}
