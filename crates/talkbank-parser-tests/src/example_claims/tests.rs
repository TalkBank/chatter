//! The claim grammar a page is held to, and the judgement rules.

use std::num::NonZeroUsize;
use std::path::Path;

use talkbank_model::{ErrorCode, ParserKind};

use super::{Claim, Decided, Place, Reported, Shortfall, judge, parse_claim_cell};

fn line(number: usize) -> Place {
    Place::Line(NonZeroUsize::new(number).expect("test lines are one-based"))
}

fn reported(code: ErrorCode, place: Place) -> Reported {
    Reported {
        code,
        place: Some(place),
    }
}

/// Guards: Claim cells accept exactly `nothing` or `;`-separated `CODE line N` / `CODE end of
///   file` claims with registered codes, and refuse everything else with the page and line.
/// Kind: boundary
/// Not a type: The cell is authored Markdown text; `Claim` and `Decided` hold the parsed result,
///   but which spellings a person may write is the grammar this test pins at the text boundary.
/// State: none
/// Concurrency: none
#[test]
fn claim_cells_admit_only_the_documented_grammar() {
    let page = Path::new("spec/rules/E543/README.md");
    assert_eq!(parse_claim_cell(page, 3, "nothing"), Ok(Claim::Nothing));
    assert_eq!(
        parse_claim_cell(page, 3, "E543 line 3; E504 end of file"),
        Ok(Claim::Reports {
            first: Decided {
                code: ErrorCode::HeaderOutOfOrder,
                place: line(3)
            },
            rest: vec![Decided {
                code: ErrorCode::MissingRequiredHeader,
                place: Place::EndOfFile
            }],
        })
    );
    for refused in [
        "",
        "Nothing",
        "E543",
        "E543 line 0",
        "E543 line four",
        "E543 at line 4",
        "E9999 line 4",
        "E543 line 4;",
        "E543 line 4, E548 line 5",
    ] {
        assert!(
            parse_claim_cell(page, 3, refused).is_err(),
            "accepted `{refused}`"
        );
    }
}

/// Guards: Tree-sitter must report the claimed code at each place claimed to hold one (another
///   error there is Miscoded, none is Unflagged), and on a file claimed invalid nothing more is
///   judged; re2c is judged by verdict only: some error
///   anywhere in a file claimed invalid, whatever its place, no error on a file claimed valid, and
///   nothing at all on a `nothing` claim. A warning never stands in for an error, and a claimed
///   warning must be reported under its own code.
/// Kind: policy
/// Not a type: The same malformed bytes can trigger different recovery paths.
///   Both backends must reject them, but only Tree-sitter must match the
///   authored code at the claimed location.
/// State: none
/// Concurrency: none
#[test]
fn judgement_follows_the_decided_rules() {
    let claim = Claim::Reports {
        first: Decided {
            code: ErrorCode::HeaderOutOfOrder,
            place: line(3),
        },
        rest: Vec::new(),
    };
    let exact = [reported(ErrorCode::HeaderOutOfOrder, line(3))];
    let other_code = [reported(ErrorCode::UnparsableHeader, line(3))];
    let elsewhere = [
        reported(ErrorCode::HeaderOutOfOrder, line(3)),
        reported(ErrorCode::IdHeaderOutOfOrder, line(5)),
    ];
    let warning = [reported(ErrorCode::MediaFilenameCaseDiffers, line(3))];
    for satisfying in [&exact[..], &elsewhere] {
        assert_eq!(
            judge(&claim, ParserKind::TreeSitter, satisfying),
            Vec::new()
        );
    }
    assert_eq!(
        judge(&claim, ParserKind::TreeSitter, &other_code),
        vec![Shortfall::Miscoded {
            claimed: Decided {
                code: ErrorCode::HeaderOutOfOrder,
                place: line(3),
            },
            first: ErrorCode::UnparsableHeader,
            rest: Vec::new(),
        }]
    );
    assert_eq!(
        judge(&claim, ParserKind::TreeSitter, &warning),
        vec![Shortfall::Unflagged(line(3))]
    );
    // re2c: any error anywhere, whatever its code, place or company.
    let only_elsewhere = [reported(ErrorCode::IdHeaderOutOfOrder, line(5))];
    for satisfying in [&exact[..], &other_code, &elsewhere, &only_elsewhere] {
        assert_eq!(judge(&claim, ParserKind::Re2c, satisfying), Vec::new());
    }
    assert_eq!(
        judge(&claim, ParserKind::TreeSitter, &only_elsewhere),
        vec![Shortfall::Unflagged(line(3))]
    );
    assert_eq!(
        judge(&claim, ParserKind::Re2c, &warning),
        vec![Shortfall::NoError]
    );
    // Valid files: `nothing` admits no report; a claimed warning admits no
    // error, and Tree-sitter must name the warning itself.
    for parser in [ParserKind::TreeSitter, ParserKind::Re2c] {
        assert_eq!(
            judge(&Claim::Nothing, parser, &warning),
            vec![Shortfall::Unclaimed(warning[0])]
        );
    }
    let warning_claim = Claim::Reports {
        first: Decided {
            code: ErrorCode::MediaFilenameCaseDiffers,
            place: line(6),
        },
        rest: Vec::new(),
    };
    let case_warning = [reported(ErrorCode::MediaFilenameCaseDiffers, line(6))];
    let error_instead = [reported(ErrorCode::MediaFilenameMismatch, line(6))];
    for parser in [ParserKind::TreeSitter, ParserKind::Re2c] {
        assert_eq!(judge(&warning_claim, parser, &case_warning), Vec::new());
    }
    assert_eq!(
        judge(&warning_claim, ParserKind::TreeSitter, &error_instead),
        vec![Shortfall::Missing(
            warning_claim.decided().copied().next().expect("one")
        )]
    );
    assert_eq!(
        judge(&warning_claim, ParserKind::Re2c, &error_instead),
        vec![Shortfall::Unclaimed(error_instead[0])]
    );
}
