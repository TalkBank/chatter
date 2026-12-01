//! The kernel called from ordinary, unverified Rust, on the worked examples
//! of the recovery proposal: `seq(star, name, colon, body, newline)`.
use crate::{
    Arc, ByteEdit, BytePoint, Child, EditError, KindId, Lexical, PlacedEdit, Placement, Pos,
    Recovery, Row, Table, TableError, Verdict, check_edit, derive_edit,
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
const fn row(arcs: &'static [Arc]) -> Row {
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
const LINE_ROWS: &[Row] = &[
    row(&[arc(1)]),
    row(&[arc(2)]),
    row(&[arc(3)]),
    row(&[arc(4)]),
    row(&[]),
];

/// The automaton of the five-member sequence, checked as a generated module
/// checks its tables: in a constant, so this crate compiles only if
/// [`Table::new`] accepts it.
const LINE_RULE: Table = match Table::new(LINE_START, false, LINE_ROWS) {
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

/// The edit of byte range `start..old_end` to `start..new_end`.
const fn range(start: usize, old_end: usize, new_end: usize) -> ByteEdit {
    ByteEdit {
        start,
        old_end,
        new_end,
    }
}

const fn point(row: usize, column: usize) -> BytePoint {
    BytePoint { row, column }
}

/// Guards: the worked rows of the whole-text edit. Identical texts give an
///   empty edit at their end; an insertion and a deletion give an empty
///   side; a replacement in the middle keeps both ends; a change inside a
///   two-byte character is widened to the whole character, on a later line
///   whose row and byte column are counted from the last line feed; and on
///   repeated characters, where the common prefix and suffix could each
///   cover the shorter text, the prefix takes it and the suffix takes none.
/// Kind: policy
/// Not a type: Verus proves the derived edit sound, on character
///   boundaries, maximal and correctly placed against the specifications;
///   these rows pin those specifications to the examples a reader expects,
///   and run the stable build with the specifications erased.
/// State: none
/// Concurrency: none
#[test]
fn the_derived_edit_rows() {
    let derived = |old: &str, new: &str| derive_edit(old.as_bytes(), new.as_bytes());
    let origin = point(0, 0);
    assert_eq!(
        derived("same", "same"),
        PlacedEdit {
            range: range(4, 4, 4),
            start: point(0, 4),
            old_end: point(0, 4),
            new_end: point(0, 4),
        }
    );
    assert_eq!(derived("ab", "aXYb").range, range(1, 1, 3));
    assert_eq!(derived("aXYb", "ab").range, range(1, 3, 1));
    assert_eq!(derived("one two six", "one ten six").range, range(5, 7, 7));
    // "é" is C3 A9 and "è" is C3 A8: the bytes differ only in the second,
    // and the edit covers both.
    assert_eq!(
        derived("a\nb\u{e9}c\nd", "a\nb\u{e8}\nc\nd"),
        PlacedEdit {
            range: range(3, 5, 6),
            start: point(1, 1),
            old_end: point(1, 3),
            new_end: point(2, 0),
        }
    );
    assert_eq!(
        derived("aa", "aaa"),
        PlacedEdit {
            range: range(2, 2, 3),
            start: point(0, 2),
            old_end: point(0, 2),
            new_end: point(0, 3),
        }
    );
    assert_eq!(derived("aaa", "aa").range, range(2, 3, 2));
    assert_eq!(derived("", "").start, origin);
}

/// Guards: the worked rows of the checked edit. Each refusal is the first
///   that applies: offsets out of order, an end past its text, a length the
///   edit does not account for, a differing prefix and a differing suffix.
///   A sound claim is accepted with its points; two sound claims in a row,
///   the second against the first one's new text, are each accepted.
/// Kind: policy
/// Not a type: Verus proves the check accepts exactly the sound edits and
///   names the refusal the specification gives; these rows pin that
///   specification's order of refusals to the examples, on the erased build.
/// State: none
/// Concurrency: none
#[test]
fn the_checked_edit_rows() {
    let check = |old: &str, new: &str, claim| check_edit(old.as_bytes(), new.as_bytes(), claim);
    let (old, new) = ("[a b]", "[a bc]");
    assert_eq!(check(old, new, range(5, 4, 5)), Err(EditError::Unordered));
    assert_eq!(
        check(old, new, range(4, 9, 10)),
        Err(EditError::OutOfBounds)
    );
    assert_eq!(
        check(old, new, range(4, 4, 4)),
        Err(EditError::LengthMismatch)
    );
    assert_eq!(
        check(old, "[x bc]", range(4, 4, 5)),
        Err(EditError::Diverges)
    );
    assert_eq!(
        check(old, "[a bc)", range(4, 4, 5)),
        Err(EditError::Diverges)
    );
    assert_eq!(
        check(old, new, range(4, 4, 5)),
        Ok(PlacedEdit {
            range: range(4, 4, 5),
            start: point(0, 4),
            old_end: point(0, 4),
            new_end: point(0, 5),
        })
    );
    // A chain: the second edit is checked against the first one's result.
    let newer = "[a\nbc]";
    assert_eq!(
        check(new, newer, range(2, 3, 3)).map(|edit| (edit.old_end, edit.new_end)),
        Ok((point(0, 3), point(1, 0)))
    );
    assert_eq!(
        check(old, newer, range(2, 3, 3)),
        Err(EditError::LengthMismatch)
    );
}
