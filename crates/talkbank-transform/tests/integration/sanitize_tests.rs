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

//! Integration tests for the CHAT-file sanitizer.
//!
//! All fixtures here are synthetic, built from scratch as string
//! literals so the test suite never depends on real contributor
//! transcripts. Every test asserts a specific structural-preservation
//! or content-redaction property; together they cover the v1 leak
//! surface documented in `book/src/chatter/user-guide/sanitize.md`.

use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::ParseProductTestExt;
use talkbank_transform::redact::{SanitizationPolicy, sanitize};

/// Parses `cha` and runs the strict sanitizer; returns the serialized output.
fn sanitize_to_string(cha: &str) -> String {
    let parser = TreeSitterParser::new().expect("parser construction");
    let parsed = parser.parse_chat_file(cha).expect_valid();
    let policy = SanitizationPolicy::strict();
    let sanitized = sanitize(parsed, &policy, &talkbank_model::NullErrorSink).expect("sanitize");
    sanitized.to_chat_string()
}

const BULLET: char = '\u{0015}';

/// Wraps a single-participant PAR-only test body in the standard CHAT
/// header skeleton. `body` is the text between `@ID` and `@End`,
/// callers supply just the part their test cares about.
fn solo_par(body: &str) -> String {
    format!(
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tPAR Adult\n\
@ID:\teng|test|PAR|||||Adult|||\n\
@Media:\ttest, audio\n\
{body}\
@End\n"
    )
}

/// Fixture: 4 utterances with distinct `•start_end•` patterns.
fn fixture_four_utterances_with_bullets() -> String {
    format!(
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tPAR Adult, INV Investigator\n\
@ID:\teng|test|PAR|||||Adult|||\n\
@ID:\teng|test|INV|||||Investigator|||\n\
@Media:\ttest, audio\n\
*PAR:\tthe cat sat . {BULLET}1000_2000{BULLET}\n\
*INV:\tand then ? {BULLET}2100_2900{BULLET}\n\
*PAR:\tit ran away . {BULLET}3000_4500{BULLET}\n\
*INV:\twhy ? {BULLET}4600_5000{BULLET}\n\
@End\n",
        BULLET = BULLET,
    )
}

/// Guards: Sanitization preserves timing speaker order output admission and canonical placeholder
///   spelling.
/// Kind: journey
/// Not a type: SanitizedDocument owns a valid model and word placeholders exclude CHAT control
///   bytes. The four emitted main lines must retain speaker, terminator and timing bytes, replace
///   each word in sequence, and survive readmission and repeat redaction.
/// State: none
/// Concurrency: none
#[test]
fn t01_bullets_byte_exact() {
    let cha = fixture_four_utterances_with_bullets();
    let out = sanitize_to_string(&cha);
    let main_lines: Vec<_> = out.lines().filter(|line| line.starts_with('*')).collect();
    assert_eq!(
        main_lines,
        [
            format!("*PAR:\tworda wordb wordc . {BULLET}1000_2000{BULLET}"),
            format!("*INV:\twordd worde ? {BULLET}2100_2900{BULLET}"),
            format!("*PAR:\twordf wordg wordh . {BULLET}3000_4500{BULLET}"),
            format!("*INV:\twordi ? {BULLET}4600_5000{BULLET}"),
        ]
    );
    assert_eq!(sanitize_to_string(&out), out);
}

/// `%wor` carries each main-tier word again beside its bullet, so the
/// sanitizer gives each `%wor` word the placeholder of the main-tier word
/// it aligns to and keeps every bullet byte-exact. The pairing is the
/// model's own (`WorMainTierProjection::bind_timing`, then
/// `corroborate_wor_timing`, decided before the main tier is rewritten),
/// so an `xxx` on the main tier, which `%wor` never lists, shifts nothing;
/// a tier whose word count drifts from the main tier's slots (here, one
/// that lists a fragment the policy excludes), or whose words did not all
/// match the main tier's (`dog` for `the`; an `xxx` written where the main
/// tier says `cat`), pairs with nothing and takes fresh placeholders, so no
/// false correspondence is written, the `xxx` passing through as it does
/// on the main tier; and a compound
/// takes the main word's whole display text once, the form a generated
/// `%wor` carries. Sanitizing the output again reproduces it.
///
/// Until 2026-09-08 this test's fixture wrote the timings as bare
/// `1000_1100` tokens, which is not CHAT (`%wor` bullets carry the same
/// `\u{15}` delimiters as main-tier bullets) and which the model parses as
/// six WORDS; the test then checked that those "offsets" survived, which
/// they did only because the sanitizer wrote `%wor` out untouched, words
/// and all. The whole line is pinned now, so a leaked word shows.
/// Guards: WOR rewriting preserves actual timings and only reuses corroborated main-word
///   placeholders.
/// Kind: policy
/// Not a type: Each exclusive WOR target carries its own verdict across main-tier editing.
///   The type cannot decide whether equal-count byte sequences agree, whether xxx occupies a pairing
///   slot, how a compound displays, or that a %wor word keeps its own suffix. The seven inputs
///   pin those policies, timing bytes and output on repeat redaction.
/// State: none
/// Concurrency: none
#[test]
fn t02_wor_per_word_offsets_byte_exact() {
    let b = BULLET;
    let rows: [(&str, String, String); 7] = [
        (
            "plain",
            format!(
                "*PAR:\tthe cat sat . {b}1000_2000{b}\n%wor:\tthe {b}1000_1100{b} cat {b}1100_1500{b} sat {b}1500_2000{b} .\n"
            ),
            format!(
                "*PAR:\tworda wordb wordc . {b}1000_2000{b}\n%wor:\tworda {b}1000_1100{b} wordb {b}1100_1500{b} wordc {b}1500_2000{b} .\n"
            ),
        ),
        (
            "an xxx on the main tier, which %wor does not list",
            format!(
                "*PAR:\tthe xxx cat sat . {b}1000_2000{b}\n%wor:\tthe {b}1000_1100{b} cat {b}1100_1500{b} sat {b}1500_2000{b} .\n"
            ),
            format!(
                "*PAR:\tworda xxx wordb wordc . {b}1000_2000{b}\n%wor:\tworda {b}1000_1100{b} wordb {b}1100_1500{b} wordc {b}1500_2000{b} .\n"
            ),
        ),
        (
            "an xxx on %wor itself: uncorroborated, fresh placeholders, the xxx stays",
            format!(
                "*PAR:\tthe cat sat . {b}1000_2000{b}\n%wor:\tthe {b}1000_1100{b} xxx {b}1100_1500{b} sat {b}1500_2000{b} .\n"
            ),
            format!(
                "*PAR:\tworda wordb wordc . {b}1000_2000{b}\n%wor:\twordd {b}1000_1100{b} xxx {b}1100_1500{b} worde {b}1500_2000{b} .\n"
            ),
        ),
        (
            "a %wor that lists a fragment the policy excludes: drifted, fresh placeholders",
            format!(
                "*PAR:\tthe &+fr cat sat . {b}1000_2000{b}\n%wor:\tthe {b}900_1000{b} fr {b}1000_1050{b} cat {b}1100_1500{b} sat {b}1500_2000{b} .\n"
            ),
            format!(
                "*PAR:\tworda &+wordb wordc wordd . {b}1000_2000{b}\n%wor:\tworde {b}900_1000{b} wordf {b}1000_1050{b} wordg {b}1100_1500{b} wordh {b}1500_2000{b} .\n"
            ),
        ),
        (
            "a count-matched %wor whose words never agreed: no agreement is manufactured",
            format!(
                "*PAR:\tthe cat . {b}1000_2000{b}\n%wor:\tdog {b}1000_1100{b} cat {b}1100_1500{b} .\n"
            ),
            format!(
                "*PAR:\tworda wordb . {b}1000_2000{b}\n%wor:\twordc {b}1000_1100{b} wordd {b}1100_1500{b} .\n"
            ),
        ),
        (
            "a compound takes the main word's display text once",
            format!(
                "*PAR:\tmail+man cat . {b}1000_2000{b}\n%wor:\tmail+man {b}1000_1100{b} cat {b}1100_1500{b} .\n"
            ),
            format!(
                "*PAR:\tworda+worda wordb . {b}1000_2000{b}\n%wor:\twordaworda {b}1000_1100{b} wordb {b}1100_1500{b} .\n"
            ),
        ),
        (
            "a %wor word keeps its own suffix: only its spelling is the main word's",
            format!(
                "*PAR:\tthe gato@s:spa . {b}1000_2000{b}\n%wor:\tthe {b}1000_1100{b} gato@s:spa {b}1100_1500{b} .\n"
            ),
            format!(
                "*PAR:\tworda wordb@s:spa . {b}1000_2000{b}\n%wor:\tworda {b}1000_1100{b} wordb@s:spa {b}1100_1500{b} .\n"
            ),
        ),
    ];
    for (what, body, expected_body) in &rows {
        let out = sanitize_to_string(&solo_par(body));
        assert_eq!(out, solo_par(expected_body), "{what}");
        assert_eq!(sanitize_to_string(&out), out, "idempotent: {what}");
    }
}

/// Guards: Redaction preserves compound and clitic structure while removing lexical pieces.
/// Kind: policy
/// Not a type: Word mutation retains typed compound and clitic leaves. The parser and writer must
///   lose lexical material from ice+cream and dog~s while emitting both original separators.
/// State: none
/// Concurrency: none
#[test]
fn t06_compound_and_clitic_markers_preserved() {
    let cha = solo_par(&format!(
        "*PAR:\tice+cream and dog~s . {BULLET}1000_2000{BULLET}\n"
    ));
    let out = sanitize_to_string(&cha);
    assert!(
        out.contains('+'),
        "compound marker '+' not preserved:\n{out}"
    );
    assert!(
        out.contains('~'),
        "clitic boundary '~' not preserved:\n{out}"
    );
    assert!(
        !out.contains("ice") && !out.contains("cream") && !out.contains("dog"),
        "lexical content leaked:\n{out}"
    );
}

/// Guards: Free-text ID custom metadata is redacted.
/// Kind: policy
/// Not a type: ID metadata separates custom text from structural fields. The policy must clear the
///   parsed custom field containing Jane Smith, so no name component survives serialization.
/// State: none
/// Concurrency: none
#[test]
fn t07_id_custom_field_anonymized() {
    // t07 has its own skeleton because it puts a name into the @ID
    // custom_field slot, that's the whole point of this test.
    let cha = format!(
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tPAR Adult\n\
@ID:\teng|test|PAR|||||Adult||Jane Smith|\n\
@Media:\ttest, audio\n\
*PAR:\thello . {BULLET}1000_2000{BULLET}\n\
@End\n",
        BULLET = BULLET,
    );
    let out = sanitize_to_string(&cha);
    assert!(
        !out.contains("Jane Smith") && !out.contains("Jane") && !out.contains("Smith"),
        "@ID custom_field name leaked:\n{out}"
    );
}

/// Guards: Participant names are removed independently of their preserved speaker codes and roles.
/// Kind: policy
/// Not a type: Participant details separate names and roles. The policy must remove both names
///   from the serialized Participants line while preserving PAR Adult and INV Investigator.
/// State: none
/// Concurrency: none
#[test]
fn t08_participants_name_anonymized() {
    // Names land in @Participants' name field. @ID role slot is reserved for
    // closed-set roles (Adult, Target_Child, Mother, Investigator, etc.) and
    // is intentionally preserved.
    let cha = format!(
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tPAR Mary_Jones Adult, INV John_Doe Investigator\n\
@ID:\teng|test|PAR|||||Adult|||\n\
@ID:\teng|test|INV|||||Investigator|||\n\
@Media:\ttest, audio\n\
*PAR:\thello . {BULLET}1000_2000{BULLET}\n\
@End\n",
        BULLET = BULLET,
    );
    let out = sanitize_to_string(&cha);
    assert_eq!(
        out.lines().find(|line| line.starts_with("@Participants:")),
        Some("@Participants:\tPAR Adult, INV Investigator")
    );
}

/// Guards: Morphological lexical material is redacted while grammar features remain.
/// Kind: policy
/// Not a type: MOR lemmas, POS and features are distinct types. The supplied determiner, noun and
///   verb must lose their lemmas while their categories and the Past feature survive writing.
/// State: none
/// Concurrency: none
#[test]
fn t09_mor_lemma_replaced_pos_preserved() {
    let cha = solo_par(&format!(
        "*PAR:\tthe cat sat . {BULLET}1000_2000{BULLET}\n\
%mor:\tdet|the n|cat v|sit-Past .\n"
    ));
    let out = sanitize_to_string(&cha);
    assert!(
        !out.contains("|the") && !out.contains("|cat") && !out.contains("|sit"),
        "%mor lemma leaked:\n{out}"
    );
    assert!(out.contains("det|"), "POS det| missing:\n{out}");
    assert!(out.contains("n|"), "POS n| missing:\n{out}");
    assert!(out.contains("v|"), "POS v| missing:\n{out}");
    assert!(out.contains("-Past"), "feature -Past missing:\n{out}");
}

/// Guards: Recognized untranscribed markers survive lexical sanitization.
/// Kind: policy
/// Not a type: PlaceholderToken cannot generate xxx or yyy. The result must retain both supplied
///   untranscribed markers and replace the intervening word with the first placeholder.
/// State: none
/// Concurrency: none
#[test]
fn t12_untranscribed_words_preserved() {
    let cha = solo_par(&format!("*PAR:\txxx and yyy . {BULLET}1000_2000{BULLET}\n"));
    let out = sanitize_to_string(&cha);
    assert_eq!(
        out.lines().find(|line| line.starts_with("*PAR:")),
        Some(format!("*PAR:\txxx worda yyy . {BULLET}1000_2000{BULLET}").as_str())
    );
}

/// Guards: Event labels and free-code text are redacted with their names.
/// Kind: policy
/// Not a type: EventType admits the replacement descriptor. Redaction must still visit the parsed
///   imitation label, its payload and the separately scoped free code in this source.
/// State: none
/// Concurrency: none
#[test]
fn t16_event_and_freecode_redacted() {
    let cha = solo_par(&format!(
        "*PAR:\thello &=imitates:Mary [^ aside about Jane] . {BULLET}1000_2000{BULLET}\n"
    ));
    let out = sanitize_to_string(&cha);
    assert!(
        !out.contains("Mary")
            && !out.contains("Jane")
            && !out.contains("imitates")
            && !out.contains("aside"),
        "Event/Freecode free text leaked:\n{out}"
    );
}

/// Guards: Both sides of lexical replacement and neighboring words are sanitized.
/// Kind: policy
/// Not a type: ReplacedWord owns separate original and replacement words. Redaction must visit both
///   sides of the supplied goed/went pair and the he/home words beside it.
/// State: none
/// Concurrency: none
#[test]
fn t17_replaced_word_both_sides_sanitized() {
    // ReplacedWord carries the actually-spoken word AND the intended
    // replacement(s), both contain lexical content and both must be
    // redacted. Parser shape: `actual [: replacement]`.
    let cha = solo_par(&format!(
        "*PAR:\the goed [: went] home . {BULLET}1000_2000{BULLET}\n"
    ));
    let out = sanitize_to_string(&cha);
    assert!(
        !out.contains("goed") && !out.contains("went"),
        "ReplacedWord lexical content leaked:\n{out}"
    );
    assert!(
        !out.contains("home") && !out.contains(" he "),
        "surrounding words leaked:\n{out}"
    );
}

/// Guards: Redacting a `%flo` keeps the utterance's final terminator and its media bullet after
///   the placeholder, so the redacted tier stays valid (E305) and keeps its timing.
/// Kind: policy
/// Not a type: FlowReading types the tier's terminator and bullet; which of them a redaction
///   keeps is the sanitizer's policy, read from its output.
/// State: none
/// Concurrency: none
#[test]
fn a_redacted_flow_tier_keeps_its_terminator_and_media_bullet() {
    let cha = solo_par(&format!(
        "*PAR:\thello . {BULLET}0_1000{BULLET}\n%flo:\thello . {BULLET}0_1000{BULLET}\n"
    ));
    let out = sanitize_to_string(&cha);
    let flow = out
        .lines()
        .find(|line| line.starts_with("%flo:"))
        .unwrap_or_else(|| panic!("no %flo line in:\n{out}"));
    assert_eq!(flow, format!("%flo:\t[redacted] . {BULLET}0_1000{BULLET}"));
}

/// Every dependent-tier kind the model has, through the strict sanitizer.
///
/// The redaction rule is per tier kind (`redact/dependent_tier.rs`): the
/// bullet-payload tiers and the free-text tiers become the placeholder, the
/// `%x` tier too, `%mor` lemmas become placeholders, the numeric tiers
/// (`%gra`, `%tim`) keep their content, an uncorroborated `%wor` word takes
/// a fresh placeholder beside its timing, and the phonological tiers
/// are dropped whole. Until 2026-09-08 the tests here reached three of the
/// twenty-odd arms; this row table reaches each one and pins the output line
/// by line, so an arm that silently kept content would show.
/// Guards: Each supplied dependent-tier family follows its explicit redaction or preservation rule.
/// Kind: policy
/// Not a type: The utterance plan owns selected tiers and the timing verdict. Given a WOR line
///   preceding MOR in source order, the fresh WOR word follows the main word and MOR lemma in the
///   placeholder stream. The other raw tier lines pin their individual output policies.
/// State: none
/// Concurrency: none
#[test]
fn every_dependent_tier_kind_is_redacted_or_dropped_as_its_rule_says() {
    let tiers = "\
%wor:\tgoodbye \u{15}0_100\u{15} .\n\
%mor:\tn|hello .\n\
%gra:\t1|0|ROOT 2|1|PUNCT\n\
%act:\twaves\n\
%cod:\tsecret code\n\
%com:\ta private remark\n\
%add:\tMOT\n\
%exp:\tan explanation\n\
%gpx:\ta gesture\n\
%int:\tan intonation\n\
%sit:\ta situation\n\
%spa:\ta speech act\n\
%alt:\tan alternative\n\
%coh:\ta cohesion note\n\
%def:\ta definition\n\
%eng:\tan English gloss\n\
%err:\tan error note\n\
%fac:\ta facial note\n\
%flo:\ta flow note .\n\
%gls:\ta gloss\n\
%ort:\tan orthography\n\
%par:\ta paralinguistic note\n\
%tim:\t17:30-18:00\n\
%xfoo:\ta user-defined note\n\
%pho:\th\u{259}\u{2C8}lo\u{28A}\n\
%mod:\th\u{259}\u{2C8}lo\u{28A}\n";
    let cha = solo_par(&format!("*PAR:\thello .\n{tiers}"));
    let out = sanitize_to_string(&cha);
    let lines: Vec<&str> = out.lines().collect();
    let expect_line = |prefix: &str, expected: &str| {
        let found = lines
            .iter()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_else(|| panic!("no {prefix} line in:\n{out}"));
        assert_eq!(*found, expected, "the {prefix} line after sanitizing");
    };
    // Bullet-payload tiers and free-text tiers: the placeholder.
    for prefix in [
        "%act:", "%cod:", "%com:", "%add:", "%exp:", "%gpx:", "%int:", "%sit:", "%spa:", "%alt:",
        "%coh:", "%def:", "%eng:", "%err:", "%fac:", "%gls:", "%ort:", "%par:", "%xfoo:",
    ] {
        expect_line(prefix, &format!("{prefix}\t[redacted]"));
    }
    // The flowing version keeps its terminator after the placeholder (E305).
    expect_line("%flo:", "%flo:\t[redacted] .");
    // Numeric and structural tiers keep their content.
    expect_line("%gra:", "%gra:\t1|0|ROOT 2|1|PUNCT");
    expect_line("%tim:", "%tim:\t17:30-18:00");
    expect_line("*PAR:", "*PAR:\tworda .");
    expect_line("%mor:", "%mor:\tn|lemmab .");
    expect_line("%wor:", "%wor:\twordc \u{15}0_100\u{15} .");
    // Phonological tiers are dropped whole.
    for prefix in ["%pho:", "%mod:"] {
        assert!(
            !lines.iter().any(|line| line.starts_with(prefix)),
            "{prefix} is dropped, but the output has it:\n{out}"
        );
    }
}
