//! Lexical admission and source ownership for scoped event markers.

use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeSet;
use talkbank_model::alignment::helpers::{ContentItem, walk_content};
use talkbank_model::{ChatParser, Location, WriteChat};
use talkbank_parser_tests::chat_corpus::ChatCorpus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum MarkerKind {
    LongBegin,
    LongEnd,
    NonvocalBegin,
    NonvocalEnd,
    NonvocalSimple,
}

fn marker_contract<T>(
    marker: &T,
    source: &crate::source_capture::NativeCapture<'_>,
    location: impl Fn(&T) -> Location,
) where
    T: WriteChat + Serialize + DeserializeOwned,
{
    let span = location(marker).span().unwrap();
    assert_eq!(
        source.native_text(span),
        Some(marker.to_chat_string().as_str())
    );
    let wire = serde_json::to_value(marker).unwrap();
    assert!(wire.get("location").is_none());
    let restored: T = serde_json::from_value(wire.clone()).unwrap();
    assert!(location(&restored).span().is_none());
    assert_eq!(restored.to_chat_string(), marker.to_chat_string());
    for label in ["", "label}", "label\n*CHI:\tsecret"] {
        let mut refused = wire.clone();
        refused["label"] = serde_json::json!(label);
        assert!(serde_json::from_value::<T>(refused).is_err(), "{label:?}");
    }
}

/// Guards: All scoped marker families preserve exact native source and checked wire labels
/// Kind: wire
/// Not a type: NativeCapture privately associates source and actual parser origin with an immutable
///   model and completed diagnostics. Marker projection uses those carried coordinates. Existing
///   checked label newtypes prevent forbidden labels after admission while JSON remains an actual
///   untrusted-byte entry point.  Five marker variants must be witnessed from the complete
///   reference population through both backends at origin 53. Actual source spans valid serialized
///   labels omitted location metadata and malformed delimiter/newline wire rejection remain
///   external grammar and serde obligations.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn both_parsers_keep_all_scoped_marker_sources_and_checked_wire_labels() {
    fn check(parser: &impl ChatParser) {
        let mut witnessed = BTreeSet::new();
        let corpus = ChatCorpus::reference().unwrap();
        for fixture in corpus.fixtures() {
            let captured =
                crate::source_capture::NativeCapture::observe(parser, fixture.source(), 53);
            assert!(
                captured.diagnostics().is_empty(),
                "{}: {:?}",
                fixture.path().display(),
                captured.diagnostics()
            );
            let file = captured.document();
            for utterance in file.utterances() {
                walk_content(&utterance.main.content.content, None, &mut |item| {
                    let kind = match item {
                        ContentItem::LongFeatureBegin(value) => {
                            marker_contract(value, &captured, |v| v.location);
                            MarkerKind::LongBegin
                        }
                        ContentItem::LongFeatureEnd(value) => {
                            marker_contract(value, &captured, |v| v.location);
                            MarkerKind::LongEnd
                        }
                        ContentItem::NonvocalBegin(value) => {
                            marker_contract(value, &captured, |v| v.location);
                            MarkerKind::NonvocalBegin
                        }
                        ContentItem::NonvocalEnd(value) => {
                            marker_contract(value, &captured, |v| v.location);
                            MarkerKind::NonvocalEnd
                        }
                        ContentItem::NonvocalSimple(value) => {
                            marker_contract(value, &captured, |v| v.location);
                            MarkerKind::NonvocalSimple
                        }
                        ContentItem::Word(_)
                        | ContentItem::ReplacedWord(_)
                        | ContentItem::Separator(_)
                        | ContentItem::Event(_)
                        | ContentItem::Pause(_)
                        | ContentItem::Action(_)
                        | ContentItem::OverlapPoint(_)
                        | ContentItem::OtherSpokenEvent(_)
                        | ContentItem::Freecode(_)
                        | ContentItem::OrphanAnnotation(_)
                        | ContentItem::Unreadable(_)
                        | ContentItem::InternalBullet(_)
                        | ContentItem::UnderlineBegin(_)
                        | ContentItem::UnderlineEnd(_) => return,
                    };
                    witnessed.insert(kind);
                });
            }
        }
        assert_eq!(
            witnessed,
            BTreeSet::from([
                MarkerKind::LongBegin,
                MarkerKind::LongEnd,
                MarkerKind::NonvocalBegin,
                MarkerKind::NonvocalEnd,
                MarkerKind::NonvocalSimple,
            ])
        );
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// Guards: Published schemas retain the exact scoped-label alphabet and delimiter refusals
/// Kind: wire
/// Not a type: NativeCapture privately associates source and actual parser origin with an immutable
///   model and completed diagnostics. Marker projection uses those carried coordinates. Existing
///   checked label newtypes prevent forbidden labels after admission while JSON remains an actual
///   untrusted-byte entry point.  Two emitted JSON schemas must accept four actual legal spellings
///   and refuse empty whitespace Unicode closing-brace newline NUL and equals forms. The Rust label
///   constructor cannot enforce another language consumer's schema evaluation.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn scoped_label_schemas_keep_legal_alphabet_and_refuse_delimiters() {
    use talkbank_model::{LongFeatureLabel, NonvocalLabel};
    for schema in [
        serde_json::to_value(schemars::schema_for!(LongFeatureLabel)).unwrap(),
        serde_json::to_value(schemars::schema_for!(NonvocalLabel)).unwrap(),
    ] {
        let schema = jsonschema::validator_for(&schema).unwrap();
        for label in ["singing", "cough", "custom_1-label@x%y", "0"] {
            assert!(schema.is_valid(&serde_json::json!(label)), "{label:?}");
        }
        for label in ["", "two labels", "label}", "é", "label\n", "label\0", "a=b"] {
            assert!(!schema.is_valid(&serde_json::json!(label)), "{label:?}");
        }
    }
}
