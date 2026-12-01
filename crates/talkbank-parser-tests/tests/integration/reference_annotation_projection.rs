//! Authored scope ownership observed on the admitted reference models.

use talkbank_model::model::{ContentStructure, Descend};
use talkbank_model::validation::ValidChatFile;
use talkbank_parser_tests::test_error::TestError;

/// Check that the original scopes still own the authored annotation order.
/// Scope ranges come from the producing source and the display spellings
/// come from each annotation's writer.
pub(super) fn check(model: &ValidChatFile, source: &str) -> Result<(), TestError> {
    // Scope spelling and semantic annotation spelling are separate expectations.
    // A retrace owns the marker but keeps preceding annotations on its payload.
    let cases: &[(&str, &[&str], Option<&str>)] = &[
        (
            "bird [=? lark] [% guess]",
            &["[=? lark]", "[% guess]"],
            None,
        ),
        (
            "<casa azul> [% color] [@s:spa]",
            &["[% color]", "[@s:spa]"],
            None,
        ),
        ("<casa verde> [% color] [@s]", &["[% color]", "[@s]"], None),
        ("noise [% aside] [e]", &["[% aside]", "[e]"], None),
        (
            "xxx [% heard] [= blue bird]",
            &["[% heard]", "[= blue bird]"],
            None,
        ),
        ("yes [% reply] [>]", &["[% reply]", "[>]"], None),
        ("no [<]", &["[<]"], None),
        (
            "there [= pointing] [% near window]",
            &["[= pointing]", "[% near window]"],
            None,
        ),
        ("old [% retry] [///]", &["[% retry]"], Some("[///]")),
        ("start [% retry] [/-]", &["[% retry]"], Some("[/-]")),
        ("mine [% reply] [!!]", &["[% reply]", "[!!]"], None),
        ("ready [% reply] [!]", &["[% reply]", "[!]"], None),
        ("maybe [% guess] [?]", &["[% guess]", "[?]"], None),
    ];

    let mut utterances = model.document().utterances();
    for &(scope_text, annotations, marker) in cases {
        let fail = |detail: &str| TestError::Failure(format!("{scope_text}: {detail}"));
        let owner = utterances
            .next()
            .and_then(|turn| turn.main.content.content.first())
            .ok_or_else(|| fail("missing authored scope"))?
            .structure();
        let span = owner
            .location()
            .span()
            .ok_or_else(|| fail("unlocated scope"))?;
        assert_eq!(source.get(span.start()..span.end()), Some(scope_text));
        let mut observed = Vec::new();
        owner.walk(&mut |structure| {
            observed.extend(
                structure
                    .scoped_annotations()
                    .iter()
                    .map(ToString::to_string),
            );
            Descend::Into
        });
        assert_eq!(observed, annotations, "{scope_text}");
        match (owner, marker) {
            (ContentStructure::Retrace(retrace), Some(spelling)) => {
                let span = retrace
                    .inner()
                    .marker_location
                    .span()
                    .ok_or_else(|| fail("unlocated retrace marker"))?;
                assert_eq!(source.get(span.start()..span.end()), Some(spelling));
            }
            (ContentStructure::Retrace(_), None) | (_, Some(_)) => {
                return Err(fail("unexpected retrace ownership"));
            }
            (_, None) => {}
        }
    }
    assert!(
        utterances.next().is_none(),
        "each authored scope has a check"
    );
    Ok(())
}
