//! Public construction and wire contracts using parsed reference payloads.
//! Builders produce ordinary models, not validation or source-binding proofs.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{MainTier, SemanticEq, TierContent, TierContentItems, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::test_error::strict_parse;

#[path = "tier_decoration_corpus.rs"]
mod decoration_contracts;

/// Exercise public text adapters on a parsed lexical value. Reconstructing an
/// open token preserves text, but does not issue a validation/source proof.
/// A parsed phonological word is located at its own bytes, and its lexical
/// surface is its text. Unlike the plain lexical types it has no
/// conversion from a bare string (that would mint an unlocated word), so
/// JSON is its one text admission, and what JSON reads is unlocated.
fn assert_pho_word_adapters(word: &talkbank_model::model::PhoWord) {
    let text = word.as_str();
    assert!(
        matches!(word.location(), talkbank_model::Location::Located(_)),
        "a parsed word is located: {word:?}"
    );
    assert_eq!(AsRef::<str>::as_ref(word), text);
    assert_eq!(word.to_string(), text);
    assert_eq!(word.to_chat_string(), text);
    let wire = serde_json::to_value(word).expect("lexical JSON");
    assert_eq!(wire, serde_json::Value::String(text.to_owned()));
    let decoded: talkbank_model::model::PhoWord =
        serde_json::from_value(wire).expect("lexical JSON admission");
    assert_eq!(decoded.as_str(), text);
    assert_eq!(decoded.location(), talkbank_model::Location::Unlocated);
}

fn assert_lexical_adapters<T>(original: &T, text: &str)
where
    T: AsRef<str>
        + std::ops::Deref<Target = str>
        + std::fmt::Display
        + std::fmt::Debug
        + PartialEq
        + WriteChat
        + TryFrom<String>
        + for<'a> TryFrom<&'a str>
        + serde::Serialize
        + serde::de::DeserializeOwned,
    <T as TryFrom<String>>::Error: std::fmt::Debug,
    for<'a> <T as TryFrom<&'a str>>::Error: std::fmt::Debug,
{
    assert_eq!(original.as_ref(), text);
    assert_eq!(&**original, text);
    assert_eq!(original.to_string(), text);
    assert_eq!(original.to_chat_string(), text);
    for rebuilt in [
        T::try_from(text).unwrap(),
        T::try_from(text.to_owned()).unwrap(),
    ] {
        assert_eq!(&rebuilt, original);
        let wire = serde_json::to_value(&rebuilt).expect("lexical JSON");
        assert_eq!(wire, serde_json::Value::String(text.to_owned()));
        let decoded: T = serde_json::from_value(wire).expect("lexical JSON admission");
        assert_eq!(&decoded, original);
    }
}

// Test concurrency talkbank-parser-tests-tier-construction-corpus-isolation: reference snapshots
// are immutable. Each test owns candidate models, type coverage sets and wire controls.

// Test state talkbank-parser-tests-tier-construction-corpus-state: canonical reference and spec
// files are immutable. Every reconstructed draft, serde mutation and collection is locally owned.
// Malformed header-wire controls execute once per concrete type, while every actual payload keeps
// its positive control.

/// Consumer views preserve authored POS refinements and feature wire spelling;
/// converting these open lexical values does not certify CHAT validity.
/// Guards: Morphology views retain exact POS refinements and feature spelling
/// Kind: contract
/// Not a type: ErrorFreeChatFile retains immutable parser admission while construction APIs produce
///   independent raw drafts. Nonempty annotation owners refuse invalid construction at their edge.
///   Structured tier collections retain their variants, and borrowed payload inspection replaces
///   throwaway flattened string allocations. Japanese n:let and authored keyed or unkeyed feature
///   bytes must preserve category, subcategory and exact feature spelling.
/// State: [talkbank-parser-tests-tier-construction-corpus-state]
/// Concurrency: [talkbank-parser-tests-tier-construction-corpus-isolation]
#[test]
fn reference_morphology_views_preserve_pos_and_feature_identity() {
    use talkbank_model::model::MorFeatures;
    use talkbank_parser_tests::repo_paths::workspace_root;

    let parser = TreeSitterParser::new().expect("parser");
    let mut refined = 0;
    let mut plain = 0;
    let mut feature_spellings = std::collections::BTreeSet::new();
    for path in [
        "corpus/reference/languages/jpn-mlue-postcode.cha",
        "corpus/reference/edge-cases/clitics-and-compounds.cha",
        "spec/rules/E702/host-and-clitic-keyed-features-control.cha",
    ] {
        let source = std::fs::read_to_string(workspace_root().join(path))
            .expect("authored morphology control");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("control parses");
        for utterance in file.utterances() {
            let mor = utterance.mor_tier().expect("authored morphology");
            for item in mor.items() {
                for word in std::iter::once(&item.main).chain(item.post_clitics.iter()) {
                    let pos = &word.pos;
                    if path.ends_with("jpn-mlue-postcode.cha") {
                        assert_eq!(pos.as_str(), "n:let");
                        assert_eq!(pos.category(), "n");
                        assert!(pos.subcategories().eq(["let"]));
                        refined += 1;
                    } else {
                        assert_eq!(pos.category(), pos.as_str());
                        assert!(pos.subcategories().next().is_none());
                        plain += 1;
                    }
                    // Every written feature re-admits from its own text to the
                    // same list, with the same wire form.
                    let texts: Vec<String> =
                        word.features.iter().map(|f| f.to_chat_string()).collect();
                    feature_spellings.extend(texts.iter().cloned());
                    let rebuilt = MorFeatures::from_written(texts.iter().map(String::as_str))
                        .expect("written features re-admit");
                    assert!(rebuilt.semantic_eq(&word.features));
                    assert_eq!(
                        serde_json::to_value(&rebuilt).expect("feature wire"),
                        serde_json::to_value(&word.features).expect("original feature wire")
                    );
                }
            }
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "views cannot rewrite the control"
        );
    }
    assert_eq!(refined, 8, "both Japanese utterances are inspected");
    assert!(plain > 0);
    assert_eq!(
        feature_spellings,
        ["Case=Nom", "Past", "Pres", "S3", "Tense=Pres"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    );
}

/// Removing the final scoped annotation must leave the annotated type, rather
/// than admitting an empty wrapper through an editor or JSON import.
/// Guards: Scoped annotation construction retains nonempty ordered payloads
/// Kind: wire
/// Not a type: ErrorFreeChatFile retains immutable parser admission while construction APIs produce
///   independent raw drafts. Nonempty annotation owners refuse invalid construction at their edge.
///   Structured tier collections retain their variants, and borrowed payload inspection replaces
///   throwaway flattened string allocations. Actual parsed annotated groups must preserve
///   annotation order while external empty arrays, null and object payloads plus last-annotation
///   deletion refuse.
/// State: [talkbank-parser-tests-tier-construction-corpus-state]
/// Concurrency: [talkbank-parser-tests-tier-construction-corpus-isolation]
#[test]
fn reference_scoped_annotations_require_nonempty_constructor_and_wire_admission() {
    use talkbank_model::model::{AnnotatedContentAnnotations, UtteranceContent};
    use talkbank_parser_tests::repo_paths::workspace_root;

    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/annotation/groups-regular.cha"),
    )
    .expect("annotated group reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
    let mut witnessed = 0;
    for utterance in file.utterances() {
        for item in &utterance.main.content.content {
            if let UtteranceContent::AnnotatedGroup(group) = item {
                let original = &group.scoped_annotations;
                let owned: Vec<_> = original.clone().into_iter().collect();
                let admitted = AnnotatedContentAnnotations::try_from(owned)
                    .expect("source-backed nonempty annotations");
                assert_eq!(
                    &admitted, original,
                    "ordered payload survives ownership transfer"
                );
                let wire = serde_json::to_value(&admitted).expect("annotations JSON");
                let restored: AnnotatedContentAnnotations =
                    serde_json::from_value(wire).expect("nonempty annotation import");
                assert!(restored.semantic_eq(original));
                witnessed += 1;
            }
        }
    }
    assert!(witnessed > 0, "actual annotated group required");
    let error = AnnotatedContentAnnotations::try_from(Vec::new())
        .expect_err("last annotation deletion cannot retain an annotated wrapper");
    assert_eq!(
        error.to_string(),
        "an annotated construct must carry at least one scoped annotation"
    );
    for invalid in [
        serde_json::json!([]),
        serde_json::json!(null),
        serde_json::json!({}),
    ] {
        assert!(serde_json::from_value::<AnnotatedContentAnnotations>(invalid).is_err());
    }
}

/// Header text adapters preserve each parsed field without promising semantic
/// admission. Concrete type witnesses keep shared macro coverage nonvacuous.
/// Guards: Header adapters preserve each concrete lexical payload
/// Kind: wire
/// Not a type: ErrorFreeChatFile retains immutable parser admission while construction APIs produce
///   independent raw drafts. Nonempty annotation owners refuse invalid construction at their edge.
///   Structured tier collections retain their variants, and borrowed payload inspection replaces
///   throwaway flattened string allocations. All 23 canonical header payload types must preserve
///   exact borrowed and owned spelling while each concrete deserializer refuses its malformed
///   scalar and container controls.
/// State: [talkbank-parser-tests-tier-construction-corpus-state]
/// Concurrency: [talkbank-parser-tests-tier-construction-corpus-isolation]
#[test]
fn reference_header_text_adapters_preserve_authored_payloads() {
    use talkbank_model::model::{Header, Line};
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut witnessed = std::collections::BTreeSet::new();
    macro_rules! check {
        ($kind:ident, $value:expr) => {{
            let value = $value;
            let text = value.as_str();
            assert_lexical_adapters(value, text);
            for rebuilt in [
                talkbank_model::model::$kind::new(text),
                talkbank_model::model::$kind::new(text.to_owned()),
            ] {
                assert_eq!(&rebuilt, value);
                assert_eq!(rebuilt.to_chat_string(), text);
            }
            if witnessed.insert(stringify!($kind)) {
                for invalid in [
                    serde_json::json!(null),
                    serde_json::json!(true),
                    serde_json::json!(1),
                    serde_json::json!([]),
                    serde_json::json!({}),
                ] {
                    assert!(
                        serde_json::from_value::<talkbank_model::model::$kind>(invalid).is_err()
                    );
                }
            }
        }};
    }
    // A header payload that is nonempty by construction: rebuilt through
    // its checked constructor, and refused empty on every route in.
    macro_rules! check_non_empty {
        ($kind:ident, $value:expr) => {{
            let value = $value;
            let text = value.as_str();
            assert_lexical_adapters(value, text);
            for rebuilt in [
                talkbank_model::model::$kind::try_new(text).expect("nonempty payload"),
                talkbank_model::model::$kind::try_new(text.to_owned()).expect("nonempty payload"),
            ] {
                assert_eq!(&rebuilt, value);
                assert_eq!(rebuilt.to_chat_string(), text);
            }
            if witnessed.insert(stringify!($kind)) {
                assert!(talkbank_model::model::$kind::try_new("").is_err());
                for invalid in [
                    serde_json::json!(""),
                    serde_json::json!(null),
                    serde_json::json!(true),
                    serde_json::json!(1),
                    serde_json::json!([]),
                    serde_json::json!({}),
                ] {
                    assert!(
                        serde_json::from_value::<talkbank_model::model::$kind>(invalid).is_err()
                    );
                }
            }
        }};
    }
    // A one-word `@Participants` value (E554): rebuilt through its checked
    // constructor, and refused on every route in when it is empty or holds
    // a space, tab, comma or line break.
    macro_rules! check_word {
        ($kind:ident, $value:expr) => {{
            let value = $value;
            let text = value.as_str();
            assert_lexical_adapters(value, text);
            for rebuilt in [
                talkbank_model::model::$kind::new(text).expect("one word"),
                talkbank_model::model::$kind::new(text.to_owned()).expect("one word"),
            ] {
                assert_eq!(&rebuilt, value);
                assert_eq!(rebuilt.to_chat_string(), text);
            }
            if witnessed.insert(stringify!($kind)) {
                for invalid in [
                    "",
                    " \t",
                    "Alex Marie",
                    "Alex, MOT Mother",
                    "Alex\r@End",
                    "Alex\n@End",
                    "Alex\tMarie",
                ] {
                    assert!(
                        talkbank_model::model::$kind::new(invalid).is_err(),
                        "{invalid:?}"
                    );
                    assert!(
                        serde_json::from_value::<talkbank_model::model::$kind>(serde_json::json!(
                            invalid
                        ))
                        .is_err(),
                        "{invalid:?}"
                    );
                }
                for invalid in [
                    serde_json::json!(null),
                    serde_json::json!(true),
                    serde_json::json!(1),
                    serde_json::json!([]),
                    serde_json::json!({}),
                ] {
                    assert!(
                        serde_json::from_value::<talkbank_model::model::$kind>(invalid).is_err()
                    );
                }
            }
        }};
    }
    // A role is a closed vocabulary with a kept unsupported spelling: it
    // reads back from its own text through the one admission, writes that
    // text, and JSON refuses an empty or non-string role.
    macro_rules! check_role {
        ($value:expr) => {{
            use talkbank_model::model::ParticipantRole;
            let value: &ParticipantRole = $value;
            let text = value.as_str();
            assert_eq!(value.to_string(), text);
            assert_eq!(value.to_chat_string(), text);
            {
                let rebuilt = ParticipantRole::try_new(text).expect("nonempty role");
                assert_eq!(&rebuilt, value);
                let wire = serde_json::to_value(&rebuilt).expect("role JSON");
                assert_eq!(wire, serde_json::Value::String(text.to_owned()));
                assert_eq!(
                    serde_json::from_value::<ParticipantRole>(wire).expect("role JSON"),
                    rebuilt
                );
            }
            if witnessed.insert("ParticipantRole") {
                for invalid in [
                    serde_json::json!(""),
                    serde_json::json!(null),
                    serde_json::json!(true),
                    serde_json::json!(1),
                    serde_json::json!([]),
                    serde_json::json!({}),
                ] {
                    assert!(serde_json::from_value::<ParticipantRole>(invalid).is_err());
                }
            }
        }};
    }
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for line in file.lines() {
            let Line::Header(header) = line else {
                continue;
            };
            match header.as_ref() {
                Header::Participants { entries } => {
                    for entry in entries {
                        if let Some(name) = entry.name() {
                            check_word!(ParticipantName, name);
                        }
                        if let Some(role) = entry.role() {
                            check_role!(role);
                        }
                    }
                }
                Header::ID(id) => {
                    check!(
                        CorpusName,
                        id.corpus
                            .written()
                            .expect("a reference @ID writes its corpus")
                    );
                    check_role!(id.role.written().expect("a reference @ID writes its role"));
                    if let Some(group) = &id.group {
                        check!(GroupName, group);
                    }
                    if let Some(education) = &id.education {
                        check!(EducationDescription, education);
                    }
                    if let Some(custom) = &id.custom_field {
                        check!(CustomIdField, custom);
                    }
                }
                Header::Pid { pid } => check_non_empty!(PidValue, pid),
                Header::Situation { text } => check_non_empty!(SituationDescription, text),
                Header::BeginGem { label: Some(label) }
                | Header::EndGem { label: Some(label) }
                | Header::LazyGem { label: Some(label) } => check_non_empty!(GemLabel, label),
                Header::TapeLocation { location } => {
                    check_non_empty!(TapeLocationDescription, location)
                }
                Header::Location { location } => check_non_empty!(LocationDescription, location),
                Header::RoomLayout { layout } => check_non_empty!(RoomLayoutDescription, layout),
                Header::Birthplace { place, .. } => check_non_empty!(BirthplaceDescription, place),
                Header::Transcriber { transcriber } => {
                    check_non_empty!(TranscriberName, transcriber)
                }
                Header::Warning { text } => check_non_empty!(WarningText, text),
                Header::Activities { activities } => {
                    check_non_empty!(ActivitiesDescription, activities)
                }
                Header::Bck { bck } => check_non_empty!(BackgroundDescription, bck),
                Header::Page { page } => {
                    assert_lexical_adapters(page, page.as_str());
                    assert_eq!(
                        talkbank_model::model::PageNumber::new(page.as_str()).unwrap(),
                        *page
                    );
                    witnessed.insert("PageNumber");
                }
                Header::Videos { videos } => check_non_empty!(VideoSpec, videos),
                Header::T { text } => check_non_empty!(TDescription, text),
                Header::Font { font } => check_non_empty!(FontSpec, font),
                Header::Window { geometry } => check_non_empty!(WindowGeometry, geometry),
                Header::ColorWords { colors } => check_non_empty!(ColorWordList, colors),
                // Structured payloads have separate admission contracts.
                Header::Utf8
                | Header::Begin
                | Header::End
                | Header::Languages { .. }
                | Header::UnparsedLanguages(_)
                | Header::UnparsedParticipants(_)
                | Header::UnparsedID(_)
                | Header::EmptyContent(_)
                | Header::Date { .. }
                | Header::Comment { .. }
                | Header::Media(_)
                | Header::Types(_)
                | Header::BeginGem { .. }
                | Header::EndGem { .. }
                | Header::LazyGem { .. }
                | Header::Number { .. }
                | Header::RecordingQuality { .. }
                | Header::Transcription { .. }
                | Header::NewEpisode
                | Header::TimeDuration { .. }
                | Header::TimeStart { .. }
                | Header::Birth { .. }
                | Header::L1Of { .. }
                | Header::Blank
                | Header::Unknown { .. }
                | Header::Options { .. } => {}
            }
        }
    }
    assert_eq!(
        witnessed,
        [
            "ParticipantName",
            "ParticipantRole",
            "CorpusName",
            "GroupName",
            "EducationDescription",
            "CustomIdField",
            "PidValue",
            "SituationDescription",
            "GemLabel",
            "TapeLocationDescription",
            "LocationDescription",
            "RoomLayoutDescription",
            "BirthplaceDescription",
            "TranscriberName",
            "WarningText",
            "ActivitiesDescription",
            "BackgroundDescription",
            "PageNumber",
            "VideoSpec",
            "TDescription",
            "FontSpec",
            "WindowGeometry",
            "ColorWordList",
        ]
        .into_iter()
        .collect()
    );
}

/// The SES reference control must remain fully admitted, not merely parseable
/// through a generic header token or represented by a skipped test glob.
/// Guards: the SES vocabulary preserves every authored field and canonical CHAT output
/// Kind: transcript
/// Not a type: The SES domain representation restricts values, while parsing and serialization must still preserve the exact eight supplied ID field spellings and their order.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_ses_vocabulary_preserves_all_authored_fields() {
    use talkbank_model::model::{Header, Line};
    use talkbank_model::{NullErrorSink, TranscriptName};
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/reference/core/headers-ses-vocabulary.cha"
    ));
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(source)).expect("clean reference parsing");
    let proof = file
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::Anonymous,
        )
        .expect("the whole reference model must validate");
    let values: Vec<_> = proof
        .document()
        .lines()
        .iter()
        .filter_map(|line| {
            let Line::Header(header) = line else {
                return None;
            };
            let Header::ID(id) = header.as_ref() else {
                return None;
            };
            Some(
                id.ses
                    .as_ref()
                    .expect("authored SES field")
                    .to_chat_string(),
            )
        })
        .collect();
    assert_eq!(
        values,
        [
            "White,UC",
            "Black,MC",
            "Asian,WC",
            "Latino,LI",
            "Pacific",
            "Native",
            "Multiple",
            "Unknown"
        ]
    );
    assert_eq!(proof.to_chat_string(), source);
}

/// Structured header imports preserve field order and refuse wrong JSON types
/// instead of stringifying them into plausible CHAT metadata.
/// Guards: Types headers preserve field order and strict atomic wire admission
/// Kind: wire
/// Not a type: ErrorFreeChatFile retains immutable parser admission while construction APIs produce
///   independent raw drafts. Nonempty annotation owners refuse invalid construction at their edge.
///   Structured tier collections retain their variants, and borrowed payload inspection replaces
///   throwaway flattened string allocations. The long, toyplay and TD control plus 36 malformed
///   field replacements and nine custom tokens must agree between generated schema, native types
///   and serializer.
/// State: [talkbank-parser-tests-tier-construction-corpus-state]
/// Concurrency: [talkbank-parser-tests-tier-construction-corpus-isolation]
#[test]
fn reference_types_header_preserves_fields_and_refuses_nonstring_json() {
    use serde_json::json;
    use talkbank_model::model::{Header, Line, TypesHeader};
    use talkbank_parser_tests::repo_paths::workspace_root;

    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/core/headers-time-and-types.cha"),
    )
    .expect("header reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
    let original = file
        .lines()
        .iter()
        .find_map(|line| {
            if let Line::Header(header) = line
                && let Header::Types(types) = header.as_ref()
            {
                return Some(types);
            }
            None
        })
        .expect("reference Types header");
    assert_eq!(
        [
            original.design.to_string(),
            original.activity.to_string(),
            original.group.to_string()
        ],
        ["long", "toyplay", "TD"],
    );
    let rebuilt = TypesHeader::parse(
        original.design.as_str(),
        original.activity.as_str(),
        original.group.as_str(),
    )
    .expect("reference Types atoms");
    assert_eq!(&rebuilt, original);
    assert_eq!(rebuilt.to_chat_string(), "@Types:\tlong, toyplay, TD");
    let wire = serde_json::to_value(&rebuilt).expect("header JSON");
    assert_eq!(
        wire,
        json!({"design": "long", "activity": "toyplay", "group": "TD"})
    );
    assert_eq!(
        serde_json::from_value::<TypesHeader>(wire.clone()).expect("header JSON roundtrip"),
        rebuilt
    );
    let schema = serde_json::to_value(schemars::schema_for!(TypesHeader)).expect("Types schema");
    let validator = jsonschema::validator_for(&schema).expect("valid Types schema");
    assert!(validator.is_valid(&wire));
    for field in ["design", "activity", "group"] {
        for invalid in [
            json!(null),
            json!(true),
            json!(1),
            json!([]),
            json!({}),
            json!(""),
            json!("toy play"),
            json!("T-D"),
            json!("TDé"),
            json!("TD\n"),
            json!("TD\t"),
            json!("１"),
        ] {
            let mut corrupted = wire.clone();
            corrupted[field] = invalid;
            assert!(
                !validator.is_valid(&corrupted),
                "schema admitted {field}: {corrupted}"
            );
            assert!(
                serde_json::from_value::<TypesHeader>(corrupted).is_err(),
                "{field} must remain a nonempty ASCII alphanumeric atom"
            );
        }
        for custom in ["Custom42", "L2", "0007"] {
            let mut admitted = wire.clone();
            admitted[field] = json!(custom);
            assert!(validator.is_valid(&admitted));
            let decoded =
                serde_json::from_value::<TypesHeader>(admitted.clone()).expect("custom atom");
            assert_eq!(serde_json::to_value(decoded).unwrap(), admitted);
        }
    }
}

/// Guards: Public tier construction preserves actual structured source payloads
/// Kind: contract
/// Not a type: ErrorFreeChatFile retains immutable parser admission while construction APIs produce
///   independent raw drafts. Nonempty annotation owners refuse invalid construction at their edge.
///   Structured tier collections retain their variants, and borrowed payload inspection replaces
///   throwaway flattened string allocations. All supported source-derived builders, append
///   ordering, MOR features, phonology groups, decorations and editing collections must retain
///   exact values while JSON withdraws locations.
/// State: [talkbank-parser-tests-tier-construction-corpus-state]
/// Concurrency: [talkbank-parser-tests-tier-construction-corpus-isolation]
#[test]
fn reference_tiers_preserve_payload_through_public_construction_and_json() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut witnessed = [false; 8];
    let mut morphology_witnesses = 0;
    let mut phonology_witnesses = [0usize; 2];
    let mut phonology_shapes = [0usize; 2];
    let mut appender_witnesses = [false; 4];
    let mut lexical_witnesses = [0usize; 5];
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for utterance in file.utterances() {
            use talkbank_model::alignment::helpers::{ContentItem, walk_content};
            walk_content(&utterance.main.content.content, None, &mut |item| {
                // This adapter contract selects nonvocal labels only.
                let (label, family) = if let ContentItem::NonvocalBegin(value) = item {
                    (&value.label, 2)
                } else if let ContentItem::NonvocalEnd(value) = item {
                    (&value.label, 3)
                } else if let ContentItem::NonvocalSimple(value) = item {
                    (&value.label, 4)
                } else {
                    return;
                };
                assert_lexical_adapters(label, label.as_str());
                // Importers may construct from borrowed or owned payloads;
                // neither path may normalize the authored nonvocal label.
                for rebuilt in [
                    talkbank_model::model::NonvocalLabel::new(label.as_str()).unwrap(),
                    talkbank_model::model::NonvocalLabel::try_from(label.as_str().to_owned())
                        .unwrap(),
                ] {
                    assert_eq!(&rebuilt, label);
                    assert_eq!(rebuilt.to_chat_string(), label.as_str());
                }
                lexical_witnesses[family] += 1;
            });
            // Reassemble parsed payloads in source order. This is ordinary
            // model construction, not transfer of a validation certificate.
            let assembled = utterance.dependent_tiers.iter().fold(
                talkbank_model::model::Utterance::new(utterance.main.clone()),
                |draft, dependent| draft.add_dependent_tier(dependent.tier.clone()),
            );
            assert_eq!(
                assembled.dependent_tiers.len(),
                utterance.dependent_tiers.len()
            );
            for (actual, original) in assembled
                .dependent_tiers
                .iter()
                .zip(&utterance.dependent_tiers)
            {
                assert!(actual.tier.semantic_eq(&original.tier));
                assert_eq!(actual.tier.to_chat_string(), original.tier.to_chat_string());
            }
            assert!(assembled.main.semantic_eq(&utterance.main));

            // The four convenience appenders are projections, deliberately
            // excluding other tier families. Check call order explicitly.
            let mut projected = talkbank_model::model::Utterance::new(utterance.main.clone());
            let mut expected_tiers = Vec::new();
            if let Some(tier) = utterance.mor_tier() {
                projected =
                    projected.add_dependent_tier(talkbank_model::DependentTier::Mor(tier.clone()));
                expected_tiers.push(talkbank_model::model::DependentTier::Mor(tier.clone()));
                appender_witnesses[0] = true;
            }
            if let Some(tier) = utterance.gra_tier() {
                let labels: std::collections::HashSet<_> = tier
                    .relations()
                    .iter()
                    .map(|relation| relation.relation().clone())
                    .collect();
                for relation in tier.relations() {
                    let label = relation.relation();
                    assert_lexical_adapters(label, label.as_str());
                    let borrowed: &str = std::borrow::Borrow::borrow(label);
                    assert_eq!(borrowed, label.as_str());
                    assert!(
                        labels.contains(label.as_str()),
                        "borrowed lookup preserves label identity"
                    );
                    lexical_witnesses[0] += 1;
                }
                projected =
                    projected.add_dependent_tier(talkbank_model::DependentTier::Gra(tier.clone()));
                expected_tiers.push(talkbank_model::model::DependentTier::Gra(tier.clone()));
                appender_witnesses[1] = true;
            }
            if let Some(tier) = utterance.sin_tier() {
                projected =
                    projected.add_dependent_tier(talkbank_model::DependentTier::Sin(tier.clone()));
                expected_tiers.push(talkbank_model::model::DependentTier::Sin(tier.clone()));
                appender_witnesses[2] = true;
            }
            for dependent in &utterance.dependent_tiers {
                if let talkbank_model::model::DependentTier::Com(tier) = &dependent.tier {
                    projected = projected
                        .add_dependent_tier(talkbank_model::DependentTier::Com(tier.clone()));
                    expected_tiers.push(talkbank_model::model::DependentTier::Com(tier.clone()));
                    appender_witnesses[3] = true;
                }
            }
            assert_eq!(projected.dependent_tiers.len(), expected_tiers.len());
            for (actual, expected) in projected.dependent_tiers.iter().zip(expected_tiers) {
                assert_eq!(
                    actual.tier, expected,
                    "append order and payload are retained"
                );
            }
            for dependent in &utterance.dependent_tiers {
                use talkbank_model::model::{DependentTier, PhoItem, PhoTier};
                // This contract covers only phonological tiers.
                let (original, rebuilt, family) = if let DependentTier::Pho(tier) = &dependent.tier
                {
                    (
                        tier,
                        PhoTier::new(talkbank_model::Location::Unlocated, tier.items.to_vec()),
                        0,
                    )
                } else if let DependentTier::Mod(tier) = &dependent.tier {
                    (
                        tier,
                        PhoTier::new(talkbank_model::Location::Unlocated, tier.items.to_vec()),
                        1,
                    )
                } else {
                    continue;
                };
                assert_eq!(rebuilt.location, talkbank_model::Location::Unlocated);
                assert_eq!(rebuilt.len(), original.items.len());
                assert_eq!(rebuilt.is_empty(), original.items.is_empty());
                assert_eq!(rebuilt.to_content(), original.to_content());
                for item in original.items.iter() {
                    match item {
                        PhoItem::Word(word) => {
                            assert_pho_word_adapters(word);
                            lexical_witnesses[1] += 1;
                        }
                        PhoItem::Group(words) => {
                            for word in words.words().iter() {
                                assert_pho_word_adapters(word);
                                lexical_witnesses[1] += 1;
                            }
                        }
                    }
                }
                let first_group = original.items.iter().find_map(|item| match item {
                    PhoItem::Word(_) => None,
                    PhoItem::Group(group) => Some(group),
                });
                match first_group {
                    None => phonology_shapes[0] += 1,
                    Some(_) => {
                        // A group has no lossless flat-token projection.
                        // Retain the structured constructor result above.
                        phonology_shapes[1] += 1;
                    }
                }
                // Constructed at the parsed location, the tier IS the parsed tier.
                let bound = PhoTier::new(original.location, original.items.to_vec());
                assert_eq!(&bound, original);
                let decoded: PhoTier =
                    serde_json::from_value(serde_json::to_value(&bound).expect("phonology JSON"))
                        .expect("reconstruct phonology");
                assert_eq!(decoded.location, talkbank_model::Location::Unlocated);
                assert!(decoded.semantic_eq(original));
                assert_eq!(decoded.to_content(), original.to_content());
                phonology_witnesses[family] += 1;
            }
            if let Some(mor) = utterance.mor_tier() {
                let rebuilt = talkbank_model::model::MorTier::new_mor(
                    talkbank_model::Location::Unlocated,
                    mor.items().to_vec(),
                    mor.terminator.clone(),
                );
                assert_eq!(
                    rebuilt.location,
                    talkbank_model::Location::Unlocated,
                    "construction does not invent provenance"
                );
                assert!(rebuilt.semantic_eq(mor));
                assert_eq!(rebuilt.to_chat(), mor.to_chat());
                assert_eq!(rebuilt.to_content(), mor.to_content());
                let bound = talkbank_model::model::MorTier::new_mor(
                    mor.location,
                    mor.items().to_vec(),
                    mor.terminator.clone(),
                );
                assert_eq!(
                    &bound, mor,
                    "unchanged morphology constructed at its original location is the original"
                );
                let decoded: talkbank_model::model::MorTier =
                    serde_json::from_value(serde_json::to_value(&bound).expect("morphology JSON"))
                        .expect("reconstruct morphology");
                assert_eq!(decoded.location, talkbank_model::Location::Unlocated);
                assert!(decoded.semantic_eq(mor));
                assert_eq!(decoded.to_chat(), mor.to_chat());
                morphology_witnesses += 1;
            }
            let expected = &utterance.main;
            let payload = &expected.content;
            if fixture.path().ends_with("content/language-switching.cha")
                && !payload.linkers.is_empty()
                && payload.language_code.is_some()
            {
                witnessed[7] = true;
                assert_eq!(
                    payload.to_content_string(),
                    "+^ [- zho] 我 要 吃 .",
                    "authored linker/precode interaction retains its separating space"
                );
            }
            // Editor staging is an ordinary model, not a validation proof.
            // Moving typed collections must preserve order and every item.
            let items: Vec<_> = payload.content.clone().into_iter().collect();
            let split = items.len() / 2;
            let mut joined = TierContentItems::new(items[..split].to_vec());
            joined.append(TierContentItems::new(items[split..].to_vec()));
            assert_eq!(joined, payload.content);
            let mut undo = joined.clone();
            for expected_item in items.iter().rev() {
                assert_eq!(undo.pop().as_ref(), Some(expected_item));
            }
            assert!(undo.is_empty());
            assert_eq!(
                undo.pop(),
                None,
                "exhausted undo stack cannot manufacture an item"
            );
            let direct = TierContent::new(talkbank_model::Location::Unlocated, items);
            let mut content = TierContent::new(talkbank_model::Location::Unlocated, Vec::new());
            assert_eq!(
                content.to_content_string(),
                "",
                "empty editing draft has no invented text"
            );
            content.content = joined;
            assert_eq!(
                content, direct,
                "draft population agrees with direct construction"
            );
            content = content
                .with_linkers(payload.linkers.clone().into_iter().collect())
                .with_postcodes(payload.postcodes.clone().into_iter().collect());
            let mut main = MainTier::new(
                talkbank_model::MainTierLocations::UNLOCATED,
                expected.speaker.clone(),
                payload.content.to_vec(),
                payload.terminator.clone(),
            );
            assert_eq!(
                (main.location, main.speaker_location, content.location),
                (
                    talkbank_model::Location::Unlocated,
                    talkbank_model::Location::Unlocated,
                    talkbank_model::Location::Unlocated
                ),
                "construction does not invent provenance"
            );
            for linker in &payload.linkers {
                main = main.with_linker(*linker);
                witnessed[0] = true;
            }
            for postcode in &payload.postcodes {
                main = main.with_postcode(postcode.clone());
                witnessed[1] = true;
            }
            if let Some(code) = &payload.language_code {
                content = content.with_language_code(code.clone());
                main = main.with_language_code(code.clone());
                witnessed[2] = true;
            }
            if let Some(terminator) = &payload.terminator {
                content = content.with_terminator(terminator.clone());
                witnessed[3] = true;
            }
            if let Some(bullet) = &payload.bullet {
                content = content.with_bullet(bullet.clone());
                main = main.with_bullet(bullet.clone());
                witnessed[4] = true;
            }
            // Copy only provenance belonging to this unchanged parsed payload:
            // the content region's location, and the precode's (carried inside it).
            if let talkbank_model::Location::Located(_) = payload.location {
                content.location = payload.location;
                main.content.location = payload.location;
                witnessed[5] = true;
            }
            if payload.language_code.as_ref().is_some_and(|precode| {
                matches!(precode.location, talkbank_model::Location::Located(_))
            }) {
                witnessed[6] = true;
            }
            main.location = expected.location;
            main.speaker_location = expected.speaker_location;
            assert_eq!(&content, payload, "{}", fixture.path().display());
            assert_eq!(&main, expected, "{}", fixture.path().display());
            assert_eq!(content.to_content_string(), payload.to_content_string());
            assert_eq!(main.to_chat(), expected.to_chat_string());

            // Whole-list replacement and incremental construction must agree.
            let replaced = main
                .with_linkers(payload.linkers.to_vec())
                .with_postcodes(payload.postcodes.to_vec());
            assert_eq!(&replaced, expected, "{}", fixture.path().display());
            let reconstructed: MainTier =
                serde_json::from_str(&serde_json::to_string(&replaced).expect("serialize model"))
                    .expect("reconstruct model");
            assert!(
                reconstructed.semantic_eq(expected),
                "{}",
                fixture.path().display()
            );
            assert_eq!(reconstructed.to_chat(), expected.to_chat_string());
            assert_eq!(
                (
                    reconstructed.location,
                    reconstructed.speaker_location,
                    reconstructed.content.location,
                ),
                (
                    talkbank_model::Location::Unlocated,
                    talkbank_model::Location::Unlocated,
                    talkbank_model::Location::Unlocated
                ),
                "JSON readback carries no source location"
            );
        }
    }
    assert_eq!(
        witnessed, [true; 8],
        "reference witnesses: linker, postcode, language, terminator, bullet, content span, language span, linker/precode interaction"
    );
    assert_eq!(
        appender_witnesses, [true; 4],
        "reference witnesses for each public appender"
    );
    assert!(
        morphology_witnesses > 0,
        "reference morphology must exercise construction"
    );
    assert!(
        lexical_witnesses.into_iter().all(|count| count > 0),
        "relation, phonology and all three nonvocal forms need lexical witnesses: {lexical_witnesses:?}"
    );
    assert!(
        phonology_witnesses.into_iter().all(|count| count > 0),
        "observed and model phonology need reference witnesses: {phonology_witnesses:?}"
    );
    assert!(
        phonology_shapes.into_iter().all(|count| count > 0),
        "plain and grouped phonology need reference witnesses: {phonology_shapes:?}"
    );
}
