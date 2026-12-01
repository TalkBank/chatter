//! The claim table's text grammar: which rows a page may write.

use super::{TableError, cells, parse_file_cell, parse_table};

/// Guards: A table row splits on bars, except an escaped `\|`, which is a bar in the cell's text.
/// Kind: boundary
/// Not a type: The row is authored Markdown text; which bars are boundaries is the GitHub table
///   convention this splitter implements.
/// State: none
/// Concurrency: none
#[test]
fn table_rows_split_on_unescaped_bars_only() {
    assert_eq!(
        cells(r"| `a.cha` | The item `1\|2\|SUBJ` | nothing |"),
        Some(vec![
            "`a.cha`".to_owned(),
            "The item `1|2|SUBJ`".to_owned(),
            "nothing".to_owned()
        ])
    );
    assert_eq!(cells("| a | b"), None);
}

/// Guards: File cells admit one backquoted relative `.cha` path and refuse absolute, parent,
///   unquoted or non-CHAT paths.
/// Kind: boundary
/// Not a type: The cell is authored Markdown text; the admitted path stays inside its directory
///   only because this check refuses anything else.
/// State: none
/// Concurrency: none
#[test]
fn file_cells_admit_only_relative_chat_paths() {
    for admitted in ["`a.cha`", "`fixed/a.cha`"] {
        assert!(parse_file_cell(admitted).is_some(), "{admitted}");
    }
    for refused in [
        "a.cha",
        "`/tmp/a.cha`",
        "`../a.cha`",
        "`a.txt`",
        "`./a.cha`",
        "``",
    ] {
        assert!(parse_file_cell(refused).is_none(), "{refused}");
    }
}

/// Guards: A row whose file cell is malformed is an error naming its line, never a skipped
///   row. The documentation generator's own reader skipped such rows, so a published rule
///   page could omit a file the example harness checked.
/// Kind: boundary
/// Not a type: The table is authored Markdown text; refusing the row instead of skipping it is
///   the reading this pins.
/// State: none
/// Concurrency: none
#[test]
fn a_malformed_row_is_refused_not_skipped() {
    let page = "# E507: x\n\n| File | What it shows | Must report |\n| --- | --- | --- |\n\
                | `good.cha` | fine | nothing |\n| bad.cha | unquoted | nothing |\n";
    assert_eq!(
        parse_table(page),
        Err(TableError::FileCell {
            line: 6,
            cell: "bad.cha".to_owned()
        })
    );
    assert_eq!(parse_table("no table here"), Err(TableError::NoTable));
    assert_eq!(
        parse_table("| File | What it shows | Must report |\n| `a.cha` | two |\n"),
        Err(TableError::RowShape { line: 2 })
    );
}
