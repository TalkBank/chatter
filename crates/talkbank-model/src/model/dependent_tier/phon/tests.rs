//! Constructor, wire and rendering boundaries for Phon tiers.

use super::*;

// The section parsers take a nonempty body and return a nonempty list. These
// tests retain both proofs through tier construction. The fixtures cannot
// remove the final admitted word or ask tier construction to recheck emptiness.

fn body(text: &str) -> Result<PhonBody<'_>, Box<dyn std::error::Error>> {
    Ok(PhonBody::new(text).map_err(|error| format!("a nonempty test body: {error:?}"))?)
}

fn parse_phoaln_content(
    text: &str,
) -> Result<Result<NonEmptyVec<WordAlignment>, PhoalnParseError>, Box<dyn std::error::Error>> {
    Ok(super::parse_phoaln_content(body(text)?))
}

fn parse_syl_content(
    text: &str,
) -> Result<Result<NonEmptyVec<SylWordText>, SylContentError>, Box<dyn std::error::Error>> {
    Ok(super::parse_syl_content(body(text)?))
}

fn parse_phoint_content(
    text: &str,
) -> Result<Result<NonEmptyVec<PhointGroup>, PhointParseError>, Box<dyn std::error::Error>> {
    Ok(super::parse_phoint_content(body(text)?))
}

/// Guards: Two alignment words retain ordered pairs and combining diacritics.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Raw arrows, commas and spaces must produce these exact word and pair
///   boundaries.
/// State: none
/// Concurrency: none
#[test]
fn parse_simple_phoaln() -> Result<(), Box<dyn std::error::Error>> {
    let words = parse_phoaln_content("a↔a,p↔p b↔b,ɛ↔ɛ,t↔t̪")??;
    assert_eq!(words.len(), 2);
    assert_eq!(words.first().pairs.len(), 2);
    assert_eq!(words[1].pairs.len(), 3);
    assert_eq!(words.first().to_string(), "a↔a,p↔p");
    assert_eq!(words[1].to_string(), "b↔b,ɛ↔ɛ,t↔t̪");
    Ok(())
}

/// Guards: An authored null source produces an insertion with the observed target phone.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The literal null symbol must select the insertion variant from external
///   text.
/// State: none
/// Concurrency: none
#[test]
fn parse_phoaln_with_null_segments() -> Result<(), Box<dyn std::error::Error>> {
    let words = parse_phoaln_content("∅↔ʔ,æ̃↔ʌ̃,n↔n ð↔d,æ↔æ,t↔tʰ")??;
    assert_eq!(words.len(), 2);
    assert!(words.first().pairs.first().source().is_none());
    assert_eq!(
        words
            .first()
            .pairs
            .first()
            .target()
            .ok_or("`target` was None")?
            .as_str(),
        "ʔ"
    );
    Ok(())
}

/// Guards: An authored null target produces a deletion with source b.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The arrow orientation in outside bytes determines which side is absent.
/// State: none
/// Concurrency: none
#[test]
fn parse_phoaln_deletion() -> Result<(), Box<dyn std::error::Error>> {
    let words = parse_phoaln_content("b↔∅")??;
    assert_eq!(
        words
            .first()
            .pairs
            .first()
            .source()
            .ok_or("`source` was None")?
            .as_str(),
        "b"
    );
    assert!(words.first().pairs.first().target().is_none());
    Ok(())
}

/// Guards: Complete alignment words serialize with their original phone and word separators.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The admitted structure cannot establish exact emitted arrow, comma and
///   space bytes.
/// State: none
/// Concurrency: none
#[test]
fn roundtrip_phoaln() -> Result<(), Box<dyn std::error::Error>> {
    let input = "a↔a,p↔p b↔b,ɛ↔ɛ,t↔t̪";
    let words = parse_phoaln_content(input)??;
    let tier = PhoalnTier::new(crate::Location::Unlocated, words);
    assert_eq!(tier.to_string(), input);
    Ok(())
}

/// Guards: Alignment serialization preserves insertion and deletion null symbols.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The writer must emit the correct null spelling on each side.
/// State: none
/// Concurrency: none
#[test]
fn roundtrip_phoaln_with_nulls() -> Result<(), Box<dyn std::error::Error>> {
    let input = "∅↔ʔ,æ̃↔ʌ̃ b↔∅";
    let words = parse_phoaln_content(input)??;
    let tier = PhoalnTier::new(crate::Location::Unlocated, words);
    assert_eq!(tier.to_string(), input);
    Ok(())
}

/// Guards: Stress and nasalization stay in their original two syllabification tokens.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Word splitting must preserve these external Unicode spellings exactly.
/// State: none
/// Concurrency: none
#[test]
fn parse_syl_words() -> Result<(), Box<dyn std::error::Error>> {
    let words = parse_syl_content("ˈb:Oe:Ns:Ct:R m:Oɔ̃:N")?
        .map_err(|error| format!("syllable words: {error:?}"))?;
    assert_eq!(words.len(), 2);
    assert_eq!(words.first().as_str(), "ˈb:Oe:Ns:Ct:R");
    assert_eq!(words[1].as_str(), "m:Oɔ̃:N");
    Ok(())
}

/// Guards: Syllabification tier rendering preserves its body and emits the modsyl label.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Relation typing fixes identity, while exact labels, tabs and body bytes
///   remain writer behavior.
/// State: none
/// Concurrency: none
#[test]
fn syl_tier_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let words = parse_syl_content("ˈb:Oe:Ns:Ct:R m:Oɔ̃:N")?
        .map_err(|error| format!("syllable words: {error:?}"))?;
    let tier = SylTier::new(crate::Location::Unlocated, words);
    assert_eq!(tier.to_string(), "ˈb:Oe:Ns:Ct:R m:Oɔ̃:N");

    let mut chat = String::new();
    super::super::WriteChat::write_chat(&crate::DependentTier::Modsyl(tier), &mut chat)?;
    assert_eq!(chat, "%modsyl:\tˈb:Oe:Ns:Ct:R m:Oɔ̃:N");
    Ok(())
}

/// Guards: The alignment writer emits a phoaln label and tab before its pairs.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The serialized tier envelope remains an external format contract.
/// State: none
/// Concurrency: none
#[test]
fn phoaln_write_chat() -> Result<(), Box<dyn std::error::Error>> {
    let words = parse_phoaln_content("a↔a,p↔p")??;
    let tier = PhoalnTier::new(crate::Location::Unlocated, words);
    let mut chat = String::new();
    super::super::WriteChat::write_chat(&tier, &mut chat)?;
    assert_eq!(chat, "%phoaln:\ta↔a,p↔p");
    Ok(())
}

/// Guards: Alignment pairs without an arrow are refused.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Outside a pair proof, raw a,b still requires delimiter admission.
/// State: none
/// Concurrency: none
#[test]
fn missing_arrow_error() -> Result<(), Box<dyn std::error::Error>> {
    let result = parse_phoaln_content("a,b")?;
    assert!(result.is_err());
    Ok(())
}

/// The spec requires exactly one `↔` per pair; a second arrow (e.g. a
/// swallowed space between two pairs) must be rejected, not silently
/// folded into one malformed segment.
/// Guards: a↔b↔c reports a multiple-arrow grammar refusal.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Arbitrary input must be rejected before it can become a pair.
/// State: none
/// Concurrency: none
#[test]
fn multiple_arrows_error() -> Result<(), Box<dyn std::error::Error>> {
    let result = parse_phoaln_content("a↔b↔c")?;
    assert!(matches!(result, Err(PhoalnParseError::MultipleArrows(_))));
    Ok(())
}

/// Guards: Empty arrow sides are refused and explicit null sides retain their spelling.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The raw empty-versus-null distinction must be established by admission.
/// State: none
/// Concurrency: none
#[test]
fn empty_alignment_sides_are_not_null_symbols() -> Result<(), Box<dyn std::error::Error>> {
    for source in ["↔a", "a↔", "↔"] {
        assert!(matches!(
            parse_phoaln_content(source)?,
            Err(PhoalnParseError::InvalidSegment(
                AlignmentSegmentError::Empty
            ))
        ));
    }
    for source in ["∅↔a", "a↔∅"] {
        let words = parse_phoaln_content(source)?
            .map_err(|error| format!("explicit null side: {error:?}"))?;
        assert_eq!(words.first().to_string(), source);
        assert!(!words.first().pairs.first().is_null_pair());
    }
    Ok(())
}

/// Guards: A null/null pair retains both null JSON fields for later semantic rejection.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Grammar permits this observed shape and semantic invalidity must survive
///   import.
/// State: none
/// Concurrency: none
#[test]
fn null_pair_remains_an_explicit_semantic_violation_through_json()
-> Result<(), Box<dyn std::error::Error>> {
    let words = parse_phoaln_content("∅↔∅")?
        .map_err(|error| format!("grammar admits null sides: {error:?}"))?;
    assert!(words.first().pairs.first().is_null_pair());
    let json = serde_json::to_string(&words.first().pairs.first())?;
    assert_eq!(json, r#"{"source":null,"target":null}"#);
    let imported: AlignmentPair = serde_json::from_str(&json)?;
    assert!(imported.is_null_pair());
    assert_eq!(imported.to_string(), "∅↔∅");
    Ok(())
}

/// Guards: Text and JSON refuse the same forbidden side spellings and preserve complete legal
///   segments.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Both ingress adapters receive unproved strings, including UTF-8 marks and
///   missing JSON fields.
/// State: none
/// Concurrency: none
#[test]
fn alignment_side_admission_is_shared_by_text_and_json() -> Result<(), Box<dyn std::error::Error>> {
    for source in [
        "", "aˈ", "aˌ", "a.", "a⁶", "a^", "a+", "a|", "a‖", "a‿", "a⁀", "‹a›", "a∅",
    ] {
        let text = format!("{source}↔a");
        assert!(parse_phoaln_content(&text)?.is_err(), "{text}");
        let json = serde_json::json!({"source": source, "target": "a"});
        assert!(
            serde_json::from_value::<AlignmentPair>(json).is_err(),
            "{source}"
        );
    }
    for json in [r"{}", r#"{"source":"a"}"#, r#"{"target":"a"}"#] {
        assert!(
            serde_json::from_str::<AlignmentPair>(json).is_err(),
            "{json}"
        );
    }
    for source in [
        "ãː",
        "t͡sʰ",
        "*",
        "(.)",
        "(2)",
        "(1:3.)",
        "(1:3.5)",
        "a\u{00a0}",
    ] {
        let text = format!("{source}↔{source}");
        let words = parse_phoaln_content(&text)??;
        let pair = words.first().pairs.first();
        let json = serde_json::to_value(pair)?;
        let imported: AlignmentPair = serde_json::from_value(json)?;
        assert_eq!(&imported, pair);
        assert_eq!(imported.to_string(), text);
    }
    Ok(())
}

/// Guards: Each legal position-code character survives value conversion.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The outside scalar-to-variant table must preserve all specified letters.
/// State: none
/// Concurrency: none
#[test]
fn position_code_roundtrips_all_legal_chars() -> Result<(), Box<dyn std::error::Error>> {
    for c in ['O', 'N', 'C', 'L', 'R', 'E', 'A', 'D', 'U'] {
        let code = PositionCode::try_from(c).map_err(|error| format!("legal code: {error:?}"))?;
        assert_eq!(code.as_char(), c);
    }
    Ok(())
}

/// Guards: Z and S are refused as known position codes.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Arbitrary incoming scalars need classification before a known-code value
///   exists.
/// State: none
/// Concurrency: none
#[test]
fn position_code_rejects_illegal_char() {
    assert_eq!(PositionCode::try_from('Z'), Err('Z'));
    // 'S' (stress) and 'B' (boundary) are not emitted on these tiers.
    assert_eq!(PositionCode::try_from('S'), Err('S'));
}

/// Guards: Interval grammar preserves two groups, three phone texts and their millisecond
///   endpoints.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Slash, bullet and digit bytes determine this structure dynamically.
/// State: none
/// Concurrency: none
#[test]
fn parse_phoint_groups_and_bullets() -> Result<(), Box<dyn std::error::Error>> {
    let content = "t \u{0015}0_110\u{0015} w \u{0015}110_220\u{0015} / b \u{0015}220_330\u{0015}";
    let groups =
        parse_phoint_content(content)?.map_err(|error| format!("well-formed: {error:?}"))?;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups.first().phones.len(), 2);
    assert_eq!(groups.first().phones.first().phone.as_str(), "t");
    assert_eq!(groups.first().phones.first().bullet.timing.start_ms, 0);
    assert_eq!(groups.first().phones.first().bullet.timing.end_ms, 110);
    assert_eq!(groups[1].phones.first().phone.as_str(), "b");
    Ok(())
}

/// Guards: Interval display preserves group separators and control-character bullets.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Typed intervals do not prove their exact serialized control bytes.
/// State: none
/// Concurrency: none
#[test]
fn phoint_roundtrips_via_display() -> Result<(), Box<dyn std::error::Error>> {
    let content = "t \u{0015}0_110\u{0015} w \u{0015}110_220\u{0015} / b \u{0015}220_330\u{0015}";
    let groups = parse_phoint_content(content)??;
    let tier = PhointTier::new(crate::Location::Unlocated, groups);
    assert_eq!(tier.to_string(), content);
    Ok(())
}

/// Guards: Grammar retains an inverted 60-to-5 interval for semantic validation.
/// Kind: policy
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Lexical timing admission intentionally precedes the increasing-duration
///   rule.
/// State: none
/// Concurrency: none
#[test]
fn parse_phoint_accepts_inverted_bullet() -> Result<(), Box<dyn std::error::Error>> {
    // start >= end is a validation concern (E742), not a parse error.
    let groups = parse_phoint_content("t \u{0015}60_5\u{0015}")?
        .map_err(|error| format!("parses: {error:?}"))?;
    assert_eq!(groups.first().phones.first().bullet.timing.start_ms, 60);
    assert_eq!(groups.first().phones.first().bullet.timing.end_ms, 5);
    Ok(())
}

/// Guards: A phone without its timing bullet reports `MissingBullet` with the original phone.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. A raw token must fail before construction of the complete interval.
/// State: none
/// Concurrency: none
#[test]
fn parse_phoint_rejects_dangling_phone() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        parse_phoint_content("t")?
            .err()
            .ok_or("expected an error, found a success")?,
        PhointParseError::MissingBullet("t".to_string())
    );
    Ok(())
}

/// Guards: Companion sections refuse doubled spaces, bare newlines and edge separators.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Separator bytes arrive before token proof and need the common admission
///   decision.
/// State: none
/// Concurrency: none
#[test]
fn phon_text_admission_rejects_replacement_separators() -> Result<(), Box<dyn std::error::Error>> {
    for separator in ["  ", "\n", "\r\n"] {
        assert!(
            parse_syl_content(&format!("a:N{separator}b:O"))?.is_err(),
            "{separator:?}"
        );
        assert!(
            parse_phoaln_content(&format!("a↔a{separator}b↔b"))?.is_err(),
            "{separator:?}"
        );
        assert!(
            parse_phoint_content(&format!("a{separator}\u{0015}0_1\u{0015}"))?.is_err(),
            "{separator:?}"
        );
    }
    for (prefix, suffix) in [(" ", ""), ("", " "), ("\n\t", ""), ("", "\n\t")] {
        assert!(parse_syl_content(&format!("{prefix}a:N{suffix}"))?.is_err());
        assert!(parse_phoaln_content(&format!("{prefix}a↔a{suffix}"))?.is_err());
        assert!(parse_phoint_content(&format!("{prefix}a \u{0015}0_1\u{0015}{suffix}"))?.is_err());
    }
    Ok(())
}

/// Guards: Inline tab and no-break space remain part of one lexical word.
/// Kind: policy
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The specified separator alphabet intentionally differs from Unicode
///   whitespace.
/// State: none
/// Concurrency: none
#[test]
fn non_ascii_space_characters_remain_lexical_not_word_separators()
-> Result<(), Box<dyn std::error::Error>> {
    for character in ['\t', '\u{00a0}'] {
        // Inside a phone, and in the constituent-code position, the character
        // stays part of its one word.
        for source in [format!("a:N{character}b:O"), format!("a:{character}b:O")] {
            let words = parse_syl_content(&source)?
                .map_err(|error| format!("one lexical word: {error:?}"))?;
            assert_eq!(words.len(), 1);
            assert_eq!(words.first().as_str(), source);
        }
        let groups = parse_phoint_content(&format!("a{character} \u{0015}0_1\u{0015}"))?
            .map_err(|error| format!("one timed element: {error:?}"))?;
        assert_eq!(
            groups.first().phones.first().phone.as_str(),
            format!("a{character}")
        );
    }
    Ok(())
}

/// Guards: Only admitted CHAT continuation sequences unfold into logical separators.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Physical line-ending and indentation bytes require common lexical
///   interpretation.
/// State: none
/// Concurrency: none
#[test]
fn phon_text_admission_unfolds_only_chat_continuation() -> Result<(), Box<dyn std::error::Error>> {
    for separator in [" ", "\n\t", "\r\n\t   ", " \n\t "] {
        let syllables = parse_syl_content(&format!("a:N{separator}b:O"))?
            .map_err(|error| format!("logical separator: {error:?}"))?;
        assert_eq!(
            syllables
                .iter()
                .map(SylWordText::as_str)
                .collect::<Vec<_>>(),
            ["a:N", "b:O"]
        );
        assert_eq!(
            parse_phoaln_content(&format!("a↔a{separator}b↔b"))?
                .map_err(|error| format!("logical separator: {error:?}"))?
                .len(),
            2
        );
        let intervals = parse_phoint_content(&format!("a{separator}\u{0015}0_1\u{0015}"))?
            .map_err(|error| format!("logical separator: {error:?}"))?;
        assert_eq!(intervals[0].phones.first().phone.as_str(), "a");
    }
    assert!(parse_syl_content(" ")?.is_err());
    assert!(parse_syl_content("a:N  \n\tb:O")?.is_err());
    assert_eq!(
        parse_syl_content("a:Q")?.map_err(|error| format!("semantic code retained: {error:?}"))?[0]
            .as_str(),
        "a:Q"
    );
    Ok(())
}

/// Guards: Signed, non-ASCII and overflowing interval offsets receive their distinct refusals.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The decimal grammar and numeric range must be checked on external strings
///   before offset admission.
/// State: none
/// Concurrency: none
#[test]
fn interval_offsets_require_ascii_digits_before_integer_conversion()
-> Result<(), Box<dyn std::error::Error>> {
    for offset in ["+1", "-1", "", "１", "1.0"] {
        for (start, end) in [(offset, "2"), ("0", offset)] {
            assert!(
                matches!(
                    parse_phoint_content(&format!("a \u{0015}{start}_{end}\u{0015}"))?,
                    Err(PhointParseError::NonIntegerOffset(_))
                ),
                "offset {offset:?}"
            );
        }
    }
    // `digit+` beyond the offset type is grammatical, and is refused for
    // what it is, not called a non-integer.
    for (start, end) in [("18446744073709551616", "2"), ("0", "18446744073709551616")] {
        assert!(matches!(
            parse_phoint_content(&format!("a \u{0015}{start}_{end}\u{0015}"))?,
            Err(PhointParseError::OffsetOutOfRange(_))
        ));
    }
    let groups = parse_phoint_content("a \u{0015}00_18446744073709551615\u{0015}")?
        .map_err(|error| format!("digit spelling and numeric range: {error:?}"))?;
    assert_eq!(groups.first().phones.first().bullet.timing.end_ms, u64::MAX);
    Ok(())
}

/// The `text` of a timed element excludes the bullet delimiter. A bullet
/// standing where a text belongs is refused by the grammar, at the parse
/// boundary, and no reader of a parsed tier checks for it again.
/// Guards: Bullet-only element text and empty slash groups are refused.
/// Kind: boundary
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Raw token position determines whether a control byte belongs to text or a
///   bullet.
/// State: none
/// Concurrency: none
#[test]
fn a_bullet_where_a_timed_element_text_belongs_is_a_grammar_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    let content = "\u{0015}0_1\u{0015} \u{0015}1_2\u{0015}";
    assert!(matches!(
        parse_phoint_content(content)?,
        Err(PhointParseError::InvalidText {
            reason: PhointTextError::BulletDelimiter,
            ..
        })
    ));
    assert_eq!(
        parse_phoint_content("a \u{0015}0_1\u{0015} /")?,
        Err(PhointParseError::EmptyGroup)
    );
    assert_eq!(
        parse_phoint_content("/ a \u{0015}0_1\u{0015}")?,
        Err(PhointParseError::EmptyGroup)
    );
    Ok(())
}

/// JSON cannot build a body shape no CHAT line can: an empty word, a word
/// with no pair, a group with no phone, a timed element with no text.
/// Guards: Companion JSON rejects empty parts and invalid lexical texts while preserving admitted
///   shapes.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Outside JSON arrays and fields must enter through the same nonempty and
///   token checks.
/// State: none
/// Concurrency: none
#[test]
fn json_refuses_the_empty_shapes_the_parser_cannot_produce()
-> Result<(), Box<dyn std::error::Error>> {
    for refused in [
        serde_json::json!({"words": [""]}),
        serde_json::json!({"words": ["a:N b:O"]}),
    ] {
        assert!(
            serde_json::from_value::<ModsylTier>(refused.clone()).is_err(),
            "{refused}"
        );
    }
    assert!(serde_json::from_value::<WordAlignment>(serde_json::json!({"pairs": []})).is_err());
    assert!(serde_json::from_value::<PhointGroup>(serde_json::json!({"phones": []})).is_err());
    let bullet = serde_json::to_value(crate::model::Bullet::new(crate::Location::Unlocated, 0, 1))?;
    for text in ["", "a b", "a\u{0015}", "/"] {
        let phone = serde_json::json!({"phone": text, "bullet": bullet});
        assert!(
            serde_json::from_value::<PhoneInterval>(phone).is_err(),
            "{text:?}"
        );
    }
    // The shapes the parser does produce survive the same route unchanged.
    let words = parse_phoaln_content("k↔k,a↔a")??;
    let json = serde_json::to_value(words.first())?;
    assert_eq!(
        &serde_json::from_value::<WordAlignment>(json)?,
        words.first()
    );
    let groups = parse_phoint_content("a \u{0015}0_1\u{0015}")??;
    let json = serde_json::to_value(groups.first())?;
    assert_eq!(
        &serde_json::from_value::<PhointGroup>(json)?,
        groups.first()
    );
    let tier = SylTier::new(crate::Location::Unlocated, parse_syl_content("a:N")??);
    let json = serde_json::to_value(&tier)?;
    assert_eq!(json, serde_json::json!({"words": ["a:N"]}));
    assert_eq!(serde_json::from_value::<ModsylTier>(json)?, tier);
    Ok(())
}

/// The parsed companion tiers and their parts read no key they do not
/// define, like `SylTier` and `PhoTier`.
/// Guards: Companion objects and nested records refuse unknown JSON keys.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. Rust field types cannot constrain keys in an external JSON object before
///   deserialization.
/// State: none
/// Concurrency: none
#[test]
fn companion_tier_objects_refuse_unknown_keys() -> Result<(), Box<dyn std::error::Error>> {
    let pair = r#"{"source":"a","target":"a"}"#;
    let interval = r#"{"phone":"a","bullet":{"start_ms":0,"end_ms":1}}"#;
    // Each shape reads without the extra key...
    serde_json::from_str::<WordAlignment>(&format!(r#"{{"pairs":[{pair}]}}"#))?;
    serde_json::from_str::<PhoalnTier>(&format!(r#"{{"words":[{{"pairs":[{pair}]}}]}}"#))?;
    serde_json::from_str::<PhoneInterval>(interval)?;
    serde_json::from_str::<PhointGroup>(&format!(r#"{{"phones":[{interval}]}}"#))?;
    serde_json::from_str::<PhointTier>(&format!(r#"{{"groups":[{{"phones":[{interval}]}}]}}"#))?;
    // ...and is refused with it.
    assert!(
        serde_json::from_str::<WordAlignment>(&format!(r#"{{"pairs":[{pair}],"x":1}}"#)).is_err()
    );
    assert!(serde_json::from_str::<PhoalnTier>(r#"{"words":[],"x":1}"#).is_err());
    assert!(
        serde_json::from_str::<PhoneInterval>(
            r#"{"phone":"a","bullet":{"start_ms":0,"end_ms":1},"x":1}"#
        )
        .is_err()
    );
    assert!(
        serde_json::from_str::<PhointGroup>(&format!(r#"{{"phones":[{interval}],"x":1}}"#))
            .is_err()
    );
    assert!(serde_json::from_str::<PhointTier>(r#"{"groups":[],"x":1}"#).is_err());
    Ok(())
}

/// A pair's sides are named by the public segment type in the schema,
/// each may be null, and both keys are required.
/// Guards: Alignment schema requires both nullable side keys and references the public segment
///   definition.
/// Kind: wire
/// Not a type: `PhonBody`, typed tokens and retained `NonEmptyVec` results carry grammar admission into
///   tier construction. The generated schema text and its nullable references require an observable
///   format contract.
/// State: none
/// Concurrency: none
#[test]
fn the_alignment_pair_schema_names_the_segment_type() -> Result<(), Box<dyn std::error::Error>> {
    let mut generator = schemars::SchemaGenerator::default();
    let schema = generator.root_schema_for::<AlignmentPair>();
    let text = serde_json::to_string(&schema)?;
    assert!(!text.contains("Wire"), "{text}");
    assert_eq!(
        schema.pointer("/properties/source"),
        Some(&serde_json::json!({
            "description": "The model side, or `null` for `∅`.",
            "anyOf": [{"$ref": "#/$defs/AlignmentSegment"}, {"type": "null"}]
        }))
    );
    assert_eq!(
        schema.get("required"),
        Some(&serde_json::json!(["source", "target"]))
    );
    assert!(schema.pointer("/$defs/AlignmentSegment/pattern").is_some());
    Ok(())
}
