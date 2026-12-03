//! Verify participant declaration order and independent ID and birth observations.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::ErrorCollector;
use talkbank_model::model::participant::join::build_participants_from_lines;
use talkbank_model::model::{ChatDate, ChatFile, ParticipantName, ParticipantRole, Sex};

pub(super) fn check(files: [&ChatFile; 3]) {
    let [tree, native, _] = files;
    for file in files {
        let ids = file.id_headers().filter_map(|id| {
            id.speaker
                .written()
                .map(|code| (code.as_str(), id.age.as_ref()))
        });
        let expected = [
            ("INV", None),
            ("MOT", Some(("35;", 35, None, None))),
            ("CHI", Some(("4;02.03", 4, Some(2), Some(3)))),
            ("GRA", Some(("64;00.", 64, Some(0), None))),
            ("FAT", None),
        ];
        let observed = ids.map(|(code, age)| {
            (
                code,
                age.map(|age| {
                    let parts = age.components().expect("structured authored age");
                    (
                        age.as_str(),
                        parts.years(),
                        parts.months().map(|months| months.get()),
                        parts.days().map(|days| days.get()),
                    )
                }),
            )
        });
        assert!(
            observed.eq(expected),
            "ID order, exact age spelling and written precision"
        );
    }

    let errors = ErrorCollector::new();
    let detached = build_participants_from_lines(native.lines()).report_into(&errors);
    assert!(errors.is_empty(), "{:?}", errors.to_vec());

    let expected = [
        (
            "CHI",
            Some("Robin"),
            Some("Target_Child"),
            Some("17-FEB-2018"),
        ),
        ("MOT", Some("Wren"), Some("Mother"), None),
        ("FAT", Some("Cedar"), Some("Father"), None),
        (
            "GRA",
            Some("Hazel"),
            Some("Grandmother"),
            Some("29-JUL-1960"),
        ),
        ("INV", Some("Finch"), Some("Investigator"), None),
    ];
    let view = tree.declared_speakers().map(|speaker| {
        let metadata = speaker
            .id_metadata()
            .expect("ID matched to the declaration");
        assert_eq!(metadata.code(), speaker.code());
        (
            speaker.code().as_str(),
            speaker.name().map(ParticipantName::as_str),
            speaker.role().map(ParticipantRole::as_str),
            metadata.birth_date().map(ChatDate::as_str),
        )
    });
    let owned = detached.iter().map(|(code, p)| {
        (
            code.as_str(),
            p.name().map(ParticipantName::as_str),
            p.role().map(ParticipantRole::as_str),
            p.birth_date.as_ref().map(ChatDate::as_str),
        )
    });
    assert!(
        view.eq(expected),
        "borrowed roster carries authored metadata"
    );
    assert!(
        owned.eq(expected),
        "detached roster carries authored metadata"
    );

    let child = native.get_participant("CHI").expect("exact authored code");
    assert!(native.get_participant("chi").is_none());
    assert_eq!(child.age(), Some("4;02.03"));
    assert_eq!(child.sex(), Some(&Sex::Female));
    assert_eq!(child.corpus(), Some("sample"));
    assert_eq!(child.languages().as_slice()[0].as_str(), "eng");
}
