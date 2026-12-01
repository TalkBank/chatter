//! Writer refusal is an external-boundary contract, exercised on parsed CHAT.
//!
//! This checks propagation and prefix preservation, not the correctness of the
//! canonical spelling (the reference roundtrip tests own that obligation).

use std::fmt::{self, Write};
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::WriteChat;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;
use talkbank_parser_tests::test_error::valid_copy;

#[path = "word_spelling_corpus.rs"]
mod word_spelling_contracts;

#[path = "word_combination_batch_corpus.rs"]
mod word_combination_batch_contracts;

#[path = "json_sink_corpus.rs"]
mod json_sink_contracts;

#[path = "header_output_corpus.rs"]
mod header_output_contracts;

#[path = "walk_view_corpus.rs"]
mod walk_view_contracts;

#[path = "bullet_body_corpus.rs"]
mod bullet_body_contracts;

#[path = "scoped_marker_corpus.rs"]
mod scoped_marker_contracts;

#[path = "event_display_corpus.rs"]
mod event_display_contracts;

// Test concurrency talkbank-parser-tests-serialization-sink-corpus-isolation: each contract owns
// its parsed models and writer states; shared fixture files are read-only. Prefix/failure rows
// deliberately exercise distinct effect boundaries.

// Test state talkbank-parser-tests-serialization-sink-corpus-state: immutable canonical
// reference/error corpora provide source-backed payloads. Write/Display effects use local
// accepting and finite refusing doubles, not real output files.

/// Guards: all four group constructors preserve actual payload spans output and sink refusal
/// Kind: contract
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Owned payload transfer and native group serialization remain semantic behavior
///   over canonical source models.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn reference_group_construction_preserves_payload_spans_and_output() {
    use talkbank_model::model::{
        BracketedItems, ContentStructure, Descend, Group, GroupKind, GroupRef, PhoGroup, Quotation,
        SinGroup,
    };
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut witnessed = [0usize; 4];
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference syntax");
        if fixture.path().file_name().and_then(|name| name.to_str())
            == Some("phon-constituent-controls.cha")
        {
            let errors = talkbank_model::ErrorCollector::new();
            assert!(
                file.document()
                    .clone()
                    .validate_construction(
                        talkbank_model::RuleSelection::new(),
                        &errors,
                        talkbank_model::model::TranscriptName::Anonymous,
                    )
                    .is_ok(),
                "authored constituent control must validate: {:?}",
                errors.into_vec()
            );
        }
        for utterance in file.utterances() {
            for item in &utterance.main.content.content {
                item.structure().walk(&mut |structure| {
                    if let ContentStructure::Group(group) = structure {
                        let content = group.content();
                        // The content-only public writer is distinct from the
                        // enclosing group's spacing/decoration policy.
                        let writes = assert_writer_refusals(content, fixture.path());
                        assert_eq!(writes > 0, !content.is_empty());
                        let transferred = content.content.clone().into_iter().collect();
                        let restored = BracketedItems::new(transferred);
                        assert_eq!(
                            restored, content.content,
                            "owned transfer preserves bracketed items and spans"
                        );
                        let count = content.content.iter().count();
                        match group {
                            GroupRef::Angle(view) => {
                                assert_eq!(group.kind(), GroupKind::Angle);
                                assert_eq!(group.location(), view.location);
                                let original = view.group;
                                let mut rebuilt = Group::new(original.location, content.clone())
                                    .with_trailing_space("");
                                assert!(
                                    rebuilt.trailing_space.is_none(),
                                    "empty decoration adds no whitespace"
                                );
                                if let Some(space) = &original.trailing_space {
                                    rebuilt = rebuilt.with_trailing_space(space.clone());
                                }
                                assert_eq!(rebuilt.location, original.location);
                                assert_eq!(rebuilt.len(), count);
                                assert_eq!(rebuilt.is_empty(), count == 0);
                                assert_eq!(rebuilt.to_chat_string(), original.to_chat_string());
                                assert_writer_refusals(&rebuilt, fixture.path());
                                witnessed[0] += 1;
                            }
                            GroupRef::Quotation(view) => {
                                assert_eq!(group.kind(), GroupKind::Quotation);
                                assert_eq!(group.location(), view.location);
                                let rebuilt = Quotation::new(
                                    talkbank_model::Location::Unlocated,
                                    content.clone(),
                                );
                                let located =
                                    Quotation::new(view.quotation.location, content.clone());
                                assert_eq!(located.location, view.quotation.location);
                                assert_eq!(rebuilt.len(), count);
                                assert_eq!(rebuilt.is_empty(), count == 0);
                                assert_eq!(
                                    rebuilt.to_chat_string(),
                                    view.quotation.to_chat_string()
                                );
                                assert_eq!(located.to_chat_string(), rebuilt.to_chat_string());
                                assert_writer_refusals(&rebuilt, fixture.path());
                                witnessed[1] += 1;
                            }
                            GroupRef::Pho(original) => {
                                assert_eq!(group.kind(), GroupKind::Pho);
                                assert_eq!(group.location(), original.location);
                                let rebuilt = PhoGroup::new(original.location, content.clone());
                                assert_eq!(rebuilt.len(), count);
                                assert_eq!(rebuilt.is_empty(), count == 0);
                                assert_eq!(rebuilt.to_chat_string(), original.to_chat_string());
                                assert_writer_refusals(&rebuilt, fixture.path());
                                witnessed[2] += 1;
                            }
                            GroupRef::Sin(original) => {
                                assert_eq!(group.kind(), GroupKind::Sin);
                                assert_eq!(group.location(), original.location);
                                let rebuilt = SinGroup::new(original.location, content.clone());
                                assert_eq!(rebuilt.len(), count);
                                assert_eq!(rebuilt.is_empty(), count == 0);
                                assert_eq!(rebuilt.to_chat_string(), original.to_chat_string());
                                assert_writer_refusals(&rebuilt, fixture.path());
                                witnessed[3] += 1;
                            }
                        }
                    }
                    Descend::Into
                });
            }
        }
    }
    assert!(
        witnessed.iter().all(|count| *count > 0),
        "all four group families must have reference witnesses: {witnessed:?}"
    );
}

/// Mutable traversal is an ownership view, not permission to discard annotations.
/// Guards: mutable container edits preserve source structure and annotations.
/// Kind: wire
/// Not a type: The canonical fixture retains immutable native parse admission while an independent edit owns mutation. Corresponding source and mutable views are borrowed directly through recursion. Native lowering must retain the actual authored annotations and mutable view projection must preserve their concrete order and complete model. The shared early-exit callback must return the original first leaf exactly once for each selected domain.
/// State: The immutable canonical ChatFixture shares its actual clean native parse. One independent editable model per fixture supplies mutable references. In-memory writer doubles observe deliberate separator output refusal through the shared correspondence helper. No filesystem publication process network or clock is required.
/// Concurrency: Immutable corpus admission is OnceLock shared. Each test owns its edit and sink doubles while original model borrows remain immutable.
#[test]
fn reference_mutable_container_views_preserve_structure_and_annotations() {
    use talkbank_model::model::{ContainerMut, ContentStructure, GroupKind, Line};

    fn compare(
        expected: ContentStructure<'_>,
        actual: Option<ContainerMut<'_>>,
        witnessed: &mut [usize; 6],
    ) {
        let (original, content) = match (expected, actual) {
            (ContentStructure::Group(group), Some(ContainerMut::Group(mutable))) => {
                let (kind, annotations, content) = mutable.into_parts();
                assert_eq!(kind, group.kind());
                assert_eq!(annotations, group.scoped_annotations());

                let index = match kind {
                    GroupKind::Angle => 0,
                    GroupKind::Quotation => 1,
                    GroupKind::Pho => 2,
                    GroupKind::Sin => 3,
                };
                witnessed[index] += 1;
                (group.content(), content)
            }
            (ContentStructure::Retrace(retrace), Some(ContainerMut::Retrace(content))) => {
                witnessed[4] += 1;
                (&retrace.inner().content, content)
            }
            (ContentStructure::Word(_) | ContentStructure::Leaf(_), None) => {
                witnessed[5] += 1;
                return;
            }
            _ => panic!("read-only and mutable container views disagree"),
        };
        for (original, item) in original.content.iter().zip(&mut content.content) {
            compare(original.structure(), item.container_mut(), witnessed);
        }
    }

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut witnessed = [0; 6];
    let mut separators = 0;
    for fixture in corpus.fixtures() {
        let original = fixture
            .parsed_tree_sitter(&parser)
            .expect("reference syntax");
        let mut file = original.edit_copy();
        for (original_line, line) in original.lines().iter().zip(file.lines_mut()) {
            let (Line::Utterance(original_turn), Line::Utterance(utterance)) =
                (original_line, line)
            else {
                continue;
            };
            separators += walk_view_contracts::assert_walk_views(
                utterance.edit_tiers().main.content.content.as_mut_slice(),
                fixture.source(),
                fixture.path(),
            );
            for (original, item) in original_turn
                .main
                .content
                .content
                .iter()
                .zip(&mut utterance.edit_tiers().main.content.content)
            {
                compare(original.structure(), item.container_mut(), &mut witnessed);
            }
            assert_eq!(
                utterance.tiers(),
                original_turn.tiers(),
                "authored tiers and geometry survive inspection"
            );
            assert!(utterance.parse_health().is_unknown());
            assert!(utterance.alignments().is_none());
        }
        assert_eq!(
            file.document().unvalidated_text().into_unvalidated_string(),
            original
                .document()
                .unvalidated_text()
                .into_unvalidated_string(),
            "mutable inspection preserves authored serialization"
        );
    }
    assert!(
        witnessed.iter().all(|count| *count > 0),
        "all container and leaf families need witnesses: {witnessed:?}"
    );
    assert!(
        separators > 0,
        "separator adapters require reference witnesses"
    );
}

#[derive(Default)]
struct ObservedWrites {
    output: String,
    calls: usize,
}

impl Write for ObservedWrites {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.calls += 1;
        self.output.push_str(text);
        Ok(())
    }
}

/// Once the sink refuses, it cannot resume accepting output.
enum SinkState<'a> {
    Writable {
        remaining_calls: usize,
        unwritten: &'a str,
    },
    Refused,
}

struct RefusingWriter<'a>(SinkState<'a>);

impl<'a> RefusingWriter<'a> {
    fn after_calls(expected: &'a str, accepted_calls: usize) -> Self {
        Self(SinkState::Writable {
            remaining_calls: accepted_calls,
            unwritten: expected,
        })
    }

    fn assert_refused(self) {
        assert!(matches!(self.0, SinkState::Refused));
    }
}

impl Write for RefusingWriter<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        match &mut self.0 {
            SinkState::Writable {
                remaining_calls: 0, ..
            } => {
                self.0 = SinkState::Refused;
                Err(fmt::Error)
            }
            SinkState::Writable {
                remaining_calls,
                unwritten,
            } => {
                *unwritten = unwritten
                    .strip_prefix(text)
                    .expect("accepted writes preserve the normal output prefix");
                *remaining_calls -= 1;
                Ok(())
            }
            SinkState::Refused => panic!("serializer continued after writer refusal"),
        }
    }
}

/// Guards: reference documents headers lines and utterance displays propagate refusal at every
///   write boundary
/// Kind: boundary
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Each individual Write callback may externally fail after a different accepted
///   prefix.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn reference_serialization_propagates_every_writer_refusal() {
    use talkbank_model::model::Line;
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let parser = TreeSitterParser::new().expect("parser");
    let mut utterance_witnesses = 0;
    let mut line_witnesses = [0; 2];
    let mut headers = header_output_contracts::HeaderWitnesses::default();
    for fixture in corpus.fixtures() {
        let parsed = strict_parse(parser.parse_chat_file(fixture.source()))
            .expect("canonical reference parses");
        // The document writer belongs to a valid transcript, and every
        // reference file is one.
        assert!(assert_writer_refusals(&valid_copy(&parsed), fixture.path()) > 0);
        headers.observe(&parsed, fixture.path());
        // Public line dispatch must preserve the owned payload's CHAT output
        // and propagate sink failure for both variants, not merely work when
        // a document writer bypasses this layer and visits the payload itself.
        for line in parsed.lines() {
            let (kind, expected) = match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Header(header) => (0, header.header().to_chat_string()),
                Line::Utterance(utterance) => (1, utterance.to_chat_string()),
            };
            assert_eq!(
                line.to_chat_string(),
                expected,
                "{}",
                fixture.path().display()
            );
            assert!(assert_writer_refusals(line, fixture.path()) > 0);
            line_witnesses[kind] += 1;
        }
        for utterance in parsed.utterances() {
            let output = utterance.to_chat_string();
            assert_eq!(utterance.to_chat(), output);
            assert_eq!(utterance.to_string(), output);
            assert!(assert_display_refusals(utterance, fixture.path()) > 0);
            utterance_witnesses += 1;
        }
    }
    assert!(
        utterance_witnesses > 0,
        "utterance output requires source witnesses"
    );
    headers.assert_reference_witnesses();
    assert!(line_witnesses.into_iter().all(|count| count > 0));
}

/// Guards: both recovered and clean spec models propagate output refusal without acquiring validity
/// Kind: boundary
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Actual rejected source models and their diagnostic output remain distinct
///   serializer inputs.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn spec_serialization_propagates_writer_refusal_without_certifying_recovery() {
    use talkbank_model::model::{ContentStructure, Descend};
    let corpus = ChatCorpus::specification().expect("canonical specification corpus");
    let parser = TreeSitterParser::new().expect("parser");
    let mut boundaries = [0; 2];
    let mut diagnostic_boundaries = 0;
    let mut group_boundaries = [0; 2];
    let mut headers = header_output_contracts::HeaderWitnesses::default();
    for fixture in corpus.fixtures() {
        let diagnostics = talkbank_model::ErrorCollector::new();
        let parsed = parser.parse_chat_file_streaming(fixture.source(), &diagnostics);
        headers.observe(&parsed, fixture.path());
        // Keep recovery observable, but never interpret its serialization as
        // a validity certificate or as the original source's canonical form.
        let diagnostics = talkbank_model::ParseErrors::from(diagnostics.into_vec());
        let recovered = usize::from(!diagnostics.is_empty());
        // A model that may hold recovery has no document writer; each of its
        // utterances still writes, and must propagate every refusal.
        for utterance in parsed.utterances() {
            boundaries[recovered] += assert_writer_refusals(utterance, fixture.path());
        }
        for utterance in parsed.utterances() {
            for item in &utterance.main.content.content {
                item.structure().walk(&mut |structure| {
                    if let ContentStructure::Group(group) = structure {
                        let content = group.content();
                        let writes = assert_writer_refusals(content, fixture.path());
                        assert_eq!(writes > 0, !content.is_empty());
                        group_boundaries[recovered] += writes;
                    }
                    Descend::Into
                });
            }
        }
        let expected: String = diagnostics
            .errors
            .iter()
            .map(|error| format!("{error}\n"))
            .collect();
        assert_eq!(
            diagnostics.to_string(),
            expected,
            "diagnostic display retains order and line boundaries"
        );
        diagnostic_boundaries += assert_display_refusals(&diagnostics, fixture.path());
    }
    assert!(
        boundaries.iter().all(|count| *count > 0),
        "both clean and recovered models need real write-boundary witnesses: {boundaries:?}"
    );
    assert!(
        diagnostic_boundaries > 0,
        "spec diagnostics must exercise failing output sinks"
    );
    headers.assert_spec_witnesses();
    assert!(
        group_boundaries.into_iter().all(|count| count > 0),
        "clean and recovered spec models must both exercise group content sinks"
    );
    eprintln!(
        "spec writer boundaries: clean={}, recovered={}",
        boundaries[0], boundaries[1]
    );
}

/// Guards: accepted and rejected admission outputs and the recovered-parse refusal all propagate
///   sink refusal
/// Kind: boundary
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Each legal outcome's external writer may fail independently of its admission
///   capability.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn canonical_admission_outputs_propagate_every_sink_refusal() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ErrorCollector, NullErrorSink};
    let corpus = ChatCorpus::specification().expect("canonical specification corpus");
    let parser = TreeSitterParser::new().expect("parser");
    let mut boundaries = [0; 3];
    for fixture in corpus.fixtures() {
        let parsed = parser.parse_chat_file_streaming(fixture.source(), &ErrorCollector::new());
        // A recovered parse has no editable model, so it never reaches model
        // admission. The rejection and the recovery refusal must remain
        // reportable when an output sink fails.
        match parsed.into_editable() {
            Ok(file) => match file.validate_construction(
                talkbank_model::RuleSelection::new(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            ) {
                Ok(accepted) => boundaries[0] += assert_writer_refusals(&accepted, fixture.path()),
                Err(failure) => {
                    let index = 1 + usize::from(failure.has_incomplete_parse());
                    boundaries[index] += assert_display_refusals(&failure, fixture.path());
                }
            },
            Err(refused) => boundaries[2] += assert_display_refusals(&refused, fixture.path()),
        }
    }
    assert!(
        boundaries.iter().all(|count| *count > 0),
        "accepted, rejected and recovered outputs need canonical witnesses: {boundaries:?}"
    );
}

fn assert_display_refusals(value: &impl fmt::Display, path: &std::path::Path) -> usize {
    assert_output_refusals(|writer| write!(writer, "{value}"), path)
}

/// Guards: scoped annotation Display agrees with CHAT and propagates every refusal
/// Kind: wire
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Actual fmt and CHAT projection bytes must agree and stop after a failed effect.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn canonical_scoped_annotation_display_preserves_chat_and_writer_refusal() {
    use talkbank_model::model::Descend;
    let parser = TreeSitterParser::new().expect("parser");
    let mut boundaries = [0; 2];
    for (index, corpus) in [ChatCorpus::reference(), ChatCorpus::specification()]
        .into_iter()
        .enumerate()
    {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            let file = parser.parse_chat_file_streaming(
                fixture.source(),
                &talkbank_model::ErrorCollector::new(),
            );
            // Display is a diagnostic boundary, not recovered-source admission.
            // Use the structural owner so nested and replaced annotations are
            // not silently omitted by a second word-only traversal.
            for utterance in file.utterances() {
                for item in &utterance.main.content.content {
                    item.structure().walk(&mut |structure| {
                        for annotation in structure.scoped_annotations() {
                            let mut chat = String::new();
                            annotation.write_chat(&mut chat).expect("accepting writer");
                            assert_eq!(
                                annotation.to_string(),
                                chat,
                                "{}",
                                fixture.path().display()
                            );
                            boundaries[index] +=
                                assert_display_refusals(annotation, fixture.path());
                        }
                        Descend::Into
                    });
                }
            }
        }
    }
    assert!(
        boundaries.iter().all(|count| *count > 0),
        "reference and error specs must both exercise annotation display: {boundaries:?}"
    );
}

/// Guards: single multiword and annotated replacements retain payload order spans display and
///   refusal
/// Kind: wire
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Source-derived collection transfer and actual bracketed output remain
///   serializer semantics.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn canonical_replacement_display_preserves_payload_and_writer_refusal() {
    use talkbank_model::model::annotation::{ReplacedWordAnnotations, ReplacementWords};
    use talkbank_model::model::{ContentStructure, Descend, Replacement, WordRef};
    let parser = TreeSitterParser::new().expect("parser");
    let mut boundaries = [0; 2];
    let mut multiword = 0;
    let mut annotated = 0;
    let mut singleword = 0;
    for (index, corpus) in [ChatCorpus::reference(), ChatCorpus::specification()]
        .into_iter()
        .enumerate()
    {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            let file = parser.parse_chat_file_streaming(
                fixture.source(),
                &talkbank_model::ErrorCollector::new(),
            );
            for utterance in file.utterances() {
                for item in &utterance.main.content.content {
                    item.structure().walk(&mut |structure| {
                        if let ContentStructure::Word(WordRef::Replaced(replaced)) = structure {
                            // Editors transfer parsed payloads through owned collections.
                            // Preserve order and spans, without upgrading recovery models
                            // into validated or source-bound values.
                            let words = ReplacementWords::new(
                                replaced.replacement.words.clone().into_vec(),
                            )
                            .expect("parsed replacement is nonempty");
                            assert_eq!(words, replaced.replacement.words);
                            if let [word] = words.as_slice() {
                                let single = Replacement::from_word(word.clone());
                                assert_eq!(single, replaced.replacement);
                                let mut rebuilt_chat = String::new();
                                single
                                    .write_chat(&mut rebuilt_chat)
                                    .expect("replacement output");
                                let mut original_chat = String::new();
                                replaced
                                    .replacement
                                    .write_chat(&mut original_chat)
                                    .expect("source replacement output");
                                assert_eq!(rebuilt_chat, original_chat);
                                singleword += 1;
                            }
                            let mut annotations = ReplacedWordAnnotations::new(
                                replaced.scoped_annotations.clone().into_iter().collect(),
                            );
                            assert_eq!(annotations, replaced.scoped_annotations);
                            let borrowed: Vec<_> = (&mut annotations).into_iter().collect();
                            assert_eq!(borrowed.len(), replaced.scoped_annotations.len());
                            for (actual, expected) in
                                borrowed.into_iter().zip(&replaced.scoped_annotations)
                            {
                                assert_eq!(actual, expected);
                            }
                            let mut chat = String::new();
                            replaced.write_chat(&mut chat).expect("accepting writer");
                            assert_eq!(replaced.to_string(), chat, "{}", fixture.path().display());
                            boundaries[index] += assert_display_refusals(replaced, fixture.path());
                            // The payload is independently usable, but the enclosing
                            // word must use this same owner for its bracketed spelling.
                            assert!(
                                assert_output_refusals(
                                    |mut writer| replaced.replacement.write_chat(&mut writer),
                                    fixture.path(),
                                ) > 0
                            );
                            multiword += usize::from(replaced.replacement.words.len() > 1);
                            annotated += usize::from(!replaced.scoped_annotations.is_empty());
                        }
                        Descend::Into
                    });
                }
            }
        }
    }
    assert!(boundaries.iter().all(|count| *count > 0));
    assert!(
        singleword > 0 && multiword > 0 && annotated > 0,
        "single-word, multiword and annotated replacements need canonical witnesses"
    );
}

fn assert_writer_refusals(parsed: &impl WriteChat, path: &std::path::Path) -> usize {
    let mut streamed = String::new();
    parsed
        .write_chat(&mut streamed)
        .expect("accepting destination");
    assert_eq!(parsed.to_chat_string(), streamed, "{}", path.display());
    assert_output_refusals(|mut writer| parsed.write_chat(&mut writer), path)
}

pub(super) fn assert_output_refusals(
    write_output: impl Fn(&mut dyn Write) -> fmt::Result,
    path: &std::path::Path,
) -> usize {
    let mut observed = ObservedWrites::default();
    write_output(&mut observed).expect("accepting sink");
    // Each actual write boundary is refused once. No fabricated model,
    // arbitrary error transcript, or golden-output update is involved.
    for accepted_calls in 0..observed.calls {
        let mut refusing = RefusingWriter::after_calls(&observed.output, accepted_calls);
        assert!(
            write_output(&mut refusing).is_err(),
            "{}: swallowed refusal after {accepted_calls} writes",
            path.display()
        );
        refusing.assert_refused();
    }
    observed.calls
}

/// Guards: MOR generic inherent and content-only writers agree and propagate refusal
/// Kind: wire
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Empty and post-clitic source models exercise distinct actual write sequences.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn canonical_morphology_content_output_preserves_prefix_and_sink_refusal() {
    let parser = TreeSitterParser::new().expect("parser");
    let mut tiers = 0;
    let mut empty = 0;
    let mut clitics = 0;
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            let file = parser.parse_chat_file_streaming(
                fixture.source(),
                &talkbank_model::ErrorCollector::new(),
            );
            for utterance in file.utterances() {
                let Some(mor) = utterance.mor_tier() else {
                    continue;
                };
                let prefix = mor.tier_type.to_chat_string();
                assert_eq!(prefix, "%mor");
                let content = mor.to_content();
                assert_eq!(mor.to_chat(), format!("{prefix}:\t{content}"));
                // Generic output consumers use the trait, while MorTier also
                // exposes an inherent writer. Both must preserve the full line
                // and propagate refusal, including for recovered spec models.
                let mut generic = String::new();
                WriteChat::write_chat(mor, &mut generic).expect("generic tier sink");
                assert_eq!(generic, mor.to_chat());
                assert!(assert_writer_refusals(mor, fixture.path()) > 0);
                let mut streamed = String::new();
                mor.write_content(&mut streamed)
                    .expect("accepting content sink");
                assert_eq!(streamed, content);
                assert!(
                    assert_output_refusals(
                        |mut writer| mor.write_content(&mut writer),
                        fixture.path()
                    ) > 0
                );
                tiers += 1;
                empty += usize::from(mor.is_empty());
                clitics +=
                    usize::from(mor.items().iter().any(|item| !item.post_clitics.is_empty()));
            }
        }
    }
    assert!(
        tiers > 0 && empty > 0 && clitics > 0,
        "ordinary, empty and post-clitic tiers need real witnesses: tiers={tiers}, empty={empty}, clitics={clitics}"
    );
}

/// Content-only consumers must agree with full-tier serialization and must
/// propagate sink failures for both phonology and grammatical relations.
/// Recovered spec models are serialization inputs here, not validity proofs.
/// Guards: PHO MOD and GRA content/full/wire projections preserve meaning and sink refusal
/// Kind: wire
/// Not a type: Source fixtures supply real parsed payloads; RefusingWriter has a closed
///   accepting/refused state, retains the expected unwritten prefix, and refuses any resumed write
///   after failure. Actual tier prefix bytes content projection and serialized roundtrip remain
///   external contracts.
/// State: [talkbank-parser-tests-serialization-sink-corpus-state]
/// Concurrency: [talkbank-parser-tests-serialization-sink-corpus-isolation]
#[test]
fn canonical_phonology_and_dependency_content_preserve_prefix_and_sink_refusal() {
    use talkbank_model::model::{DependentTier, GraTier, PhoTier, SemanticEq};
    let parser = TreeSitterParser::new().expect("parser");
    let mut families = [0; 3];
    let mut writes = 0;
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            let file = parser.parse_chat_file_streaming(
                fixture.source(),
                &talkbank_model::ErrorCollector::new(),
            );
            for utterance in file.utterances() {
                for entry in &utterance.dependent_tiers {
                    if let DependentTier::Pho(tier) | DependentTier::Mod(tier) = &entry.tier {
                        // The or-pattern admits exactly %pho (0) and %mod (1).
                        let family = usize::from(matches!(entry.tier, DependentTier::Mod(_)));
                        let prefix = ["%pho", "%mod"][family];
                        let content = tier.to_content();
                        assert_eq!(entry.tier.to_chat_string(), format!("{prefix}:\t{content}"));
                        let mut streamed = String::new();
                        tier.write_content(&mut streamed)
                            .expect("accepting phonology sink");
                        assert_eq!(streamed, content);
                        writes += assert_output_refusals(
                            |mut writer| tier.write_content(&mut writer),
                            fixture.path(),
                        );
                        let wire = serde_json::to_string(tier).expect("phonology wire");
                        let restored: PhoTier =
                            serde_json::from_str(&wire).expect("phonology decode");
                        assert!(restored.semantic_eq(tier));
                        assert_eq!(restored.to_content(), content);
                        families[family] += 1;
                    } else if let DependentTier::Gra(tier) = &entry.tier {
                        for relation in tier.relations() {
                            assert_eq!(relation.to_string(), relation.to_chat_string());
                            writes += assert_display_refusals(relation, fixture.path());
                        }
                        let content = tier.to_content();
                        assert_eq!(tier.to_chat(), format!("%gra:\t{content}"));
                        let mut streamed = String::new();
                        tier.write_content(&mut streamed)
                            .expect("accepting dependency sink");
                        assert_eq!(streamed, content);
                        writes += assert_output_refusals(
                            |mut writer| tier.write_content(&mut writer),
                            fixture.path(),
                        );
                        let wire = serde_json::to_string(tier).expect("dependency wire");
                        let restored: GraTier =
                            serde_json::from_str(&wire).expect("dependency decode");
                        assert!(restored.semantic_eq(tier));
                        assert_eq!(restored.to_content(), content);
                        assert_eq!(restored.to_chat(), tier.to_chat());
                        families[2] += 1;
                    }
                }
            }
        }
    }
    assert!(families.into_iter().all(|count| count > 0));
    assert!(
        writes > 0,
        "actual content writes must exercise sink refusal"
    );
}
