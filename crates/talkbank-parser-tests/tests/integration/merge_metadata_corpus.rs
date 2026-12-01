//! Donor metadata admission and declaration placement from reference sources.

use super::{
    ChatFile, Header, Line, MergeError, SemanticEq, TreeSitterParser, WriteChat, strict_parse,
    strict_valid,
};
use talkbank_parser_tests::test_error::{refused_by_validation, valid_edit};

/// Guards: Merge admission preserves declaration defects and exact input roles
/// Kind: policy
/// Not a type: ErrorFreeChatFile admission keeps parsed declarations separate from raw
///   rejected-language recovery. LanguageDeclarationProblem and MergeInput close absence,
///   repetition and input role. The rejected source is parsed once, its actual raw wire is
///   captured, and that same ParseProduct consumes into native refusal before wire admission is
///   inspected. Actual E504 E501 and E507 sources must distinguish absent, repeated and rejected
///   declarations on reference versus donor, reject donor languages outside the reference set and
///   retain admitted subset speech. One duplicate E507 parse and four immutable declaration
///   serialization replays are removed.
/// State: Read-only authored language specimens, actual ParseProduct owners and local JSON imports.
///   Source models are borrowed immutably by merge admission.
/// Concurrency: No file writes, background effects, providers or shared mutable models.
#[test]
fn language_specs_preserve_merge_admission_and_input_identity() {
    use talkbank_transform::transcript_merge::{
        LanguageDeclarationProblem, merge_chat_files_by_source_order,
    };
    let parser = TreeSitterParser::new().expect("parser");
    let spec = talkbank_parser_tests::repo_paths::spec_example;
    let clean = |relative: &str| {
        strict_valid(parser.parse_chat_file(&spec(relative))).expect("legal control")
    };
    let single = clean("rules/E507/one-language.cha");
    let multiple = clean("rules/E507/two-languages.cha");
    let retained = single.unique_utterance_speakers();
    for (source, problem) in [
        (
            spec("rules/E504/no-languages-header.cha"),
            LanguageDeclarationProblem::Absent,
        ),
        (
            talkbank_parser_tests::repo_paths::spec_example("rules/E501/second-languages.cha"),
            LanguageDeclarationProblem::Repeated,
        ),
    ] {
        // An absent or repeated declaration parses, but it is invalid CHAT,
        // so it never reaches the merge: validation refuses it.
        let failure = strict_parse(parser.parse_chat_file(&source))
            .expect("the declaration parses")
            .align()
            .validated(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .expect_err("an absent or repeated @Languages is invalid");
        assert!(!failure.diagnostics().is_empty(), "{problem:?}");
    }
    // A rejected declaration never reaches the merge: its parse is not
    // admitted, and its model JSON does not import.
    let product = parser.parse_chat_file(&spec("rules/E507/tab-and-nothing.cha"));
    let talkbank_model::ParseProduct::Built { file, .. } = &product else {
        panic!("authored rejected-language model is retained");
    };
    let wire = serde_json::to_string(file).expect("wire preserves the producing raw model");
    assert!(matches!(
        talkbank_model::ErrorFreeChatFile::admit(product),
        Err(talkbank_model::ParseRefusal::ParseErrors(_))
    ));
    let refusal = talkbank_model::validation::ValidChatFile::from_json(
        &wire,
        talkbank_model::model::TranscriptName::Anonymous,
    )
    .expect_err("a rejected @Languages is not error-free");
    assert!(refusal.to_string().contains("(@Languages) did not parse"));
    let refused = merge_chat_files_by_source_order(&single, &multiple, &retained, &[]);
    assert!(
        matches!(refused, Err(MergeError::LanguageMismatch { file1, file2 })
        if file1.as_slice().iter().map(|c| c.as_str()).collect::<Vec<_>>() == ["eng"]
            && file2.as_slice().iter().map(|c| c.as_str()).collect::<Vec<_>>() == ["eng", "spa"]),
        "donor must not introduce an undeclared reference language"
    );
    let merged = merge_chat_files_by_source_order(&multiple, &single, &retained, &[])
        .expect("donor language subset is allowed");
    let reported = merged.report(|_, _| panic!("retain-all subset merge loses no speaker"));
    let output = reported.into_file();
    assert_eq!(output.utterances().count(), multiple.utterances().count());
    for (actual, expected) in output.utterances().zip(multiple.utterances()) {
        assert!(actual.semantic_eq(expected));
    }
}

/// Guards: speaker projection positions donor IDs before opening comments.
/// Kind: policy
/// Not a type: The participant join admits identities, while assembly must place the selected donor's ID before existing opening comments in the emitted header sequence.
/// State: [embedded-authored-chat]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_speaker_projection_restores_donor_id_before_opening_comments() {
    use super::{
        DonorIdx, ReferenceIdx, RelativeOrderConstraint, SourceBoundDonorSelection, UtteranceIdx,
        merge_chat_files_with_donor_selection,
    };
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ErrorCollector, SpeakerCode};

    let parser = TreeSitterParser::new().expect("parser");
    let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
    let donor = strict_valid(parser.parse_chat_file(source)).expect("reference syntax");
    let retained = SpeakerCode::new("CHI");
    // A typed speaker projection removes only records owned by the other
    // speaker; all retained values still come from the authored reference.
    let mut reference = donor.edit_copy();
    reference.lines_mut().retain(|line| match line {
        Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
        Line::Unreadable(line) => {
            panic!(
                "a test fixture holds an unreadable line: {:?}",
                line.bytes()
            )
        }
        Line::Utterance(u) => u.main.speaker == retained,
        Line::Header(header) => {
            if let Header::ID(id) = header.as_ref() {
                id.speaker.written() == Some(&retained)
            } else {
                true
            }
        }
    });
    for line in reference.document_mut().lines_mut() {
        if let Line::Header(header) = line
            && let Header::Participants { entries } = header.header_mut()
        {
            *entries = entries
                .iter()
                .filter(|entry| entry.speaker_code == retained)
                .cloned()
                .collect::<Vec<_>>()
                .into();
        }
    }
    let errors = ErrorCollector::new();
    reference.report(
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &errors,
        TranscriptName::Anonymous,
    );
    assert!(
        !errors.has_errors(),
        "projection remains valid: {:?}",
        errors.to_vec()
    );
    // Explicit correspondence comes from the original source order. Untimed
    // inputs alone do not authorize the merger to invent relative placement.
    let parents: Vec<_> = donor
        .utterances()
        .enumerate()
        .map(|(index, _)| DonorIdx::new(UtteranceIdx::new(index)))
        .collect();
    let retained_parents: Vec<_> = donor
        .utterances()
        .enumerate()
        .filter_map(|(index, u)| (u.main.speaker == retained).then_some(index))
        .collect();
    let mut order = Vec::new();
    for (reference_index, parent) in retained_parents.iter().enumerate() {
        for (donor_index, u) in donor.utterances().enumerate() {
            if u.main.speaker == retained {
                continue;
            }
            let reference = ReferenceIdx::new(UtteranceIdx::new(reference_index));
            let donor = DonorIdx::new(UtteranceIdx::new(donor_index));
            order.push(if *parent < donor_index {
                RelativeOrderConstraint::ReferenceBefore { reference, donor }
            } else {
                RelativeOrderConstraint::DonorBefore { donor, reference }
            });
        }
    }
    let reference = valid_edit(reference);
    let selection = SourceBoundDonorSelection::bind(&reference, &donor, &donor, parents)
        .expect("original donor coordinates")
        .with_relative_order(order)
        .expect("original source correspondence");
    let merged = merge_chat_files_with_donor_selection(&selection, &[retained], &[])
        .expect("source-bound donor insertion");
    let reported = merged.report(|_, _| panic!("both declared speakers remain represented"));
    let output = reported.file();
    let ids = |file: &ChatFile| {
        file.headers()
            .filter(|h| matches!(h, Header::ID(_)))
            .map(WriteChat::to_chat_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(output),
        ids(&donor),
        "donor ID follows retained ID without fabrication"
    );
    let participants = |file: &ChatFile| {
        file.headers()
            .filter(|h| matches!(h, Header::Participants { .. }))
            .map(WriteChat::to_chat_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(participants(output), participants(&donor));
    let mut comment_seen = false;
    for header in output.headers() {
        if let Header::Comment { .. } = header {
            comment_seen = true;
        } else if let Header::ID(_) = header {
            assert!(!comment_seen, "new ID must precede opening comments");
        }
    }
    assert!(
        comment_seen,
        "authored comments exercise the ordering boundary"
    );
    for speaker in donor.unique_utterance_speakers() {
        let before: Vec<_> = donor
            .utterances()
            .filter(|u| u.main.speaker == speaker)
            .collect();
        let after: Vec<_> = output
            .utterances()
            .filter(|u| u.main.speaker == speaker)
            .collect();
        assert_eq!(after.len(), before.len());
        assert!(
            before
                .iter()
                .zip(after)
                .all(|(before, after)| before.semantic_eq(after))
        );
    }
    // The merged output is a `ValidChatFile`: its declarations validated.
    let _ = output;
}

/// Guards: donor opening metadata order is preserved by a legal merge, and an ID moved after a
///   comment fails validation, so no merge receives it.
/// Kind: policy
/// Not a type: individually typed donor headers may form an inadmissible opening sequence; that
///   validation refuses it is a rule over the concrete header order.
/// State: [embedded-authored-chat]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_donor_metadata_order_is_preserved_or_refused_without_repair() {
    use talkbank_transform::transcript_merge::merge_chat_files_by_source_order;
    let parser = TreeSitterParser::new().expect("parser");
    let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
    let reference = strict_valid(parser.parse_chat_file(source)).expect("reference syntax");
    let retained = reference.unique_utterance_speakers();
    let accepted = merge_chat_files_by_source_order(&reference, &reference, &retained, &[])
        .expect("original ID-before-comment order is admitted");
    let reported = accepted.report(|_, _| panic!("retain-all loses no speaker"));
    assert_eq!(
        reported.file().utterances().count(),
        reference.utterances().count()
    );
    let comments = |file: &ChatFile| -> Vec<_> {
        file.headers()
            .filter(|header| matches!(header, Header::Comment { .. }))
            .map(WriteChat::to_chat_string)
            .collect()
    };
    let original_comments = comments(&reference);
    assert_eq!(original_comments.len(), 2, "authored opening comments");
    assert_eq!(
        comments(reported.file()),
        original_comments
            .iter()
            .chain(&original_comments)
            .cloned()
            .collect::<Vec<_>>(),
        "legal merge preserves comments from both inputs in source order"
    );

    let id_indices: Vec<_> = reference
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            matches!(line,
            Line::Header(header) if matches!(header.as_ref(), Header::ID(_)))
            .then_some(index)
        })
        .collect();
    assert_eq!(
        id_indices.len(),
        2,
        "both authored identities are witnesses"
    );
    for index in id_indices {
        let mut lines: Vec<_> = reference.lines().iter().cloned().collect();
        let id = lines.remove(index);
        let comment = lines
            .iter()
            .position(|line| {
                matches!(line,
            Line::Header(header) if matches!(header.as_ref(), Header::Comment { .. }))
            })
            .expect("authored opening comment");
        lines.insert(comment + 1, id);
        let mut donor = reference.edit_copy();
        *donor.lines_mut() = lines.into();
        // An ID after a comment is invalid CHAT (E548), so the donor never
        // reaches the merge: validation refuses it.
        let diagnostics = refused_by_validation(donor);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.code == talkbank_model::ErrorCode::IdHeaderOutOfOrder),
            "{diagnostics:?}"
        );
    }
}
