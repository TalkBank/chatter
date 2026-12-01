use super::*;

/// Guards: Timing discovery skips untimed words and retains the first recorded interval.
/// Kind: policy
/// Not a type: Timing evidence is an explicit absent or recorded observation borrowed from the tier
///   population. The constructed first untimed and second timed sequence must select start ten.
/// State: none
/// Concurrency: none
#[test]
fn first_recorded_word_timing_follows_serialized_order() -> Result<(), Box<dyn std::error::Error>> {
    let untimed_word = Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("first")),
    );
    let timed_word = Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("second")),
    )
    .with_inline_bullet(Bullet::new(crate::Location::Unlocated, 10, 20));
    let tier = WorTier::from_words(crate::Location::Unlocated, vec![untimed_word, timed_word]);

    let WorTimingEvidence::Recorded(recorded) = tier.timing_evidence() else {
        return Err("a timed word must produce recorded timing evidence".into());
    };

    assert_eq!(recorded.bullet().timing.start_ms, 10);
    Ok(())
}

/// Guards: A purely untimed word population exposes absent timing.
/// Kind: boundary
/// Not a type: Timing evidence is an explicit absent or recorded observation borrowed from the tier
///   population. The raw hello word with no inline bullet must never acquire invented media
///   evidence.
/// State: none
/// Concurrency: none
#[test]
fn an_untimed_wor_tier_has_no_timing_evidence() {
    let tier = WorTier::from_words(
        crate::Location::Unlocated,
        vec![Word::new(
            crate::Location::Unlocated,
            crate::WordText::from(crate::word_text!("hello")),
        )],
    );

    assert!(matches!(tier.timing_evidence(), WorTimingEvidence::Absent));
}

/// Reversed and zero-duration word intervals are E362,
/// and untimed, overlapping and out-of-order words are not this rule's business.
/// Guards: Only nonpositive individual word intervals emit timestamp findings.
/// Kind: policy
/// Not a type: Timing evidence is an explicit absent or recorded observation borrowed from the tier
///   population. Reversed zero positive overlapping and untimed inputs must yield exactly two E362
///   findings.
/// State: none
/// Concurrency: none
#[test]
fn nonpositive_word_intervals_are_errors() {
    let tier = WorTier::from_words(
        crate::Location::Unlocated,
        vec![
            Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("backward")),
            )
            .with_inline_bullet(Bullet::new(crate::Location::Unlocated, 20, 10)),
            Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("instant")),
            )
            .with_inline_bullet(Bullet::new(crate::Location::Unlocated, 20, 20)),
            Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("forward")),
            )
            .with_inline_bullet(Bullet::new(crate::Location::Unlocated, 20, 30)),
            Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("earlier")),
            )
            .with_inline_bullet(Bullet::new(crate::Location::Unlocated, 5, 25)),
            Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("untimed")),
            ),
        ],
    );
    let errors = crate::ErrorCollector::new();
    tier.validate_word_intervals(&errors);
    let diagnostics = errors.into_vec();
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| { diagnostic.code == crate::ErrorCode::TimestampBackwards })
    );
}

/// The JSON item for one word under the given item kind.
fn item_json(kind: &str, word: &Word) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let mut item = serde_json::json!({ "kind": kind });
    let word = serde_json::to_value(word)?;
    for (key, value) in word.as_object().ok_or("a word is a JSON object")? {
        item[key] = value.clone();
    }
    Ok(item)
}

/// Guards: A tier imported from JSON that holds xxx or yyy as a word, as exports written before
///   the stretch item existed do, is admitted as the stretch of that kind with its time; it is timing evidence, is
///   not a word, writes back as xxx and its bullet, and exports under the stretch kind. An
///   entry labelled as a stretch whose word is not xxx is refused.
/// Kind: wire
/// Not a type: JSON is external bytes. The item's deserializer sends every word through the one
///   admission, and only decoding both labels shows that route is wired and that the label
///   cannot override it.
/// State: none
/// Concurrency: none
#[test]
fn an_imported_xxx_word_is_admitted_as_a_stretch() -> Result<(), Box<dyn std::error::Error>> {
    let stretch = Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("xxx")),
    )
    .with_inline_bullet(Bullet::new(crate::Location::Unlocated, 100, 200));
    let tier: WorTier = serde_json::from_value(serde_json::json!({
        "language_code": null,
        "items": [item_json("word", &stretch)?],
        "terminator": null,
    }))?;

    let [WorItem::Untranscribed(admitted)] = tier.items.as_slice() else {
        return Err(format!("expected one stretch, got {:?}", tier.items).into());
    };
    let bullet = admitted.bullet().ok_or("the stretch keeps its time")?;
    assert_eq!((bullet.timing.start_ms, bullet.timing.end_ms), (100, 200));
    assert_eq!(tier.word_count(), 0);
    assert!(matches!(
        tier.timing_evidence(),
        WorTimingEvidence::Recorded(_)
    ));
    assert_eq!(
        crate::model::WriteChat::to_chat_string(&tier),
        "%wor:\txxx \u{15}100_200\u{15}"
    );
    let exported = serde_json::to_value(&tier)?;
    assert_eq!(exported["items"][0]["kind"], "untranscribed");
    assert_eq!(serde_json::from_value::<WorTier>(exported)?, tier);

    // `yyy` held as a word reads as a stretch of its own kind, and the
    // name one development build wrote for the entry still reads.
    let phonetic = Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("yyy")),
    );
    for kind in ["word", "unintelligible", "untranscribed"] {
        let WorItem::Untranscribed(admitted) =
            serde_json::from_value::<WorItem>(item_json(kind, &phonetic)?)?
        else {
            return Err(format!("yyy under `{kind}` must read as a stretch").into());
        };
        assert_eq!(admitted.kind(), crate::model::UntranscribedStatus::Phonetic);
    }

    let hello = Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("hello")),
    );
    assert!(serde_json::from_value::<WorItem>(item_json("untranscribed", &hello)?).is_err());
    Ok(())
}
