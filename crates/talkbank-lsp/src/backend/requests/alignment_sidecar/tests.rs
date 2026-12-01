//! Source-bound sidecar and canonical membership contracts.

use super::*;
use crate::test_fixtures::analyzed_revision;

// Test concurrency requests-alignment-sidecar-isolation: all model source URI and JSON buffers are
// local. URI path text is never opened and no process or filesystem state is changed.

// Test state requests-alignment-sidecar-state: each contract captures one immutable source-bound
// revision through the normal native service producer. Its completed analysis retains alignment
// and refused parse findings.

/// Guards: A rejected media bullet stays unavailable in both sidecar model and JSON.
/// Kind: boundary
/// Not a type: The sidecar consumes model-owned alignment results and media-timing admission.
///   Explicit rejected bullet state cannot issue timing even when local speech remains
///   available. The actual E360 specimen must retain InvalidMediaBullet and unparsed-bullet
///   evidence, expose two main units and serialize null timing.
/// State: [requests-alignment-sidecar-state]
/// Concurrency: [requests-alignment-sidecar-isolation]
#[test]
fn rejected_bullet_has_no_sidecar_timing() {
    let source =
        include_str!("../../../../../../spec/rules/E360/timestamps-too-large-to-be-timestamps.cha");
    let uri = Url::parse("file:///rejected-timing.cha").expect("URI");
    let document = analyzed_revision(&uri, source);
    assert!(document.analysis().diagnostics().iter().any(|finding| {
        finding.protocol().code == Some(NumberOrString::String("E360".to_owned()))
    }));
    let file = document.file();
    assert!(
        file.utterances()
            .next()
            .expect("utterance")
            .main
            .content
            .has_unparsed_bullets()
    );
    let sidecar = build_alignment_sidecar(&document);
    assert!(sidecar.utterances[0].timing.is_none());
    assert_eq!(sidecar.utterances[0].main_units.len(), 2);
    let wire = serde_json::to_value(sidecar).expect("wire");
    assert!(wire["utterances"][0]["timing"].is_null());
}

/// Guards: Computed sidecars preserve current schema and actual cross-tier relationships.
/// Kind: boundary
/// Not a type: The sidecar consumes model-owned alignment results and media-timing admission.
///   Explicit rejected bullet state cannot issue timing even when local speech remains
///   available. The real more-cookie MOR/GRA source must produce one CHI utterance with range
///   units and both pair sets while schema 2 omits the retired WOR alignment key. A second
///   normally analyzed source without dependent tiers retains two local words and empty links.
/// State: [requests-alignment-sidecar-state]
/// Concurrency: [requests-alignment-sidecar-isolation]
#[test]
fn source_bound_sidecar_retains_links_and_local_speech() {
    let input = "@UTF8\n@Begin\n*CHI:\tmore cookie .\n%mor:\tqn|more n|cookie .\n%gra:\t1|2|DET 2|0|ROOT 3|2|OBJ 4|2|PUNCT\n@End\n";
    let uri = Url::parse("file:///sample.cha").unwrap();
    let document = analyzed_revision(&uri, input);

    let sidecar = build_alignment_sidecar(&document);
    assert_eq!(sidecar.utterances.len(), 1);

    let utterance = &sidecar.utterances[0];
    assert_eq!(utterance.speaker, "CHI");
    assert!(utterance.range.is_some());
    assert!(!utterance.main_units.is_empty());
    assert!(!utterance.alignments.mor.is_empty());
    assert!(!utterance.alignments.gra.is_empty());
    let wire = serde_json::to_value(sidecar).expect("current sidecar wire");
    assert_eq!(wire["schema_version"], 2);
    assert!(wire["utterances"][0]["alignments"].get("wor").is_none());
    let local_source = "@UTF8\n@Begin\n*CHI:\tmore cookie .\n@End\n";
    let local = analyzed_revision(&uri, local_source);
    let local_sidecar = build_alignment_sidecar(&local);
    assert_eq!(local_sidecar.utterances.len(), 1);
    assert_eq!(local_sidecar.utterances[0].main_units.len(), 2);
    assert!(local_sidecar.utterances[0].alignments.mor.is_empty());
    assert!(local_sidecar.utterances[0].alignments.gra.is_empty());
}

/// Guards: Sidecar MOR positions follow native group, correction, exclusion and separator
///   membership with exact source ranges across all three protocol line endings.
/// Kind: boundary
/// Not a type: The borrowed model projection admits membership. Authored CHAT still chooses
///   groups, replacement words and tag separators whose exact emitted text and UTF-16 source
///   ranges must be observed. Refused parsing keeps its actual healthy-region projection.
/// State: Native committed reference sources own models and computed alignment locally.
/// Concurrency: Every source, parser and response is owned by this contract.
#[test]
fn sidecar_uses_canonical_mor_positions() {
    for (source, selected, expected) in [
        (
            include_str!("../../../../../../corpus/reference/annotation/groups-regular.cha"),
            0,
            vec![
                "hey [= foo]",
                "man",
                "what",
                "in",
                "the",
                "world",
                "isn't [= baz]",
                "this",
            ],
        ),
        (
            include_str!("../../../../../../corpus/reference/annotation/retrace.cha"),
            5,
            vec!["kitty", "is", "nice"],
        ),
        (
            include_str!(
                "../../../../../../corpus/reference/annotation/errors-and-replacements.cha"
            ),
            5,
            vec!["this", "is", "a+er", "b", "speaking"],
        ),
        (
            include_str!(
                "../../../../../../corpus/reference/annotation/errors-and-replacements.cha"
            ),
            8,
            vec!["this", "is", "speaking"],
        ),
        (
            include_str!("../../../../../../corpus/reference/content/separators.cha"),
            0,
            vec!["well", ",", "I", "think", "so"],
        ),
    ] {
        for source in [
            source.to_owned(),
            source.replace('\n', "\r\n"),
            source.replace('\n', "\r"),
        ] {
            let uri = Url::parse("untitled:sidecar").expect("URI");
            let document = analyzed_revision(&uri, &source);
            let sidecar = build_alignment_sidecar(&document);
            let units = &sidecar.utterances[selected].main_units;
            let observed: Vec<_> = units.iter().map(|unit| unit.text.as_str()).collect();
            assert_eq!(observed, expected);
            for unit in units {
                let range = unit.range.expect("native selected source range");
                let start = utils::position_to_offset(&source, range.start);
                let end = utils::position_to_offset(&source, range.end);
                assert_eq!(&source[start..end], unit.text);
            }
        }
    }
}
