//! Standalone non-word presentation preserves CHAT and propagates sink refusal.

use super::{assert_display_refusals, assert_writer_refusals};
use std::{fmt::Display, path::Path};
use talkbank_model::{
    WriteChat,
    alignment::helpers::{ContentItem, walk_content},
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;

fn check(value: &(impl WriteChat + Display), path: &Path) {
    let mut chat = String::new();
    value.write_chat(&mut chat).expect("accepting writer");
    assert_eq!(value.to_string(), chat, "{}", path.display());
    assert!(assert_writer_refusals(value, path) > 0);
    assert!(assert_display_refusals(value, path) > 0);
}

/// Source labels and JSON are external contracts, not node-ownership proofs.
fn check_source_and_wire<T>(
    value: &T,
    location: talkbank_model::Location,
    source: &str,
    path: &Path,
) where
    T: WriteChat + Display + serde::Serialize + serde::de::DeserializeOwned,
{
    let spelling = value.to_string();
    assert_eq!(
        source.get(
            location.span().expect("located").start()..location.span().expect("located").end()
        ),
        Some(spelling.as_str()),
        "nonword label must cover its own token, not its annotation: {}",
        path.display()
    );
    let wire = serde_json::to_value(value).expect("nonword JSON");
    assert!(
        wire.get("location").is_none(),
        "source labels are not wire payload"
    );
    let restored: T = serde_json::from_value(wire).expect("nonword import");
    assert_eq!(restored.to_string(), spelling, "{}", path.display());
}

// Test concurrency talkbank-parser-tests-event-display-corpus-isolation: the shared canonical
// cache uses OnceLock. Every native parser and writer double is private to this invocation.

// Test state talkbank-parser-tests-event-display-corpus-state: immutable canonical source is
// admitted once per process. Native captures schema validator and serde buffers are local. Writer
// doubles own their counters and failure positions. No real I/O sink process or network is needed.

/// Guards: All thirteen native nonword adapters preserve CHAT and every observed writer refusal
/// Kind: contract
/// Not a type: Canonical fixture admission retains exact paths source bytes and immutable parsed
///   owners. Shifted event captures carry their actual origin and completed diagnostics. Private
///   writer doubles measure the exact prefix at each refused write; typed tokens cannot predict a
///   sink effect. The real committed corpus supplies all thirteen shapes. Exact Display and
///   WriteChat bytes leaf serde omission of locations and failure propagation through each observed
///   sink position remain external contracts.
/// State: [talkbank-parser-tests-event-display-corpus-state]
/// Concurrency: [talkbank-parser-tests-event-display-corpus-isolation]
#[test]
fn reference_nonword_display_preserves_chat_and_every_writer_refusal() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut witnessed = [0; 13];
    for fixture in corpus.fixtures() {
        let file = fixture
            .parsed_tree_sitter(&parser)
            .expect("reference syntax");
        for utterance in file.utterances() {
            // The canonical traversal owns nesting. No domain filter removes
            // retraced or nonalignable content from the presentation contract.
            walk_content(&utterance.main.content.content, None, &mut |item| {
                let index = match item {
                    ContentItem::OtherSpokenEvent(value) => {
                        check(value, fixture.path());
                        0
                    }
                    ContentItem::LongFeatureBegin(value) => {
                        check(value, fixture.path());
                        1
                    }
                    ContentItem::LongFeatureEnd(value) => {
                        check(value, fixture.path());
                        2
                    }
                    ContentItem::NonvocalBegin(value) => {
                        check(value, fixture.path());
                        3
                    }
                    ContentItem::NonvocalEnd(value) => {
                        check(value, fixture.path());
                        4
                    }
                    ContentItem::NonvocalSimple(value) => {
                        check(value, fixture.path());
                        5
                    }
                    ContentItem::Separator(value) => {
                        check(value, fixture.path());
                        6
                    }
                    ContentItem::Event(value) => {
                        check(value, fixture.path());
                        check_source_and_wire(
                            value,
                            value.location,
                            fixture.source(),
                            fixture.path(),
                        );
                        7
                    }
                    ContentItem::Pause(value) => {
                        check(value, fixture.path());
                        8
                    }
                    ContentItem::Action(value) => {
                        check(value, fixture.path());
                        check_source_and_wire(
                            value,
                            value.location,
                            fixture.source(),
                            fixture.path(),
                        );
                        9
                    }
                    ContentItem::OverlapPoint(value) => {
                        check(value, fixture.path());
                        10
                    }
                    ContentItem::Freecode(value) => {
                        check(value, fixture.path());
                        11
                    }
                    ContentItem::InternalBullet(value) => {
                        check(value, fixture.path());
                        12
                    }
                    // Word/replacement display has separate canonical owners;
                    // underline markers have no standalone Display adapter.
                    ContentItem::OrphanAnnotation(_)
                    | ContentItem::Unreadable(_)
                    | ContentItem::Word(_)
                    | ContentItem::ReplacedWord(_)
                    | ContentItem::UnderlineBegin(_)
                    | ContentItem::UnderlineEnd(_) => return,
                };
                witnessed[index] += 1;
            });
        }
    }
    assert!(
        witnessed.iter().all(|count| *count > 0),
        "every adapter needs a reference witness: {witnessed:?}"
    );
}

/// Guards: Event schema serde and native source geometry agree on authored descriptions
/// Kind: wire
/// Not a type: Canonical fixture admission retains exact paths source bytes and immutable parsed
///   owners. Shifted event captures carry their actual origin and completed diagnostics. Private
///   writer doubles measure the exact prefix at each refused write; typed tokens cannot predict a
///   sink effect. Six forbidden raw strings six accepted Unicode strings and actual shifted native
///   event labels require concrete schema serde and byte-span observations from both backends.
/// State: [talkbank-parser-tests-event-display-corpus-state]
/// Concurrency: [talkbank-parser-tests-event-display-corpus-isolation]
#[test]
fn event_descriptions_preserve_source_and_admission_through_both_parsers() {
    use talkbank_model::{ChatParser, Event, EventType};
    let schema = serde_json::to_value(schemars::schema_for!(EventType)).unwrap();
    let schema = jsonschema::validator_for(&schema).unwrap();
    for text in ["", "two words", "laughs.", "cough°", "laughs\n", "laughs\0"] {
        let wire = serde_json::json!(text);
        assert!(!schema.is_valid(&wire), "schema admitted {text:?}");
        assert!(serde_json::from_value::<EventType>(wire).is_err());
    }
    for text in [
        "ˈcough",
        "ˌcough",
        "„cough",
        "‡cough",
        "ca=fé",
        "clears:throat",
    ] {
        assert!(
            schema.is_valid(&serde_json::json!(text)),
            "schema refused {text:?}"
        );
    }
    fn check(parser: &impl ChatParser) {
        let corpus = ChatCorpus::reference().unwrap();
        let mut witnessed = 0;
        for fixture in corpus.fixtures() {
            let captured =
                crate::source_capture::NativeCapture::observe(parser, fixture.source(), 71);
            assert!(
                captured.diagnostics().is_empty(),
                "{}: {:?}",
                fixture.path().display(),
                captured.diagnostics()
            );
            let parsed = captured.document();
            for utterance in parsed.utterances() {
                walk_content(&utterance.main.content.content, None, &mut |item| {
                    if let ContentItem::Event(event) = item {
                        witnessed += 1;
                        let span = event.location.span().unwrap();
                        assert_eq!(
                            captured.native_text(span),
                            Some(event.to_chat_string().as_str())
                        );
                        let wire = serde_json::to_value(event).unwrap();
                        let restored: Event = serde_json::from_value(wire.clone()).unwrap();
                        assert!(restored.location.span().is_none());
                        assert_eq!(restored.to_chat_string(), event.to_chat_string());
                        let mut invalid = wire;
                        invalid["event_type"] = serde_json::json!("laughs\n*CHI:\tsecret");
                        assert!(serde_json::from_value::<Event>(invalid).is_err());
                    }
                });
            }
        }
        assert!(witnessed > 0, "reference event witnesses");
    }
    check(&TreeSitterParser::new().unwrap());
    check(&talkbank_parser_re2c::Re2cParser::new());
}
