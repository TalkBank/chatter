//! Opening headers, participant reconciliation, and input preconditions.

use super::*;

// ============================================================================
// Phase A, cycle 6, @Participants concatenation
// ============================================================================

// Test state talkbank-transform-transcript-merge-tests-state: two owned CHAT source controls
// exercise parser, merge and serialized header output. Their immutable owners retain the completed
// result throughout inspection.

/// Header reconciliation rule per the user-guide contract:
/// `@Participants` is the concatenation of File 1's entries followed
/// by File 2's entries for non-retained speakers, in their original
/// order within each file.
///
/// Uses the same fixtures as cycle 3 (CHI in File 1, INV in File 2);
/// the assertion is on the header rather than the body.
/// Guards: merged participant declarations retain both source roles and source ordering
/// Kind: wire
/// Not a type: The merge proof establishes model validity, while its serialized participant line must still contain the actual CHI and INV entries in the declared source order.
/// State: [talkbank-transform-transcript-merge-tests-state]
/// Concurrency: [test-owns-parser-input-isolation]
#[test]
fn merge_header_participants_concatenates() {
    let merged = merge_to_string(
        FIX_REF_CHI_WITH_COM,
        FIX_ASR_INV_WITH_DERIVED,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    // The merged @Participants line declares BOTH retained-side
    // CHI (from File 1) AND inserted-side INV (from File 2). The
    // exact form depends on parser/serializer canonicalization, so
    // we assert on the structural content rather than a verbatim
    // string.
    let participants_line = merged
        .lines()
        .find(|line| line.starts_with("@Participants:"))
        .expect("merged output missing @Participants header");
    assert!(
        participants_line.contains("CHI"),
        "@Participants missing CHI: {participants_line}"
    );
    assert!(
        participants_line.contains("Target_Child"),
        "@Participants missing CHI's role-tag Target_Child: {participants_line}"
    );
    assert!(
        participants_line.contains("INV"),
        "@Participants missing INV (inserted-side speaker): {participants_line}"
    );
    assert!(
        participants_line.contains("Investigator"),
        "@Participants missing INV's role-tag Investigator: {participants_line}"
    );

    // Ordering: File 1's entries come first.
    let chi_pos = participants_line.find("CHI").expect("CHI must be present");
    let inv_pos = participants_line.find("INV").expect("INV must be present");
    assert!(
        chi_pos < inv_pos,
        "@Participants ordering: File 1's CHI should precede File 2's INV. \
         CHI@{chi_pos}, INV@{inv_pos} in: {participants_line}"
    );
}

// ============================================================================
// Phase A, cycle 7, @ID concatenation
// ============================================================================

/// Header reconciliation rule per the user-guide contract: `@ID` rows
/// are the concatenation of File 1's rows (verbatim, in original
/// order) followed by File 2's rows for non-retained speakers (in
/// their original order within File 2).
///
/// Uses cycle 3's fixtures. The CHI @ID row should be preserved
/// verbatim from File 1; the INV @ID row should appear after it,
/// sourced from File 2.
/// Guards: merged ID rows preserve source order and the joined participant count
/// Kind: wire
/// Not a type: Immutable merge validity prevents an unchecked result, while the emitted CHI and INV ID rows and their concrete joined count remain observable header-reconciliation output.
/// State: [talkbank-transform-transcript-merge-tests-state]
/// Concurrency: [test-owns-parser-input-isolation]
#[test]
fn merge_header_id_concatenates() {
    let (_, _, merged) = merge_fixtures(FIX_REF_CHI_WITH_COM, FIX_ASR_INV_WITH_DERIVED);
    let reported = merged.report(|_, _| {});
    assert_eq!(reported.file().participant_count(), 2);
    let merged = talkbank_model::WriteChat::to_chat_string(reported.file());

    // Collect all @ID lines from the merged output.
    let id_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@ID:"))
        .collect();

    // Exactly two @ID rows: one for CHI (from File 1), one for INV
    // (from File 2).
    assert_eq!(
        id_lines.len(),
        2,
        "merged should have two @ID rows (CHI + INV). got: {id_lines:?}"
    );

    // CHI's @ID row (assert structural content; canonicalization may
    // adjust trailing-pipe count).
    assert!(
        id_lines[0].contains("|CHI|"),
        "first @ID row should be CHI's. got: {}",
        id_lines[0]
    );
    assert!(
        id_lines[0].contains("|Target_Child|"),
        "CHI @ID row missing Target_Child role-tag. got: {}",
        id_lines[0]
    );

    // INV's @ID row.
    assert!(
        id_lines[1].contains("|INV|"),
        "second @ID row should be INV's. got: {}",
        id_lines[1]
    );
    assert!(
        id_lines[1].contains("|Investigator|"),
        "INV @ID row missing Investigator role-tag. got: {}",
        id_lines[1]
    );
}

// ============================================================================
// Phase A, cycle 8a, @Comment concatenation
// ============================================================================

/// Header reconciliation rule per the user-guide contract: `@Comment`
/// rows are the concatenation of File 1's rows followed by File 2's
/// rows, in their original order within each file. This preserves
/// donor provenance comments (ASR engine, run timestamp, processing
/// notes) into the merged file's audit trail.
///
/// Uses cycle 3's fixtures, now augmented with one `@Comment:` line
/// in each file. The retained-side comment (session metadata) and
/// the inserted-side comment (ASR provenance) must both appear, with
/// File 1's first.
/// Guards: reference and donor header comments survive in source order
/// Kind: wire
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual metadata text and cross-source concatenation
///   order are output policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_header_comments_concatenate() {
    let merged = merge_to_string(
        FIX_REF_CHI_WITH_COM,
        FIX_ASR_INV_WITH_DERIVED,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    // Collect @Comment header lines (NOT %com dependent tier lines,
    // those start with `%` not `@`).
    let comment_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Comment:"))
        .collect();

    // Expect two: File 1's session-metadata comment, then File 2's
    // ASR-provenance comment.
    assert_eq!(
        comment_lines.len(),
        2,
        "merged should have two @Comment rows. got: {comment_lines:?}"
    );

    assert!(
        comment_lines[0].contains("Session recorded 2024-09-15"),
        "first @Comment should be File 1's session metadata. got: {}",
        comment_lines[0]
    );
    assert!(
        comment_lines[1].contains("ASR engine"),
        "second @Comment should be File 2's ASR provenance. got: {}",
        comment_lines[1]
    );
}

// ============================================================================
// Phase A, cycle 8b, @Languages + @Media File-1-wins
// ============================================================================

/// Cycle-8b fixtures. The two files share `@Languages: eng` (a hard
/// precondition, language mismatch would be rejected by a later
/// cycle) but deliberately differ on the `@Media` modality field:
/// File 1 declares `video`, File 2 declares `audio`. The merge
/// contract says File 1's `@Media` wins regardless of modality, so
/// the merged output should carry `video`, not `audio`.
const FIX_REF_CYCLE8B: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tcycle8b, video
*CHI:\thello . \u{15}0_1000\u{15}
@End
";

const FIX_ASR_CYCLE8B: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tcycle8b, audio
*INV:\thi there . \u{15}2000_3000\u{15}
@End
";

/// `@Languages` passthrough: exactly one `@Languages` line in the
/// merged output, carrying File 1's value. File 2's `@Languages` (in
/// the matching-language case) is discarded silently.
/// Guards: one reference language header survives
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. The selected reference metadata authority determines
///   serialized header content.
/// State: none
/// Concurrency: none
#[test]
fn merge_header_languages_passthrough() {
    let merged = merge_to_string(
        FIX_REF_CYCLE8B,
        FIX_ASR_CYCLE8B,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    let language_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Languages:"))
        .collect();

    assert_eq!(
        language_lines.len(),
        1,
        "merged should have exactly one @Languages line. got: {language_lines:?}"
    );
    assert!(
        language_lines[0].contains("eng"),
        "@Languages should carry File 1's value 'eng'. got: {}",
        language_lines[0]
    );
}

/// `@Media` File-1-wins: exactly one `@Media` line in the merged
/// output, carrying File 1's value (including the modality field).
/// Even when File 2's `@Media` modality differs (here: audio vs
/// File 1's video), File 1's value is the one preserved.
/// Guards: reference video media wins over donor audio
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Individually valid media declarations can disagree and
///   require explicit authority policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_header_media_file1_wins() {
    let merged = merge_to_string(
        FIX_REF_CYCLE8B,
        FIX_ASR_CYCLE8B,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    let media_lines: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Media:"))
        .collect();

    assert_eq!(
        media_lines.len(),
        1,
        "merged should have exactly one @Media line. got: {media_lines:?}"
    );
    assert!(
        media_lines[0].contains("video"),
        "@Media should carry File 1's modality 'video', not File 2's 'audio'. got: {}",
        media_lines[0]
    );
    assert!(
        !media_lines[0].contains("audio"),
        "@Media should NOT contain File 2's 'audio' modality. got: {}",
        media_lines[0]
    );
}

// L2 sibling of the CLI-level `merge_no_retain_speakers_in_file1`:
// pins the exact `MergeError::RetainSpeakersMissing` variant + its
// `retain` payload so a CLI refactor cannot silently widen the
// failure into a generic "empty merge" arm.

/// File 1 has only `*PAR:` utterances; the retain set is `["CHI"]`.
/// `merge_chat_files` must refuse before any timeline / language check,
/// retain-set membership is the most fundamental shape question
/// (without any retained-speaker utterance, the entire merge is
/// ill-defined regardless of every other invariant).
const FIX_REF_PAR_ONLY_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR Participant
@ID:\teng|corpus|PAR|||||Participant|||
@Media:\tprecond, audio
*PAR:\tsome utterance . \u{15}0_1000\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::RetainSpeakersMissing { retain }`
/// when File 1 declares no utterances for any speaker in the retain
/// set. The variant's `retain` payload echoes the caller's input set
/// so an operator reading the error knows *which* set was searched
/// for.
/// Guards: missing retained speakers refuse echoing the requested set
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Caller retain selection can be absent from the real
///   source speaker population.
/// State: none
/// Concurrency: none
#[test]
fn merge_no_retain_speakers_in_file1_returns_err() {
    let retain = vec![SpeakerCode::new("CHI")];
    let err = merge_to_string(
        FIX_REF_PAR_ONLY_L2,
        FIX_ASR_INV_PRECOND_L2,
        &retain,
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when File 1 has no utterances for any retain-set speaker");

    let MergeError::RetainSpeakersMissing { retain: echoed } = err else {
        panic!("expected MergeError::RetainSpeakersMissing, got: {err:?}");
    };
    assert_eq!(
        echoed, retain,
        "retain payload should echo the caller's input, got: {echoed:?}"
    );
}

// L2 sibling of `merge_no_timeline_in_file1`: pins the
// `MergeError::NoTimelineInFile1` variant against silent widening.

/// File 1 with retained-speaker utterances that lack time bullets.
/// The CHAT parser accepts unbulleted main tiers (legacy hand
/// transcripts often have them), but the merge needs a shared
/// timeline to position File 2's content against.
const FIX_REF_CHI_NO_BULLETS_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tprecond, audio, unlinked
*CHI:\thello there .
*CHI:\tgoodbye .
@End
";

const FIX_ASR_INV_PRECOND_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tprecond, audio
*INV:\tasr turn . \u{15}500_1500\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::NoTimelineInFile1` when File 1
/// contains retained-speaker utterances but none of them carry a
/// time bullet. The merge has no shared timeline to anchor File 2's
/// content against, so it must refuse rather than emit a
/// meaningless start-time-less concatenation.
/// Guards: timeline merge refuses an untimed reference
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. A source can be valid CHAT yet lack the timing evidence
///   this merge mode requires.
/// State: none
/// Concurrency: none
#[test]
fn merge_no_timeline_in_file1_returns_err() {
    let err = merge_to_string(
        FIX_REF_CHI_NO_BULLETS_L2,
        FIX_ASR_INV_PRECOND_L2,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when File 1 has no bulleted utterances");

    assert!(
        matches!(err, MergeError::NoTimelineInFile1),
        "expected MergeError::NoTimelineInFile1, got: {err:?}"
    );
}

// L2 sibling of `merge_language_mismatch`: pins the
// `MergeError::LanguageMismatch` variant + both files' code-list
// payloads against silent widening into a generic header-mismatch
// arm.

/// File 1 declares `@Languages: eng`. The retained speaker has a
/// time-bulleted utterance, so the timeline + retain preconditions
/// are satisfied; the only failing precondition is language equality.
const FIX_REF_CHI_ENG_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tprecond_lang, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

/// File 2 declares `@Languages: yue` (Cantonese). Same media key as
/// File 1, but the language disagreement must trigger refusal.
const FIX_ASR_INV_YUE_L2: &str = "@UTF8
@Begin
@Languages:\tyue
@Participants:\tINV Investigator
@ID:\tyue|corpus|INV|||||Investigator|||
@Media:\tprecond_lang, audio
*INV:\t你好 . \u{15}500_1500\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::LanguageMismatch` carrying both
/// files' declared `@Languages` codes when they disagree. Cross-language
/// merging would corrupt downstream language-aware stages (morphotag,
/// alignment, segmentation), so the merge refuses on disagreement
/// rather than emitting a mixed-language file.
/// Guards: language disagreement refuses carrying both actual language sets
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Individually admitted source vocabularies need
///   cross-source containment admission.
/// State: none
/// Concurrency: none
#[test]
fn merge_language_mismatch_returns_err() {
    let err = merge_to_string(
        FIX_REF_CHI_ENG_L2,
        FIX_ASR_INV_YUE_L2,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when @Languages disagree");

    let MergeError::LanguageMismatch { file1, file2 } = err else {
        panic!("expected MergeError::LanguageMismatch, got: {err:?}");
    };
    // The payload preserves each file's declared codes so the
    // operator can see *which* language pair was in conflict
    // without re-reading the inputs.
    let f1_codes: Vec<String> = file1
        .as_slice()
        .iter()
        .map(|c| c.as_str().to_string())
        .collect();
    let f2_codes: Vec<String> = file2
        .as_slice()
        .iter()
        .map(|c| c.as_str().to_string())
        .collect();
    assert_eq!(
        f1_codes,
        vec!["eng".to_string()],
        "file1 codes should be [eng], got {f1_codes:?}"
    );
    assert_eq!(
        f2_codes,
        vec!["yue".to_string()],
        "file2 codes should be [yue], got {f2_codes:?}"
    );
}

// L2 sibling of `merge_ambiguous_speaker`: pins the
// `MergeError::AmbiguousSpeaker` variant and its `speaker` payload
// against silent widening into a generic precondition arm.

/// File 1 has both CHI (retain set) and INV (non-retained, hand-coded
/// clinician). File 2 also attributes utterances to INV. With
/// `--retain CHI`, INV is the ambiguous code: the merge cannot pick
/// between File 1's hand-coded INV and File 2's ASR INV.
const FIX_REF_CHI_PLUS_INV_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tambig, audio
*CHI:\thello there . \u{15}0_1000\u{15}
*INV:\thand-coded clinician turn . \u{15}1500_2500\u{15}
@End
";

const FIX_ASR_INV_AMBIG_L2: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tambig, audio
*INV:\tasr generated clinician turn . \u{15}3000_4000\u{15}
@End
";

/// `merge_chat_files` returns `MergeError::AmbiguousSpeaker { speaker }`
/// when a speaker code outside the retain set appears in both files.
/// The payload names the conflicting code so the operator can either
/// add it to `--retain` (favoring File 1's version) or rename File 2's
/// usage as a preprocessing step.
/// Guards: shared active nonretained speaker refuses with actual identity
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Source role identity can be ambiguous across two
///   independently valid files.
/// State: none
/// Concurrency: none
#[test]
fn merge_ambiguous_speaker_returns_err() {
    let err = merge_to_string(
        FIX_REF_CHI_PLUS_INV_L2,
        FIX_ASR_INV_AMBIG_L2,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err("merge should refuse when a non-retained speaker code appears in both files");

    let MergeError::AmbiguousSpeaker { speaker } = err else {
        panic!("expected MergeError::AmbiguousSpeaker, got: {err:?}");
    };
    assert_eq!(
        speaker,
        SpeakerCode::new("INV"),
        "expected ambiguous speaker = INV, got: {speaker:?}"
    );
}

// ============================================================================
// Dedupe-on-insert: file1 already declares a participant the donor also uses
// ============================================================================

/// File 1 fixture: reference transcript that vestigially declares `INV`
/// (a placeholder header row) but has zero `*INV:` utterances. This shape
/// occurs in real corpora, where a transcriber declares an investigator who
/// then says nothing on the recording.
const FIX_REF_VESTIGIAL_INV: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

/// File 2 fixture: donor with real `INV` content using the same code and
/// role as file1's vestigial declaration.
const FIX_DONOR_REAL_INV: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// When file1 declares a participant code with zero utterances and
/// matching role, and the donor uses that same code with real content,
/// the merge must dedupe silently: exactly one `@Participants`/`@ID`
/// declaration for that code in the output, and the donor's utterances
/// merged in under it.
/// Guards: matching vestigial donor declaration coalesces once without losing donor speech
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual absence of manual speech and metadata equivalence
///   determine the deduplication policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_dedupes_vestigial_participant_declaration() {
    let merged = merge_to_string(
        FIX_REF_VESTIGIAL_INV,
        FIX_DONOR_REAL_INV,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed: file1's INV declaration is vestigial and matches the donor's");

    let participants_count = merged.matches("@Participants:").count();
    assert_eq!(
        participants_count, 1,
        "expected exactly one @Participants header line; got {participants_count}\n{merged}"
    );
    let inv_entry_count = merged.matches("INV Investigator").count();
    assert_eq!(
        inv_entry_count, 1,
        "@Participants line must declare 'INV Investigator' exactly once; got:\n{merged}"
    );
    let inv_id_count = merged
        .lines()
        .filter(|l| l.starts_with("@ID:") && l.contains("|INV|"))
        .count();
    assert_eq!(
        inv_id_count, 1,
        "expected exactly one @ID row for INV; got {inv_id_count}\n{merged}"
    );
    assert!(
        merged.contains("*INV:\thow are you today . \u{15}1000_2500\u{15}"),
        "donor's INV utterance must be merged in under the shared code.\n{merged}"
    );
}

/// File 2 fixture: donor's INV entry has a DIFFERENT role than file1's
/// vestigial declaration (Investigator vs. a generic Adult), a metadata
/// conflict that must refuse rather than silently pick one side.
const FIX_DONOR_INV_ROLE_CONFLICT: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Adult
@ID:\teng|corpus|INV|||||Adult|||
@Media:\tvestigial, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// File 1 fixture: file1's vestigial `INV` declaration carries a real,
/// specific name ("Bob"), same role as file1's other vestigial fixture.
const FIX_REF_VESTIGIAL_INV_NAMED: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Bob Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

/// File 2 fixture: donor's `INV` entry has the SAME role as file1's
/// vestigial declaration (Investigator) but a DIFFERENT specific name
/// ("Carol" vs. file1's "Bob"), a metadata conflict on the name
/// dimension alone that must refuse rather than silently pick one
/// side's name.
const FIX_DONOR_INV_NAME_CONFLICT: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Carol Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tvestigial, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// Guards: a shared vestigial declaration with different roles or different
///   supplied names refuses reconciliation and names the two observed roles.
/// Kind: boundary
/// Not a type: Each input admits its own participant declaration. The role
///   values and the two supplied names still have to agree across the same code.
/// State: Immutable synthetic transcript fixtures. Both cases share one parsed
///   named reference and supply independently admitted donor declarations.
/// Concurrency: Each test invocation owns all parsed models.
#[test]
fn merge_refuses_conflicting_vestigial_participant_metadata() {
    let reference = valid_fixture(FIX_REF_VESTIGIAL_INV_NAMED);
    let retain = [SpeakerCode::new("CHI")];
    let strip = default_strip_tiers();
    for (source, expected_role) in [
        (FIX_DONOR_INV_ROLE_CONFLICT, "Adult"),
        (FIX_DONOR_INV_NAME_CONFLICT, "Investigator"),
    ] {
        let donor = valid_fixture(source);
        assert!(matches!(
            merge_chat_files(&reference, &donor, &retain, &strip),
            Err(MergeError::ParticipantAlreadyDeclared { speaker, file1_role, donor_role })
                if speaker.as_str() == "INV" && file1_role.to_string() == "Investigator"
                    && donor_role.to_string() == expected_role
        ));
    }
}

/// File 1 fixture: `INV` has REAL utterances in file1 (not vestigial) and
/// is not in `--retain`. Colliding with a donor `INV` must refuse, same
/// as the role-conflict case, even though the roles happen to match.
const FIX_REF_NONVESTIGIAL_INV: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child, INV Investigator
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tnonvestigial, audio
*CHI:\thello there . \u{15}0_1000\u{15}
*INV:\thi yourself . \u{15}1000_2000\u{15}
@End
";

/// Donor fixture: `INV` is declared in `@Participants`/`@ID` but has ZERO
/// real utterances (the donor only utters via `SIS`). This isolates the
/// "file1 nonvestigial" branch of the new precondition: the pre-existing
/// `AmbiguousSpeaker` check only inspects UTTERANCE-bearing speakers in
/// File 2 (`unique_utterance_speakers`), so a donor `INV` with zero
/// utterances never reaches that check at all. `ParticipantAlreadyDeclared`
/// is the only check that can refuse this pairing, since it looks at
/// FILE 1's utterance count for the colliding code, not the donor's.
const FIX_DONOR_DECLARED_INV_NO_UTTERANCES: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator, SIS Sibling
@ID:\teng|corpus|INV|||||Investigator|||
@ID:\teng|corpus|SIS|||||Sibling|||
@Media:\tnonvestigial, audio
*SIS:\thi there . \u{15}1000_2000\u{15}
@End
";

/// Guards: active reference declaration cannot coalesce as vestigial
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Actual utterance membership distinguishes active source
///   identity from unused metadata.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_on_nonvestigial_declared_participant() {
    let err = merge_to_string(
        FIX_REF_NONVESTIGIAL_INV,
        FIX_DONOR_DECLARED_INV_NO_UTTERANCES,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect_err(
        "merge must refuse: file1's INV is not vestigial (has real utterances), even \
         though the donor never actually utters as INV",
    );

    assert!(
        matches!(err, MergeError::ParticipantAlreadyDeclared { .. }),
        "expected ParticipantAlreadyDeclared; got: {err}"
    );
}

// ============================================================================
// @Languages subset matching: donor (ASR, monolingual) vs. reference
// (hand-coded, multilingual)
// ============================================================================

const FIX_REF_BILINGUAL: &str = "@UTF8
@Begin
@Languages:\teng, spa
@Participants:\tCHI Target_Child
@ID:\teng, spa|corpus|CHI|2;06.||||Target_Child|||
@Media:\tlangs, audio
*CHI:\thello there . \u{15}0_1000\u{15}
@End
";

const FIX_DONOR_MONOLINGUAL_ENG: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tlangs, audio
*INV:\thow are you today . \u{15}1000_2500\u{15}
@End
";

/// Reference declares [eng, spa]; donor declares [eng], a strict subset whose
/// primary is the reference's primary: the legal control for the primary rule.
/// Guards: a donor declaring only the reference's primary is admitted, preserving the reference list
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. Runtime source language sets determine the selected
///   containment policy.
/// State: none
/// Concurrency: none
#[test]
fn merge_succeeds_when_donor_languages_are_a_subset_of_reference() {
    let merged = merge_to_string(
        FIX_REF_BILINGUAL,
        FIX_DONOR_MONOLINGUAL_ENG,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("donor's [eng] is a subset of reference's [eng, spa]; merge must succeed");
    assert!(
        merged.contains("@Languages:\teng, spa"),
        "merged output must carry file1's (reference's) @Languages verbatim.\n{merged}"
    );
}

/// A donor whose primary language is not the reference's primary is refused,
/// whether it reorders the reference's languages or declares only its second.
/// Guards: a donor primary differing from the reference primary refuses with both typed codes,
///   instead of moving every unmarked donor utterance into the reference's primary language
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   both declarations are individually admitted, and the cross-source relation between their
///   primaries is a property of the concrete pair of inputs.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_when_donor_primary_language_differs() {
    for donor_languages in ["spa, eng", "spa"] {
        let donor = FIX_DONOR_MONOLINGUAL_ENG
            .replace(
                "@Languages:\teng",
                &format!("@Languages:\t{donor_languages}"),
            )
            .replace("@ID:\teng|", "@ID:\tspa|");
        let err = merge_to_string(
            FIX_REF_BILINGUAL,
            &donor,
            &[SpeakerCode::new("CHI")],
            &default_strip_tiers(),
        )
        .expect_err("a donor primary other than the reference primary must refuse");
        let MergeError::PrimaryLanguageMismatch { reference, donor } = err else {
            panic!("expected PrimaryLanguageMismatch for {donor_languages}; got: {err}");
        };
        assert_eq!(
            (reference.as_str(), donor.as_str()),
            ("eng", "spa"),
            "{donor_languages}"
        );
    }
}

/// Reference declares [eng] only; donor declares [eng, spa]. Donor is
/// over-claiming relative to reference; must still refuse.
/// Guards: donor language superset refuses cross-source admission
/// Kind: policy
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. The inverse source relation must not accidentally
///   inherit subset acceptance.
/// State: none
/// Concurrency: none
#[test]
fn merge_refuses_when_donor_languages_exceed_reference() {
    let err = merge_to_string(
        FIX_DONOR_MONOLINGUAL_ENG, // reused as file1: declares only eng
        FIX_REF_BILINGUAL,         // reused as file2: declares eng, spa
        &[SpeakerCode::new("INV")],
        &default_strip_tiers(),
    )
    .expect_err("donor declaring spa when reference only declares eng must refuse");
    assert!(
        matches!(err, MergeError::LanguageMismatch { .. }),
        "expected LanguageMismatch; got: {err}"
    );
}

// ============================================================================
// Regression: File 1 with no row of a kind the donor has
// ============================================================================

/// File 1 with NO `@Comment` at all, which is the ordinary shape of a
/// hand-coded reference transcript.
const FIX_REF_NO_COMMENT: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|2;06.||||Target_Child|||
@Media:\tnocomment, audio
*CHI:\thello there . \u{15}500_1500\u{15}
@End
";

/// A donor carrying exactly the provenance the merge contract promises to
/// preserve: which engine produced it, and when.
const FIX_ASR_WITH_PROVENANCE: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tINV Investigator
@ID:\teng|corpus|INV|||||Investigator|||
@Media:\tnocomment, audio
@Comment:\tASR engine rev. Unchecked output of ASR model.
@Comment:\t[ba3 transcribe | asr=rev | 2026-07-10T14:51:52-04:00]
*INV:\tgo on then . \u{15}2000_3000\u{15}
@End
";

/// A donor `@Comment` must survive even when File 1 has none of its own.
///
/// The rule is "File 1's rows, then File 2's rows", and it was implemented as
/// "insert File 2's rows after File 1's LAST row of that kind". With no such
/// row there is no insertion point, and the donor's rows were dropped in
/// silence.
///
/// That is not a corner case. A hand-coded reference usually carries no
/// `@Comment` at all, so the common shape was the broken one, and what
/// disappeared was exactly the provenance the merge exists to carry into the
/// audit trail: 1,014 rows across one 345-session corpus.
///
/// Found by diffing this merge against an independent implementation of the
/// same job rather than by any gate here, which is why the regression test is
/// written from the outside in: it asserts the CONTENT survived, not which
/// branch ran.
/// Guards: all donor comments survive in order without reference comments
/// Kind: wire
/// Not a type: SourceBoundDonorSelection binds exact reference/original/selected donor provenance;
///   ReferenceIdx and DonorIdx are distinct, draft validation consumes editable state, and Merged
///   carries complete origin/fate records. An empty reference comment set must not suppress real
///   donor provenance text.
/// State: none
/// Concurrency: none
#[test]
fn donor_comments_survive_a_reference_that_has_none() {
    let merged = merge_to_string(
        FIX_REF_NO_COMMENT,
        FIX_ASR_WITH_PROVENANCE,
        &[SpeakerCode::new("CHI")],
        &default_strip_tiers(),
    )
    .expect("merge should succeed on valid inputs");

    let comments: Vec<&str> = merged
        .lines()
        .filter(|line| line.starts_with("@Comment:"))
        .collect();

    assert_eq!(
        comments.len(),
        2,
        "both donor @Comment rows should survive. got: {comments:?}"
    );
    assert!(
        comments[0].contains("ASR engine"),
        "donor rows keep their original order. got: {}",
        comments[0]
    );
    assert!(
        comments[1].contains("ba3 transcribe"),
        "donor rows keep their original order. got: {}",
        comments[1]
    );
}
