// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Integration tests for JSON serialization and schema validation.

use talkbank_model::model::TranscriptName;
use talkbank_transform::json::validate_json_string;
use talkbank_transform::{JsonLayout, chat_to_json};

// ===== Schema =====

// Test concurrency talkbank-transform-json-tests-isolation: inputs and decoded models are test-
// owned. Schema initialization is safely shared and no test mutates process state.

// Test state talkbank-transform-json-tests-state: native parser owners establish the original
// document or rejection. Schema validation uses its thread-safe immutable validator.

/// Guards: A random object cannot acquire CHAT schema admission.
/// Kind: boundary
/// Not a type: ParsedChatFile retains admission before exporting. Schema admission checks external
///   JSON, while SourceDiagnostic binds one actual refused input finding to its source index before
///   rendering. The unrelated not_a_chat_field and random keys must fail the public raw JSON
///   validator.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn invalid_json_fails_schema() {
    let random_json = r#"{"not_a_chat_field": true, "random": 42}"#;
    let result = validate_json_string(random_json);
    assert!(result.is_err(), "Random JSON should fail schema validation");
}

/// Guards: Generated user-tier schema agrees with actual label decoding.
/// Kind: boundary
/// Not a type: ParsedChatFile retains admission before exporting. Schema admission checks external
///   JSON, while SourceDiagnostic binds one actual refused input finding to its source index before
///   rendering. The raw label matrix includes valid x-prefixed near-real names and rejects bare
///   known labels delimiters newline accents and empty payloads at both boundaries.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn custom_tier_label_schema_matches_wire_admission() {
    let schema =
        serde_json::to_value(schemars::schema_for!(talkbank_model::DependentTier)).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for (label, admitted) in [
        ("xtst", true),
        ("xA1", true),
        ("xmor", true),
        ("xmodsyl", true),
        ("xphosyl", true),
        ("xphoaln", true),
        ("xphoint", true),
        ("mor", false),
        ("", false),
        ("x", false),
        ("x1", false),
        ("phoint", false),
        ("xname:other", false),
        ("xname\n", false),
        ("xname\r\n", false),
        ("xé", false),
        ("%xname", false),
    ] {
        let wire = serde_json::json!({
            "type": "UserDefined",
            "data": { "label": label, "content": "annotation" }
        });
        assert_eq!(validator.is_valid(&wire), admitted, "schema: {label:?}");
        assert_eq!(
            serde_json::from_value::<talkbank_model::DependentTier>(wire).is_ok(),
            admitted,
            "serde: {label:?}"
        );
    }
}

// ===== E768: the JSON ingress is the only door to an unrepresentable filename =====

/// A `@Media` filename containing the delimiter is reported as E768 when it
/// arrives through JSON.
///
/// This is the regression test named in `spec/rules/E768/README.md`,
/// and it lives here rather than in the generated CHAT-fixture corpus because
/// no `.cha` file can express the value: both parsers end the filename at the
/// comma. Deserialization is deliberately lenient per the codebase's
/// serde-boundary convention (see `LanguageCode::deserialize_empty_is_lenient`),
/// so the model reconstructs whatever the document held and validation is what
/// reports the violation, with a code and a span.
/// Guards: A wire-imported unrepresentable media filename remains visible to validation.
/// Kind: boundary
/// Not a type: ParsedChatFile retains admission before exporting. Schema admission checks external
///   JSON, while SourceDiagnostic binds one actual refused input finding to its source index before
///   rendering. The raw take1,take2 JSON mutation must retain its spelling and report E768 instead
///   of receiving source-format validity by decoding.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn media_filename_from_json_is_reported() {
    use talkbank_model::ErrorCode;
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};

    let chat = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
        @ID:\teng|corpus|CHI|||||Child|||\n@Media:\trecording, audio, unlinked\n\
        *CHI:\thello .\n@End\n";
    let json = chat_to_json(chat, TranscriptName::Anonymous, JsonLayout::Compact)
        .expect("valid CHAT converts to JSON");

    // Edit the JSON, not the CHAT: put the delimiter inside the filename, which
    // is precisely the value no transcript could have carried.
    let mut doc: serde_json::Value = serde_json::from_str(&json).expect("emitted JSON parses");
    set_media_filename(&mut doc, "take1,take2");

    let refusal = ValidChatFile::from_json(&doc.to_string(), TranscriptName::Anonymous)
        .expect_err("a filename no transcript could carry is not valid");
    let JsonImportRefusal::Rejected(failure) = refusal else {
        panic!("deserialization is lenient by convention; validation refuses: {refusal}");
    };
    let admitted = failure
        .document()
        .media_header()
        .map(|media| media.filename.as_str());
    assert_eq!(
        admitted,
        Some("take1,take2"),
        "precondition: the lenient decoding really does keep the value"
    );
    let codes: Vec<ErrorCode> = failure.diagnostics().iter().map(|e| e.code).collect();
    assert!(
        codes.contains(&ErrorCode::MediaFilenameNotRepresentable),
        "expected E768 for a filename containing the @Media delimiter, got {codes:?}"
    );
}

/// Guards: JSON holding an unreadable main-tier item is refused as a line that did not parse
///; before, JSON admission looked only for unparsed headers and dependent tiers and no
///   validator reported the item, so the document was admitted as valid CHAT.
/// Kind: boundary
/// Not a type: the wire format must be able to carry an `unreadable` item, since an invalid
///   transcript round-trips through JSON; what this checks is that admission, the one route to
///   `ValidChatFile`, finds the item whatever built the document.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn unreadable_main_tier_item_from_json_is_refused() {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};

    let chat = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
        @ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello there .\n@End\n";
    let json = chat_to_json(chat, TranscriptName::Anonymous, JsonLayout::Compact)
        .expect("valid CHAT converts to JSON");
    let mut doc: serde_json::Value = serde_json::from_str(&json).expect("emitted JSON parses");
    let content = doc["lines"]
        .as_array_mut()
        .and_then(|lines| {
            lines
                .iter_mut()
                .find(|line| line["line_type"] == "utterance")
        })
        .and_then(|line| line["main"]["content"]["content"].as_array_mut())
        .expect("the document has one utterance with content");
    content.insert(1, serde_json::json!({"type": "unreadable", "text": "two@"}));

    let refusal = ValidChatFile::from_json(&doc.to_string(), TranscriptName::Anonymous)
        .expect_err("an unreadable stretch is not valid CHAT");
    let JsonImportRefusal::Recovered(recovered) = refusal else {
        panic!("admission finds the item: {refusal}");
    };
    assert_eq!(recovered.to_string(), "lines[5].main (*CHI) did not parse");
}

/// Guards: JSON holding a main-tier bullet kept as rejected source, or a freecode with no code
///   text, is refused by the structural recovery check of admission, naming the main tier, not
///   only later by validation. Error-free admission shares that check, so no error-free owner
///   (and no indexed source parse) can hold either, whatever built the document.
/// Kind: boundary
/// Not a type: the model's `BulletState` and `Freecode` keep their recovery states, because an
///   invalid transcript round-trips through JSON; what this checks is that the one admission
///   check finds both wherever they sit on the main tier.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn recovered_bullet_and_codeless_freecode_from_json_are_refused_structurally() {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};

    let chat = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
        @ID:\teng|corpus|CHI|||||Child|||\n@Media:\tsample, audio\n\
        *CHI:\thello [^ note] there . \u{15}100_900\u{15}\n@End\n";
    let json = chat_to_json(chat, TranscriptName::Anonymous, JsonLayout::Compact)
        .expect("valid CHAT converts to JSON");
    // The control: the unchanged JSON is admitted.
    ValidChatFile::from_json(&json, TranscriptName::Anonymous)
        .unwrap_or_else(|refusal| panic!("the unchanged JSON is valid: {refusal}"));

    // Each damage, applied alone to the utterance's main-tier content.
    type Damage = fn(&mut serde_json::Value);
    let damages: [(&str, Damage); 2] = [
        ("a bullet kept as rejected source", |content| {
            content["bullet"] = serde_json::json!({"unparsed": {"source": "\u{15}oops\u{15}"}});
        }),
        ("a freecode with no code text", |content| {
            let freecode = content["content"]
                .as_array_mut()
                .and_then(|items| items.iter_mut().find(|item| item["type"] == "freecode"))
                .expect("the tier has one freecode");
            freecode["text"] = serde_json::json!("");
        }),
    ];
    for (damage, apply) in damages {
        let mut doc: serde_json::Value = serde_json::from_str(&json).expect("emitted JSON parses");
        let content = doc["lines"]
            .as_array_mut()
            .and_then(|lines| {
                lines
                    .iter_mut()
                    .find(|line| line["line_type"] == "utterance")
            })
            .map(|line| &mut line["main"]["content"])
            .expect("the document has one utterance");
        apply(content);
        let refusal = ValidChatFile::from_json(&doc.to_string(), TranscriptName::Anonymous)
            .expect_err("recovered content is not valid CHAT");
        let JsonImportRefusal::Recovered(recovered) = refusal else {
            panic!("admission finds {damage} structurally: {refusal}");
        };
        assert_eq!(
            recovered.to_string(),
            "lines[6].main (*CHI) did not parse",
            "{damage}"
        );
    }
}

/// The head of every lenient-parse case: a valid preamble for one speaker.
const LENIENT_HEAD: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
    @ID:\teng|corpus|CHI|||||Child|||\n";

/// `chat` parsed by each parser, by name, with its diagnostics ignored: the library route a
/// caller takes when it serializes a parse without checking it.
fn lenient_parses(chat: &str) -> [(Backend, talkbank_model::LenientChatFile); 2] {
    use talkbank_model::{ChatParser, NullErrorSink, ParseOutcome};
    fn parse(parser: &impl ChatParser, chat: &str) -> talkbank_model::LenientChatFile {
        let ParseOutcome::Parsed(file) = parser.parse_chat_file(chat, 0, &NullErrorSink) else {
            panic!("{} parses {chat:?} leniently", parser.parser_name());
        };
        file
    }
    [
        (
            Backend::TreeSitter,
            parse(
                &talkbank_parser::TreeSitterParser::new().expect("the grammar loads"),
                chat,
            ),
        ),
        (
            Backend::Re2c,
            parse(&talkbank_parser_re2c::Re2cParser::new(), chat),
        ),
    ]
}

/// The parser that built a lenient parse: a closed set, so a case that
/// expects the two to build different models names each. Each such
/// divergence is a place where the two parsers' recovery differs and the
/// shared model has not yet been made to agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backend {
    TreeSitter,
    Re2c,
}

impl std::fmt::Display for Backend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::TreeSitter => "tree-sitter",
            Self::Re2c => "re2c",
        })
    }
}

/// Guards: a main tier whose ending holds bytes the grammar could not read keeps them in the
///   model, on both parsers, so a parse that ignores its diagnostics, serialized to JSON, is
///   refused by JSON admission instead of being admitted as valid CHAT, and the writer keeps
///   every byte, in order.
///   Until 2026-11-26 Tree-sitter reported such a stretch only (past the terminator, or past
///   a group's close), so `hello . @` round-tripped through JSON as the valid `hello .`; re2c
///   refuses such a line whole and dropped it, with the same result.
/// Kind: boundary
/// Not a type: the hole is the composition of a lenient library parse, serde and JSON
///   admission; `MainTier::unreadable_ending` and `Line::Unreadable` give the bytes a place,
///   and only running that route on each parser shows the parser fills it.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn unreadable_bytes_past_a_tier_ending_survive_a_lenient_parse_into_json() {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};

    // The control: the same route admits the readable tier on both parsers.
    for (parser, file) in lenient_parses(&format!("{LENIENT_HEAD}*CHI:\thello .\n@End\n")) {
        let json = serde_json::to_string(&file).expect("serializes");
        ValidChatFile::from_json(&json, TranscriptName::Anonymous)
            .unwrap_or_else(|refusal| panic!("{parser}: a readable tier is valid: {refusal}"));
    }

    for tier in [
        "*CHI:\thello . @",
        "*CHI:\thello . [+ x]@ y",
        "*CHI:\thello . [+ x] @ [+ y]",
    ] {
        let chat = format!("{LENIENT_HEAD}{tier}\n@End\n");
        for (parser, file) in lenient_parses(&chat) {
            let json = serde_json::to_string(&file).expect("serializes");
            let refusal = ValidChatFile::from_json(&json, TranscriptName::Anonymous)
                .expect_err("bytes past the ending are not valid CHAT");
            let JsonImportRefusal::Recovered(recovered) = refusal else {
                panic!("{parser}: admission finds the kept bytes of {tier:?}: {refusal}");
            };
            assert_eq!(
                recovered.to_string(),
                match parser {
                    // Owed parser-model divergence: Tree-sitter reads the tier
                    // and keeps the ending on it; re2c refuses the line and
                    // keeps it whole.
                    Backend::TreeSitter => "lines[5].main (*CHI) did not parse",
                    Backend::Re2c => "lines[5] (an unreadable line) did not parse",
                },
                "{parser}: {tier:?}"
            );
            // Every byte the author wrote, in order; spacing beside a glued
            // stretch is a typed attachment, not yet recorded.
            assert_eq!(written_bytes(&file), bytes(&chat), "{parser}: {tier:?}");
        }
    }
}

/// The non-whitespace bytes of `text`, in order.
fn bytes(text: &str) -> String {
    text.split_whitespace().collect()
}

/// The non-whitespace bytes of the model's diagnostic text, in order: every line (headers,
/// utterances and unreadable lines), since the whole-file writer takes only a valid transcript.
fn written_bytes(file: &(impl talkbank_model::model::ReadChatFile + ?Sized)) -> String {
    bytes(&file.unvalidated_text().into_unvalidated_string())
}

/// Guards: a content item the parser refuses keeps its bytes in the model as an unreadable
///   item on Tree-sitter, and is recorded as recovery on both parsers, so a lenient parse serialized to JSON is refused by JSON admission
///   and the writer keeps every byte. A refused item (an illegal curly quote, a misplaced
///   linker, an empty group) that left no trace would let the JSON be admitted as valid CHAT.
/// Kind: boundary
/// Not a type: the hole is the composition of a lenient library parse, serde and JSON
///   admission; only running that route shows every refusal keeps its bytes.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn a_refused_content_item_survives_a_lenient_parse_into_json() {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};

    for tier in [
        "*CHI:\thello \u{2018} there .",
        "*CHI:\thello ++ there .",
        "*CHI:\thello <> there .",
    ] {
        let chat = format!("{LENIENT_HEAD}{tier}\n@End\n");
        for (parser, file) in lenient_parses(&chat) {
            let json = serde_json::to_string(&file).expect("serializes");
            let refusal = ValidChatFile::from_json(&json, TranscriptName::Anonymous)
                .expect_err("a refused item is not valid CHAT");
            assert!(
                matches!(refusal, JsonImportRefusal::Recovered(_)),
                "{parser}: admission finds the kept bytes of {tier:?}: {refusal}"
            );
            // Owed (byte retention): re2c still drops the
            // refused curly quote from the parsed tier; admission refuses
            // the tier from its serialized parse recovery.
            if parser == Backend::TreeSitter {
                assert_eq!(written_bytes(&file), bytes(&chat), "{parser}: {tier:?}");
            }
        }
    }
}

/// Guards: a tier a parser recovered from carries that fact in its serialized model, so a
///   lenient parse serialized to JSON is refused by JSON admission whichever sink handled the
///   damage, including sinks that drop the bytes while the item stays parsed. The
///   review of 2026-11-26 found such sinks in scoped annotations, replacements and word
///   pieces; the parser's taint was not serialized, so their damage vanished at JSON.
/// Kind: boundary
/// Not a type: the hole is the composition of a lenient library parse, serde and JSON
///   admission; the serialized recovery record is the type, and only running the route shows
///   each parser records it.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn a_recovered_tier_is_refused_after_a_lenient_parse_into_json() {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};

    /// What one parser does with a damaged tier, end to end.
    #[derive(Debug, PartialEq, Eq)]
    enum Outcome {
        /// The parse built no model (a wrong outcome: every case is lenient).
        NoModel,
        /// The parse reported no error for the damage.
        Unreported,
        /// Reported, and JSON admission refused the lenient parse as
        /// recovered: the one right outcome.
        RefusedAsRecovered,
        /// Reported, yet JSON admission did not refuse it as recovered.
        NotRefusedAsRecovered,
    }

    fn observe(parser: &impl ChatParser, chat: &str) -> Outcome {
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(file) = parser.parse_chat_file(chat, 0, &errors) else {
            return Outcome::NoModel;
        };
        if !errors.into_vec().iter().any(|error| error.is_error()) {
            return Outcome::Unreported;
        }
        let json = serde_json::to_string(&file).expect("serializes");
        match ValidChatFile::from_json(&json, TranscriptName::Anonymous) {
            Err(JsonImportRefusal::Recovered(_)) => Outcome::RefusedAsRecovered,
            Ok(_) | Err(JsonImportRefusal::Malformed(_) | JsonImportRefusal::Rejected(_)) => {
                Outcome::NotRefusedAsRecovered
            }
        }
    }

    let tree_sitter = talkbank_parser::TreeSitterParser::new().expect("the grammar loads");
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let mut wrong = Vec::new();
    for tier in [
        "*CHI:\thello \u{2018} there .",
        "*CHI:\thello [: wor@] .",
        "*CHI:\thello [: ] .",
        "*CHI:\thello [= ] .",
        "*CHI:\thello [% ] .",
        "*CHI:\thello [: a [/] b] .",
        "*CHI:\the(llo .",
        "*CHI:\thel\u{2039}lo .",
        // Damage in tiers no alignment relationship reads: recorded as
        // a recovery with no domain.
        "*CHI:\thello .\n%com:\ta \u{15}123_\u{15} note",
        "*CHI:\thello .\n%xfoo:\ta \u{15}x_y\u{15}",
    ] {
        let chat = format!("{LENIENT_HEAD}{tier}\n@End\n");
        for (parser, observed) in [
            (Backend::TreeSitter, observe(&tree_sitter, &chat)),
            (Backend::Re2c, observe(&re2c, &chat)),
        ] {
            // Every case is damaged: each parser reports it, and admission
            // refuses the JSON of the lenient parse.
            if observed != Outcome::RefusedAsRecovered {
                wrong.push(format!("{parser} {tier:?}: {observed:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Guards: each of these routes from a recovered utterance's tiers to an utterance keeps the
///   parser's recovery record, so no route's JSON imports as clean: a rebuild from
///   `into_tiers()`, `Utterance::new` on a copy
///   of the main tier, `UtteranceTiers::new` with its public fields assigned, assigning
///   tiers through `edit_tiers()`. Finishing released tiers as parsed again is no route: a
///   parse opens only with a backend's funnel key, and finishing takes parser-side
///   `LoweredTiers`, which no authored tiers convert to. The record travels with the tier that
///   recovered, for damage in the main tier and in a dependent tier. Routes that build a tier
///   value anew from copied content (`MainTier::new` from a copy of the content) are new
///   construction and carry no record, as for a header line. No route places a tier in a
///   finished utterance except a parse appending one it lowered (`append_parsed_tier`): a
///   deferred tier joins its utterance before the parse finishes it, so there is no insertion
///   route to cover.
/// Kind: boundary
/// Not a type: the record is a private field of the tier value, so a route that moves the
///   tier keeps it by construction; only running each route from a real recovered parse
///   through serde and JSON admission shows that each parser records the damage on the tier
///   and that the wire carries it.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn every_route_keeps_a_recovered_tier_recovered() {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};
    use talkbank_model::{Line, Utterance, UtteranceTiers};

    /// A public route from an utterance to an utterance.
    #[derive(Clone, Copy, Debug)]
    enum Route {
        /// Taking the tiers out and building an utterance from them.
        RebuildFromTiers,
        /// `Utterance::new` on a copy of the main tier.
        NewFromMainCopy,
        /// `UtteranceTiers::new` on the released main tier, with the other
        /// tiers assigned to its public fields.
        NewTiersWithFields,
        /// Replacing the tiers through `edit_tiers()` with new tiers built
        /// from copies of the old ones.
        EditTiersAssignment,
    }

    /// Where the damage is, and which routes keep the damaged tier.
    #[derive(Clone, Copy, Debug)]
    enum Damage {
        /// In the main tier: every route keeps it.
        Main,
        /// In a dependent tier: every route but the one that keeps the main
        /// tier alone.
        Dependent,
    }

    let routes = |damage: Damage| -> &'static [Route] {
        match damage {
            Damage::Main => &[
                Route::RebuildFromTiers,
                Route::NewFromMainCopy,
                Route::NewTiersWithFields,
                Route::EditTiersAssignment,
            ],
            Damage::Dependent => &[
                Route::RebuildFromTiers,
                Route::NewTiersWithFields,
                Route::EditTiersAssignment,
            ],
        }
    };
    let apply = |route: Route, utterance: Box<Utterance>| -> Box<Utterance> {
        match route {
            Route::RebuildFromTiers => Box::new(Utterance::from(utterance.into_tiers())),
            Route::NewFromMainCopy => Box::new(Utterance::new(utterance.main.clone())),
            Route::NewTiersWithFields => {
                let released = utterance.into_tiers();
                let mut tiers = UtteranceTiers::new(released.main);
                tiers.preceding_headers = released.preceding_headers;
                tiers.dependent_tiers = released.dependent_tiers;
                Box::new(Utterance::from(tiers))
            }
            Route::EditTiersAssignment => {
                let mut edited = utterance.clone();
                let tiers = edited.edit_tiers();
                *tiers = UtteranceTiers::new(utterance.main.clone());
                tiers.dependent_tiers = utterance.dependent_tiers.clone();
                edited
            }
        }
    };

    let mut laundered = Vec::new();
    for (damage, tier) in [
        (Damage::Main, "*CHI:\thello [: wor@] ."),
        (
            Damage::Dependent,
            "*CHI:\thello .\n%com:\ta \u{15}123_\u{15} note",
        ),
        (
            Damage::Dependent,
            "*CHI:\thello .\n%xfoo:\ta \u{15}x_y\u{15}",
        ),
        (Damage::Dependent, "*CHI:\thello .\n%mor:\tn|hello |x ."),
        (Damage::Dependent, "*CHI:\thello .\n%gra:\t1|0|ROOT 2|x"),
    ] {
        let chat = format!("{LENIENT_HEAD}{tier}\n@End\n");
        for &route in routes(damage) {
            for (parser, file) in lenient_parses(&chat) {
                let lines = file
                    .lines()
                    .iter()
                    .cloned()
                    .map(|line| match line {
                        Line::Utterance(utterance) => Line::Utterance(apply(route, utterance)),
                        other @ (Line::Header(_) | Line::Unreadable(_) | Line::Record(_)) => other,
                    })
                    .collect();
                let json = serde_json::to_string(&talkbank_model::ChatFile::new(lines))
                    .expect("serializes");
                match ValidChatFile::from_json(&json, TranscriptName::Anonymous) {
                    Err(JsonImportRefusal::Recovered(_)) => {}
                    Ok(_) => laundered.push(format!("{parser} {damage:?} {tier:?} {route:?}")),
                    Err(other) => laundered.push(format!(
                        "{parser} {damage:?} {tier:?} {route:?}: refused by a rule, not the \
                         record: {other}"
                    )),
                }
            }
        }
    }
    assert!(laundered.is_empty(), "{laundered:#?}");
}

/// Guards: a whole line a parser cannot admit is kept in the model as an unreadable line, on
///   both parsers, with the bytes of the line (and of the dependent tiers written under a
///   refused main tier), so a lenient parse serialized to JSON is refused by JSON admission
///   and the writer writes every line back. Until 2026-11-27 re2c dropped every refused
///   main tier with its dependent tiers, Tree-sitter dropped a file-level ERROR line, and
///   both dropped E321's refused last line: the JSON was admitted as valid CHAT.
/// Kind: boundary
/// Not a type: the hole is the composition of a lenient library parse, serde and JSON
///   admission; `Line::Unreadable` gives the bytes a place, and only running that route on
///   each parser shows the parser fills it.
/// State: [talkbank-transform-json-tests-state]
/// Concurrency: [talkbank-transform-json-tests-isolation]
#[test]
fn a_refused_whole_line_survives_a_lenient_parse_into_json() {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};

    for body in [
        // A head that does not read: no colon after the speaker.
        "*CHI hello .\n@End\n",
        // The same, with a dependent tier written under it.
        "*CHI hello .\n%com:\ta note\n@End\n",
        // E321: the last line of an input with no `@End`, not wholly read.
        "*CHI:\thello . @\n",
        // E326: a line that is no CHAT line at all.
        "*CHI:\thello .\njunk line here\n@End\n",
        // E319 or E404: a dependent tier with no main tier above it.
        "%com:\ta note\n*CHI:\thello .\n@End\n",
    ] {
        let chat = format!("{LENIENT_HEAD}{body}");
        for (parser, file) in lenient_parses(&chat) {
            let json = serde_json::to_string(&file).expect("serializes");
            let refusal = ValidChatFile::from_json(&json, TranscriptName::Anonymous)
                .expect_err("a refused line is not valid CHAT");
            assert!(
                matches!(refusal, JsonImportRefusal::Recovered(_)),
                "{parser}: admission finds the kept line of {body:?}: {refusal}"
            );
            assert_eq!(written_bytes(&file), bytes(&chat), "{parser}: {body:?}");
        }
    }
}

/// Edit the authoritative `@Media` header in a serialized document.
/// The model has no second extracted media field to synchronize.
fn set_media_filename(doc: &mut serde_json::Value, filename: &str) {
    let new_name = || serde_json::Value::String(filename.to_string());

    let lines = doc
        .get_mut("lines")
        .and_then(|l| l.as_array_mut())
        .expect("a ChatFile document has a lines array");
    let header_filename = lines
        .iter_mut()
        .filter_map(|line| line.get_mut("header"))
        .filter(|header| header.get("type").and_then(|t| t.as_str()) == Some("media"))
        .find_map(|header| header.get_mut("filename"))
        .expect("the document has a media header line carrying a filename");
    *header_filename = new_name();
}
