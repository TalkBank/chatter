//! Display must use the same domain and index space as the alignment producer.

use crate::common::{chatter_cmd, reference_fixture};

#[derive(Clone, Copy)]
enum View {
    Full,
    Compact,
}

#[derive(Clone, Copy)]
enum Tier {
    Mor,
    Gra,
    Pho,
    Sin,
}
impl Tier {
    fn argument(self) -> &'static str {
        match self {
            Self::Mor => "mor",
            Self::Gra => "gra",
            Self::Pho => "pho",
            Self::Sin => "sin",
        }
    }
    fn label(self, view: View) -> &'static str {
        match (self, view) {
            (Self::Mor, View::Compact) => "Main→Mor:",
            (Self::Gra, View::Compact) => "Mor→Gra:",
            (Self::Pho, View::Compact) => "Main→Pho:",
            (Self::Sin, View::Compact) => "Main→Sin:",
            (Self::Mor, View::Full) => "Main → %mor alignment:",
            (Self::Gra, View::Full) => "%mor → %gra alignment:",
            (Self::Pho, View::Full) => "Main → %pho alignment:",
            (Self::Sin, View::Full) => "Main → %sin alignment:",
        }
    }
}

enum Assessment {
    Accepted,
    Rejected,
}

fn assert_pairs(fixture: &str, tier: Tier, assessment: Assessment, pairs: &[(&str, &str)]) {
    for view in [View::Full, View::Compact] {
        let mut command = chatter_cmd();
        command
            .args(["inspect", "alignment"])
            .arg(reference_fixture(fixture))
            .args(["--tier", tier.argument()]);
        match view {
            View::Full => {}
            View::Compact => {
                command.arg("--compact");
            }
        }
        let result = match assessment {
            Assessment::Accepted => command.assert().success(),
            Assessment::Rejected => command.assert().code(1),
        };
        let stdout = std::str::from_utf8(&result.get_output().stdout).unwrap();
        let rendered: Vec<_> = stdout
            .lines()
            .filter_map(|line| match view {
                View::Compact => line
                    .strip_prefix("Utt#")
                    .and_then(|line| line.split_once(' '))
                    .map(|(_, line)| line),
                View::Full => line.ends_with(" alignment:").then_some(line),
            })
            .collect();
        assert!(
            !rendered.is_empty(),
            "selected domain produces actual output"
        );
        let selected = tier.label(view);
        assert!(
            rendered.iter().all(|line| line.starts_with(selected)),
            "{stdout}"
        );
        for (source, target) in pairs {
            let expected = format!("\"{source}\" → \"{target}\"");
            assert!(stdout.contains(&expected), "missing {expected}:\n{stdout}");
        }
        if pairs.is_empty() {
            assert!(!stdout.contains("\" → \""), "unexpected pair:\n{stdout}");
        }
        if let Assessment::Rejected = assessment {
            assert!(
                stdout.contains("1 alignment(s) shown, 1 error(s) found"),
                "{stdout}"
            );
        }
    }
}

// Test concurrency chatter-alignment-display-tests-isolation: independent child commands and
// immutable sources; no shared writes.

// Test state chatter-alignment-display-tests-state: each command reads immutable canonical CHAT
// and captures real process output; no mutable fixture filesystem is needed.

/// Guards: full and compact GRA display use clitic chunks plus terminator
/// Kind: journey
/// Not a type: GraTable streams the borrowed native chunk and relation rows. The display
///   still has to write the authored pronoun, post-clitic and punctuation pairs in the
///   chosen view and expose only the requested domain.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn gra_display_uses_clitic_chunks_and_terminator() {
    assert_pairs(
        "corpus/reference/edge-cases/clitics-and-compounds.cha",
        Tier::Gra,
        Assessment::Accepted,
        &[
            ("pron|it", "1|4|NSUBJ"),
            ("aux|be-Pres-S3", "2|1|AUX"),
            ("det|a", "3|4|DET"),
            ("noun|cookie", "4|0|ROOT"),
            (".", "5|4|PUNCT"),
        ],
    );
}

/// Guards: full and compact MOR display preserve selected pairs and incomplete evidence
/// Kind: journey
/// Not a type: MorPairingRow supplies both sides of the selected correspondence. Actual stdout
///   still has to write the authored nonretraced words, selected replacement, and tag glyph,
///   put the missing-side marker on the correct side, and show the blocked finding without a pair.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn mor_display_shows_selected_pairs_and_incomplete_evidence() {
    assert_pairs(
        "corpus/reference/annotation/retrace.cha",
        Tier::Mor,
        Assessment::Accepted,
        &[
            ("kitty", "noun|kitty"),
            ("is", "aux|be-Fin-Ind-Pres-S3"),
            ("nice", "adj|nice-S1"),
            ("female", "adj|female-S1"),
        ],
    );
    for (fixture, pairs) in [
        (
            "spec/rules/E705/tag-marker-without-a-mor-item.cha",
            &[
                ("I", "pro|I"),
                ("want", "v|want"),
                ("±", "n|cookie"),
                ("cookie", "???"),
            ][..],
        ),
        (
            "spec/rules/E706/one-mor-item-extra.cha",
            &[("want", "pro|I"), ("cookie", "v|want"), ("???", "n|cookie")][..],
        ),
        ("spec/rules/W600/doubled-percent-on-tier.cha", &[][..]),
    ] {
        assert_pairs(fixture, Tier::Mor, Assessment::Rejected, pairs);
    }
}

/// Guards: PHO display preserves an atomic group, a pause, and an unmatched source word
/// Kind: journey
/// Not a type: Typed tier index spaces and the carried alignment select the display domain; closed
///   View chooses actual full or compact rendering. Real stdout must write the group as one pair,
///   retain the pause spelling on both sides, and keep the following unmatched word visible.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn pho_display_preserves_atomic_group_positions() {
    assert_pairs(
        "corpus/reference/annotation/groups-phonological.cha",
        Tier::Pho,
        Assessment::Accepted,
        &[("‹A›", "a"), ("B", "b"), ("C", "c")],
    );
    assert_pairs(
        "spec/rules/E714/group-with-a-word-missing.cha",
        Tier::Pho,
        Assessment::Rejected,
        &[("‹il y a›", "ilja"), ("(.)", "(.)"), ("pas", "???")],
    );
}

/// Guards: SIN display retains action and grouped source positions and unmatched items
/// Kind: journey
/// Not a type: Typed tier index spaces and the carried alignment select the display domain; closed
///   View chooses actual full or compact rendering. Real CLI output must preserve the annotated
///   gesture and atomic groups, and must write an extra SIN item with a missing main side.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn sin_display_preserves_action_and_atomic_group_positions() {
    assert_pairs(
        "corpus/reference/annotation/groups-sign.cha",
        Tier::Sin,
        Assessment::Accepted,
        &[
            ("0", "g:toy:dpoint"),
            ("foo", "b"),
            ("0", "〔c d〕"),
            ("〔bar baz〕", "e"),
        ],
    );
    assert_pairs(
        "spec/rules/E718/actions-and-sign-group-one-missing.cha",
        Tier::Sin,
        Assessment::Rejected,
        &[("0 [=! nods]", "c"), ("〔bar baz〕", "???")],
    );
    assert_pairs(
        "spec/rules/E719/sin-with-an-extra-word.cha",
        Tier::Sin,
        Assessment::Rejected,
        &[("want", "POINT"), ("cookie", "REACH"), ("???", "GRAB")],
    );
}
