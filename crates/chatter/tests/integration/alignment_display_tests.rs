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

fn assert_pairs(fixture: &str, tier: Tier, pairs: &[(&str, &str)]) {
    for view in [View::Full, View::Compact] {
        let mut command = chatter_cmd();
        command
            .args(["inspect", "alignment"])
            .arg(reference_fixture(&format!("corpus/reference/{fixture}")))
            .args(["--tier", tier.argument()]);
        match view {
            View::Full => {}
            View::Compact => {
                command.arg("--compact");
            }
        }
        let result = command.assert().success();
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
    }
}

// Test concurrency chatter-alignment-display-tests-isolation: independent child commands and
// immutable sources; no shared writes.

// Test state chatter-alignment-display-tests-state: each command reads immutable canonical CHAT
// and captures real process output; no mutable fixture filesystem is needed.

/// Guards: full and compact GRA display use clitic chunks plus terminator
/// Kind: journey
/// Not a type: GraTable retains one actual pairing and its chunk inventory. Borrowed display payloads
///   avoid per-row chunk walks and label copies. Closed View chooses full or compact rendering. Rendered pron/aux and punctuation pair text
///   must match canonical source semantics and expose only the requested domain.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn gra_display_uses_clitic_chunks_and_terminator() {
    assert_pairs(
        "edge-cases/clitics-and-compounds.cha",
        Tier::Gra,
        &[
            ("pron|it", "1|4|NSUBJ"),
            ("aux|be-Pres-S3", "2|1|AUX"),
            ("det|a", "3|4|DET"),
            ("noun|cookie", "4|0|ROOT"),
            (".", "5|4|PUNCT"),
        ],
    );
}

/// Guards: full and compact MOR display exclude retraced words
/// Kind: journey
/// Not a type: Typed tier index spaces and the carried alignment select the display domain; closed
///   View chooses actual full or compact rendering. Actual arrow text must preserve the selected
///   nonretraced alignment domain. UtteranceDisplay privately binds selected metadata and source, while actual full/compact labels must still select only the requested domain.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn mor_display_skips_retraced_content() {
    assert_pairs(
        "annotation/retrace.cha",
        Tier::Mor,
        &[
            ("kitty", "noun|kitty"),
            ("is", "aux|be-Fin-Ind-Pres-S3"),
            ("nice", "adj|nice-S1"),
        ],
    );
}

/// Guards: PHO display treats the phonological group as one source slot
/// Kind: journey
/// Not a type: Typed tier index spaces and the carried alignment select the display domain; closed
///   View chooses actual full or compact rendering. Displayed pair strings must retain the group
///   and subsequent token positions. Closed display admission owns selection, while real stdout must expose only the requested domain.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn pho_display_preserves_atomic_group_positions() {
    assert_pairs(
        "annotation/groups-phonological.cha",
        Tier::Pho,
        &[("‹A›", "a"), ("B", "b"), ("C", "c")],
    );
}

/// Guards: SIN display retains action and grouped source positions
/// Kind: journey
/// Not a type: Typed tier index spaces and the carried alignment select the display domain; closed
///   View chooses actual full or compact rendering. Real CLI rendering must preserve gesture
///   actions and atomic group pairing. The requested domain must also be the only rendered domain.
/// State: [chatter-alignment-display-tests-state]
/// Concurrency: [chatter-alignment-display-tests-isolation]
#[test]
fn sin_display_preserves_action_and_atomic_group_positions() {
    assert_pairs(
        "annotation/groups-sign.cha",
        Tier::Sin,
        &[
            ("0", "g:toy:dpoint"),
            ("foo", "b"),
            ("0", "〔c d〕"),
            ("〔bar baz〕", "e"),
        ],
    );
}
