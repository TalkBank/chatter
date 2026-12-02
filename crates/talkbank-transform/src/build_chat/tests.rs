use talkbank_model::model::{LanguageCode, MediaStatus, NonEmptyVec, SpeakerCode};
use talkbank_model::validation::{MainTierSpeaker, SpeakerSpelling};

use super::{
    BodyItem, MainTierInput, ParticipantDesc, StatedCorpus, TranscriptDescription, UtteranceDesc,
    build_chat,
};

/// A fixture speaker code, admitted as a main tier's speaker.
fn speaker(code: &str) -> MainTierSpeaker {
    MainTierSpeaker::admit(SpeakerCode::new(code)).expect("fixture speaker codes are admissible")
}

/// A fixture participant code, admitted as a declared code.
fn spelling(code: &str) -> SpeakerSpelling {
    SpeakerSpelling::admit(SpeakerCode::new(code))
        .expect("fixture participant codes are admissible")
}

/// A body of one text utterance.
fn one_utterance(code: &str, text: &str) -> Vec<BodyItem> {
    vec![BodyItem::Utterance(UtteranceDesc::new(
        speaker(code),
        MainTierInput::Text(text.to_string()),
    ))]
}

/// A corpus name for fixtures; the literals are nonblank.
/// A built transcript as written: validated first, since only a valid
/// transcript is written.
fn render(chat: talkbank_model::ChatFile) -> String {
    let valid = chat
        .validate_construction(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
        .expect("the built fixture is valid");
    talkbank_model::WriteChat::to_chat_string(&valid)
}

fn corpus(name: &str) -> StatedCorpus {
    StatedCorpus::new(name).expect("nonblank fixture corpus")
}

fn desc_with(status: Option<MediaStatus>) -> TranscriptDescription {
    TranscriptDescription {
        langs: NonEmptyVec::new(LanguageCode::new("eng").expect("non-empty literal"), []),
        participants: NonEmptyVec::new(
            ParticipantDesc::new(spelling("CHI"), "Target_Child", corpus("test")),
            [],
        ),
        media_name: Some("rec.mp3".to_string()),
        media_type: Some("audio".to_string()),
        pid: None,
        media_status: status,
        date: None,
        situation: None,
        options: None,
        transcriber: None,
        body: one_utterance("CHI", "hello world ."),
    }
}

fn media_header(chat: &talkbank_model::model::ChatFile) -> &talkbank_model::model::MediaHeader {
    chat.media_header()
        .expect("built CHAT should carry an @Media header")
}

/// The core of the pre-forced-alignment fix: a caller that names its
/// media but has no timing bullets must be able to mark it `unlinked`, so the
/// `@Media` header does not falsely assert linkage (E544).
/// Guards: Explicit unlinked media status survives transcript construction.
/// Kind: policy
/// Not a type: StatedCorpus admits a nonblank corpus and NonEmptyVec carries required
///   languages/participants. The builder parses source utterance text into the shared typed CHAT
///   model; header placement and field projection still need semantic oracles. The supplied
///   Unlinked value must appear in the built MediaHeader instead of implying linked timing.
/// State: none
/// Concurrency: none
#[test]
fn media_status_unlinked_is_emitted() {
    let chat = build_chat(desc_with(Some(MediaStatus::Unlinked))).expect("build_chat");
    assert_eq!(media_header(&chat).status, Some(MediaStatus::Unlinked));
}

/// Guards: An omitted media status remains genuinely absent.
/// Kind: policy
/// Not a type: StatedCorpus admits a nonblank corpus and NonEmptyVec carries required
///   languages/participants. The builder parses source utterance text into the shared typed CHAT
///   model; header placement and field projection still need semantic oracles. The supplied None
///   description must yield no MediaHeader status rather than a fabricated linkage value.
/// State: none
/// Concurrency: none
#[test]
fn media_status_absent_when_omitted() {
    let chat = build_chat(desc_with(None)).expect("build_chat");
    assert_eq!(media_header(&chat).status, None);
}

/// Regression: demographics set on a `ParticipantDesc` must reach the emitted
/// `@ID` header. Before this fix the input schema had nowhere to carry age /
/// sex / group / education, so every generator's `@ID` came out demographics-
/// empty (one converter dropped most of its populated records this way).
/// Guards: Participant demographics survive construction into ID metadata.
/// Kind: policy
/// Not a type: StatedCorpus admits a nonblank corpus and NonEmptyVec carries required
///   languages/participants. The builder parses source utterance text into the shared typed CHAT
///   model; header placement and field projection still need semantic oracles. The supplied age sex
///   group and education values must each reach the corresponding typed ID fields.
/// State: none
/// Concurrency: none
#[test]
fn participant_demographics_reach_the_id_header() {
    use talkbank_model::model::{AgeValue, EducationDescription, GroupName, Sex};

    let mut desc = desc_with(Some(MediaStatus::Unlinked));
    desc.participants = NonEmptyVec::new(
        ParticipantDesc::new(spelling("S1"), "Teacher", corpus("corpus"))
            .with_age(AgeValue::from_text("60;"))
            .with_sex(Sex::Female)
            .with_group(GroupName::new("NRN"))
            .with_education(EducationDescription::new("ST")),
        [],
    );
    desc.body = one_utterance("S1", "hello world .");

    let chat = build_chat(desc).expect("build_chat");
    let id = chat
        .id_headers()
        .next()
        .expect("built CHAT should carry an @ID header");

    assert_eq!(id.age, Some(AgeValue::from_text("60;")));
    assert_eq!(id.sex, Some(Sex::Female));
    assert_eq!(id.group, Some(GroupName::new("NRN")));
    assert_eq!(id.education, Some(EducationDescription::new("ST")));
}

/// Regression: `@Date` / `@Situation` / `@Options` set on the description must
/// reach the emitted header block (they had no home before, so every generator
/// dropped them). Also pins the published ordering: `@Options` before
/// the `@ID` block, `@Date`/`@Situation` after `@Media`.
/// Guards: Transcript construction emits optional metadata in CHAT header order.
/// Kind: wire
/// Not a type: StatedCorpus admits a nonblank corpus and NonEmptyVec carries required
///   languages/participants. The builder parses source utterance text into the shared typed CHAT
///   model; header placement and field projection still need semantic oracles. The supplied PID CA
///   options date situation and transcriber bytes must appear in the required UTF8/PID/Begin and
///   Options/ID/Media/Date/Situation order.
/// State: none
/// Concurrency: none
#[test]
fn transcript_headers_date_situation_options_are_emitted_in_order() {
    use talkbank_model::model::{
        ChatDate, ChatOptionFlag, ChatOptionFlags, PidValue, SituationDescription, TranscriberName,
    };

    let mut desc = desc_with(Some(MediaStatus::Unlinked));
    desc.pid = Some(PidValue::try_new("11312/a-00065721-1").expect("nonempty"));
    desc.date = Some(ChatDate::try_new("07-JUL-1998").expect("nonempty"));
    desc.situation =
        Some(SituationDescription::try_new("Honors Advising Office").expect("nonempty"));
    desc.options = Some(ChatOptionFlags::from_flag(ChatOptionFlag::Ca));
    desc.transcriber = Some(TranscriberName::try_new("Jane Doe").expect("nonempty"));

    let chat = build_chat(desc).expect("build_chat");
    let text = render(chat);
    assert!(text.contains("@PID:\t11312/a-00065721-1"), "expected @PID");
    // @PID sits between @UTF8 and @Begin.
    let posn = |n: &str| text.find(n).expect(n);
    assert!(posn("@UTF8") < posn("@PID:"), "@PID after @UTF8");
    assert!(posn("@PID:") < posn("@Begin"), "@PID before @Begin");
    assert!(text.contains("@Options:\tCA"), "expected @Options: CA");
    assert!(text.contains("@Date:\t07-JUL-1998"), "expected @Date");
    assert!(
        text.contains("@Situation:\tHonors Advising Office"),
        "expected @Situation"
    );
    assert!(
        text.contains("@Transcriber:\tJane Doe"),
        "expected @Transcriber"
    );
    // Ordering: @Options before @ID; @Date/@Situation after @Media.
    let pos = |needle: &str| text.find(needle).expect(needle);
    assert!(pos("@Options:") < pos("@ID:"), "@Options must precede @ID");
    assert!(pos("@Media:") < pos("@Date:"), "@Date must follow @Media");
    assert!(
        pos("@Date:") < pos("@Situation:"),
        "@Date before @Situation"
    );
}

/// Regression: `@L1 of` (per participant, immediately after the `@ID` block)
/// must be emitted from the description, and `@Comment` body items must stand
/// where the body puts them: a leading one closes the header block, a later
/// one sits between the utterances it was placed between.
/// Guards: Coded first-language metadata and body comments retain content and order.
/// Kind: wire
/// Not a type: StatedCorpus admits a nonblank corpus and NonEmptyVec carries required
///   languages/participants, and the body is one ordered list, but where the builder writes
///   each line, and where the CHAT writer puts it, is observable only in the written bytes:
///   ID before L1 before Media, the leading comment after the header block and before the
///   first utterance, the second comment between the two utterances.
/// State: none
/// Concurrency: none
#[test]
fn l1_of_and_body_comments_are_emitted_in_order() {
    let mut desc = desc_with(Some(MediaStatus::Unlinked));
    desc.participants = NonEmptyVec::new(
        ParticipantDesc::new(spelling("S1"), "Teacher", corpus("corpus"))
            .with_l1_language(LanguageCode::new("est").expect("non-empty literal")),
        [],
    );
    let comment = |text: &str| {
        BodyItem::Comment(
            talkbank_model::model::CommentContent::try_from_text(text).expect("a comment"),
        )
    };
    let utterance = |text: &str| {
        BodyItem::Utterance(UtteranceDesc::new(
            speaker("S1"),
            MainTierInput::Text(text.to_string()),
        ))
    };
    desc.body = vec![
        comment("S1 quotation restriction: cite"),
        utterance("hello ."),
        comment("the class breaks"),
        utterance("goodbye ."),
    ];

    let text = render(build_chat(desc).expect("build_chat"));
    assert!(text.contains("@L1 of S1:\test"), "expected coded @L1 of");
    let pos = |n: &str| text.find(n).expect(n);
    assert!(pos("@ID:") < pos("@L1 of"), "@L1 of must follow @ID");
    assert!(pos("@L1 of") < pos("@Media:"), "@L1 of must precede @Media");
    assert!(pos("@Media:") < pos("@Comment:\tS1 quotation restriction: cite"));
    assert!(pos("@Comment:\tS1 quotation restriction: cite") < pos("*S1:\thello ."));
    assert!(pos("*S1:\thello .") < pos("@Comment:\tthe class breaks"));
    assert!(pos("@Comment:\tthe class breaks") < pos("*S1:\tgoodbye ."));
}
