//! Native main-tier carriers, recovery retention and public fragment boundaries.
//! Controls own parsed/validated models; candidates borrow those immutable bytes.

use super::assert_fragment_rebases;
use std::ops::Range;
use talkbank_model::ReadChatFile as _;
use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::model::{
    CAElementType, ChatFile, SemanticEq, TranscriptName, Word, WordContent, WordStressMarkerType,
    WriteChat,
};
use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};
use talkbank_parser::TreeSitterParser;
use talkbank_parser::generated_views::{AsRawNode, MainTierNode, SourceMember};
use talkbank_parser_tests::repo_paths::workspace_root;

const RECOVERY: &str =
    include_str!("../../../../corpus/reference/content/main-tier-recovery-controls.cha");
const STACKED: &str =
    include_str!("../../../../corpus/reference/word-features/stacked-marker-admission.cha");

#[path = "body_ending_recovery_corpus.rs"]
mod body_ending_contracts;

#[path = "prelude_integration_corpus.rs"]
mod prelude_contracts;

use admitted::{AdmittedControl, OwnedEdit, PrefixField};

// Only this module can mint edits from an admitted source/model.
mod admitted {
    use super::*;

    pub(super) struct AdmittedControl {
        source: &'static str,
        native: talkbank_parser::generated_views::ParsedSource<'static>,
        file: talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
    }

    impl AdmittedControl {
        pub(super) fn parse(source: &'static str) -> Self {
            let parser = TreeSitterParser::new().expect("parser");
            let errors = ErrorCollector::new();
            let (file, native) = parser.parse_chat_file_with_source(source, &errors);
            let file =
                talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                    file,
                    diagnostics: errors.into_vec(),
                })
                .expect("clean control parse");
            let file = file
                .align()
                .validated(
                    talkbank_model::RuleSelection::new(),
                    &talkbank_model::NullErrorSink,
                    TranscriptName::Anonymous,
                )
                .expect("validated control source");
            assert!(
                talkbank_parser_tests::from_source::beyond_overlap_pairing_warnings(
                    file.validation().diagnostics()
                )
                .is_empty(),
                "control warnings: {:?}",
                file.validation().diagnostics()
            );
            assert_eq!(file.to_chat_string(), source, "control source spelling");
            Self {
                source,
                native: native.expect("control producing CST"),
                file,
            }
        }

        pub(super) fn source(&self) -> &'static str {
            self.source
        }
        pub(super) fn parsed_source(
            &self,
        ) -> &talkbank_parser::generated_views::ParsedSource<'static> {
            &self.native
        }
        pub(super) fn file(&self) -> &ChatFile {
            &self.file
        }

        pub(super) fn word(&self, spelling: &str) -> &Word {
            let mut matches = Vec::new();
            for utterance in self.file.utterances() {
                walk_words(&utterance.main.content.content, None, &mut |item| {
                    let word = match item {
                        WordItem::Word(word) => word,
                        WordItem::ReplacedWord(word) => &word.word,
                        WordItem::Separator(_) => return,
                    };
                    if self.source.get(
                        word.location.span().expect("located").start()
                            ..word.location.span().expect("located").end(),
                    ) == Some(spelling)
                    {
                        matches.push(word);
                    }
                });
            }
            assert_eq!(matches.len(), 1, "unique admitted word: {spelling}");
            matches[0]
        }

        pub(super) fn prefix_edit(&self, field: PrefixField) -> OwnedEdit<'_> {
            let root = self.native.root().expect("source owner");
            let expected = self
                .file
                .utterances()
                .nth(1)
                .expect("prefix target")
                .main
                .location;
            for node in root.descendants() {
                let node = node.expect("readable native range");
                let Some(main) = node.typed::<MainTierNode>() else {
                    continue;
                };
                if main.raw_node().start_byte() != expected.span().expect("located").start() {
                    continue;
                }
                let view = talkbank_parser::generated_views::main_tier::SourceView::of(main)
                    .expect("tier placement");
                let body = view.body();
                let member = match field {
                    PrefixField::Star => body.star(),
                    PrefixField::Speaker => body.speaker(),
                    PrefixField::Colon => body.colon(),
                    PrefixField::Tab => body.tab(),
                };
                let SourceMember::Present(token) = member else {
                    panic!("control prefix recovery: {member:?}");
                };
                let range = token.raw_node().byte_range();
                let text = match field {
                    PrefixField::Star => "*",
                    PrefixField::Speaker => "SPK",
                    PrefixField::Colon => ":",
                    PrefixField::Tab => "\t",
                };
                assert_eq!(self.source.get(range.clone()), Some(text));
                return self.own_edit(range);
            }
            panic!("admitted main tier has its native carrier");
        }

        pub(super) fn word_edit(&self, spelling: &str) -> OwnedEdit<'_> {
            let word = self.word(spelling);
            self.own_edit(
                word.location.span().expect("located").start()
                    ..word.location.span().expect("located").end(),
            )
        }

        pub(super) fn prelude_edit(&self, word: &str, field: PreludeField) -> OwnedEdit<'_> {
            let word = self.word(word);
            let main = &self
                .file
                .utterances()
                .find(|utterance| {
                    let span = utterance.main.location;
                    span.span().expect("located").start()
                        <= word.location.span().expect("located").start()
                        && word.location.span().expect("located").end()
                            <= span.span().expect("located").end()
                })
                .expect("word's admitted prelude")
                .main;
            let (span, spelling) = match field {
                PreludeField::Linker(index) => {
                    let token = main.content.linkers.get(index).expect("admitted linker");
                    (
                        token.location.span().expect("admitted linker span"),
                        token.to_string(),
                    )
                }
                PreludeField::LanguageCode => {
                    let precode = main
                        .content
                        .language_code
                        .as_ref()
                        .expect("admitted language code");
                    (
                        precode.location.span().expect("admitted precode span"),
                        format!("[- {}]", precode.code.as_str()),
                    )
                }
            };
            assert_eq!(
                self.source.get(span.start()..span.end()),
                Some(spelling.as_str()),
                "complete modeled prelude token"
            );
            self.own_edit(span.start()..span.end())
        }

        pub(super) fn ending_edit(&self, word: &str, field: EndingField) -> OwnedEdit<'_> {
            let word = self.word(word);
            let main = &self
                .file
                .utterances()
                .find(|utterance| {
                    let span = utterance.main.location;
                    span.span().expect("located").start()
                        <= word.location.span().expect("located").start()
                        && word.location.span().expect("located").end()
                            <= span.span().expect("located").end()
                })
                .expect("word's admitted main tier")
                .main;
            let (span, spelling) = match field {
                EndingField::Terminator => {
                    let token = main
                        .content
                        .terminator
                        .as_ref()
                        .expect("admitted terminator");
                    (token.location(), token.to_chat_string())
                }
                EndingField::FirstPostcode => {
                    let token = main.content.postcodes.first().expect("admitted postcode");
                    (token.location, token.to_chat_string())
                }
                EndingField::Bullet => {
                    let token = main
                        .content
                        .bullet
                        .as_ref()
                        .and_then(talkbank_model::BulletState::as_parsed)
                        .expect("admitted terminal bullet");
                    (token.location, token.to_chat_string())
                }
            };
            assert_eq!(
                self.source.get(
                    span.span().expect("located").start()..span.span().expect("located").end()
                ),
                Some(spelling.as_str()),
                "complete modeled ending token"
            );
            self.own_edit(
                span.span().expect("located").start()..span.span().expect("located").end(),
            )
        }

        fn own_edit(&self, range: Range<usize>) -> OwnedEdit<'_> {
            assert!(self.source.get(range.clone()).is_some(), "UTF-8 owned edit");
            let main = self
                .file
                .utterances()
                .find(|utterance| {
                    let span = utterance.main.location;
                    span.span().expect("located").start() <= range.start
                        && range.end <= span.span().expect("located").end()
                })
                .expect("edit is inside one admitted main tier");
            OwnedEdit {
                control: self,
                range,
                tier: main.main.location.span().expect("located").start()
                    ..main.main.location.span().expect("located").end(),
            }
        }
    }

    #[derive(Clone, Copy)]
    pub(super) enum PrefixField {
        Star,
        Speaker,
        Colon,
        Tab,
    }

    #[derive(Clone, Copy)]
    pub(super) enum EndingField {
        Terminator,
        FirstPostcode,
        Bullet,
    }

    #[derive(Clone, Copy)]
    pub(super) enum PreludeField {
        Linker(usize),
        LanguageCode,
    }

    pub(super) struct OwnedEdit<'control> {
        control: &'control AdmittedControl,
        range: Range<usize>,
        tier: Range<usize>,
    }

    impl<'control> OwnedEdit<'control> {
        pub(super) fn into_parts(self) -> (&'control AdmittedControl, Range<usize>, Range<usize>) {
            (self.control, self.range, self.tier)
        }
    }
}

/// Only a control-owned token/word range can construct the next source revision.
struct Candidate<'control> {
    control: &'control AdmittedControl,
    source: String,
    edit: Range<usize>,
    replacement_len: usize,
    original_tier: Range<usize>,
    tier: Range<usize>,
}

impl<'control> Candidate<'control> {
    fn replace(edit: OwnedEdit<'control>, replacement: &str) -> Self {
        let (control, edit, original_tier) = edit.into_parts();
        let prefix = control.source().get(..edit.start).expect("UTF-8 prefix");
        let suffix = control.source().get(edit.end..).expect("UTF-8 suffix");
        let delta = replacement.len() as isize - edit.len() as isize;
        Self {
            control,
            source: format!("{prefix}{replacement}{suffix}"),
            edit,
            replacement_len: replacement.len(),
            tier: original_tier.start
                ..original_tier
                    .end
                    .checked_add_signed(delta)
                    .expect("translated tier end"),
            original_tier,
        }
    }

    fn word(control: &'control AdmittedControl, word: &str, replacement: &str) -> Self {
        Self::replace(control.word_edit(word), replacement)
    }

    /// The example `example`, checked to be this candidate with its
    /// `@Media` naming the example's own file, as every example's does
    /// (E531); the control names its own.
    fn example(
        &self,
        example: talkbank_parser_tests::repo_paths::SpecExamplePath,
    ) -> std::path::PathBuf {
        let path = example.path();
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("example file stem");
        let named: String = self
            .source
            .split_inclusive('\n')
            .map(|line| match line.strip_prefix("@Media:\t") {
                Some(value) => {
                    let rest = value.find(',').map_or("", |comma| &value[comma..]);
                    std::borrow::Cow::Owned(format!("@Media:\t{stem}{rest}"))
                }
                None => std::borrow::Cow::Borrowed(line),
            })
            .collect();
        self.example_file(path, example.name(), named)
    }

    /// The file at `path`, checked to hold exactly `expected`: this
    /// candidate, the control with only the one edit made.
    fn example_file(
        &self,
        path: std::path::PathBuf,
        label: &str,
        expected: String,
    ) -> std::path::PathBuf {
        let source = std::fs::read_to_string(&path).expect("canonical example");
        assert_eq!(source, expected, "source-bound spec mutation: {label}");
        assert_eq!(
            self.source.get(..self.edit.start),
            self.control.source().get(..self.edit.start)
        );
        assert_eq!(
            self.source.get(self.edit.start + self.replacement_len..),
            self.control.source().get(self.edit.end..)
        );
        path
    }

    fn translated(&self, span: talkbank_model::Span) -> Range<usize> {
        let range = span.start()..span.end();
        if range.start >= self.edit.end {
            let delta = self.replacement_len as isize - self.edit.len() as isize;
            range
                .start
                .checked_add_signed(delta)
                .expect("translated start")
                ..range.end.checked_add_signed(delta).expect("translated end")
        } else {
            range
        }
    }
}

#[derive(Clone, Copy)]
enum Verdict {
    Parse(&'static str),
    /// Incomplete constructs may be diagnosed elsewhere within their owner.
    ParseInTier(&'static str),
    Validation(&'static str),
    /// Some file policies locate their finding at the owning main-tier start.
    ValidationInTier(&'static str),
}

#[derive(Clone, Copy)]
enum NativeNeighbors {
    Isolated,
    AbsorbsNext,
}

/// Healthy neighboring CST owners must survive lowering; recovery is not validity.
struct MainObservation<'a> {
    review: talkbank_model::validation::ModelReview<talkbank_model::LenientChatFile>,
    parse: talkbank_model::CompletedDiagnostics,
    native: talkbank_parser::generated_views::ParsedSource<'a>,
}

impl std::ops::Deref for MainObservation<'_> {
    type Target = talkbank_model::ReadOnlyChatFile;
    fn deref(&self) -> &talkbank_model::ReadOnlyChatFile {
        self.review.document()
    }
}

impl<'a> MainObservation<'a> {
    fn parse(parser: &TreeSitterParser, source: &'a str) -> Self {
        let errors = ErrorCollector::new();
        let (file, native) = parser.parse_chat_file_with_source(source, &errors);
        let parse = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("native parse completes");
        let review = file
            .review_with_policy(
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
            )
            .expect("model review completes");
        Self {
            review,
            parse,
            native: native.expect("native producing source"),
        }
    }
}

fn observe<'a>(
    candidate: &'a Candidate<'_>,
    verdict: Verdict,
    neighbors: NativeNeighbors,
    failures: &mut Vec<String>,
) -> MainObservation<'a> {
    let parser = TreeSitterParser::new().expect("parser");
    let observed = MainObservation::parse(&parser, &candidate.source);
    let diagnostics = observed.parse.diagnostics();
    let native = &observed.native;
    let root = native.root().expect("native source owner");
    let mut recovery = Vec::new();
    let mut healthy = Vec::new();
    for node in root.descendants() {
        let node = node.expect("native readable source");
        let raw = node.raw_node();
        if raw.is_error() {
            recovery.push(raw.byte_range());
        }
        if let Some(main) = node.typed::<MainTierNode>()
            && !main.raw_node().has_error()
        {
            healthy.push(main.raw_node().byte_range());
        }
    }
    let file = observed.review.document();
    let validation_diagnostics = observed.review.diagnostics();
    let code = match verdict {
        Verdict::Parse(code) | Verdict::ParseInTier(code) => {
            if !diagnostics.iter().any(|error| error.code.as_str() == code) {
                failures.push(format!("missing parse {code}: {diagnostics:?}"));
            }
            code
        }
        Verdict::Validation(code) | Verdict::ValidationInTier(code) => {
            if !diagnostics.is_empty() {
                failures.push(format!("unexpected parse recovery: {diagnostics:?}"));
            }
            if !validation_diagnostics
                .iter()
                .any(|error| error.code.as_str() == code)
            {
                failures.push(format!(
                    "missing validation {code}: {:?}",
                    validation_diagnostics
                ));
            }
            code
        }
    };
    let focus = match verdict {
        Verdict::ParseInTier(_) | Verdict::ValidationInTier(_) => candidate.tier.clone(),
        Verdict::Parse(_) | Verdict::Validation(_) => {
            candidate.edit.start..candidate.edit.start + candidate.replacement_len
        }
    };
    if !diagnostics
        .iter()
        .chain(validation_diagnostics)
        .any(|error| {
            let span = error.location.span().expect("located diagnostic");
            error.code.as_str() == code && span.start() <= focus.end && focus.start <= span.end()
        })
    {
        failures.push(format!("{code}: no diagnostic names the owned mutation"));
    }
    for error in diagnostics.iter().chain(validation_diagnostics) {
        let span = error.location.span().expect("located diagnostic");
        if candidate.source.get(span.start()..span.end()).is_none() {
            failures.push(format!(
                "{code}: diagnostic escapes UTF-8 source: {error:?}"
            ));
        }
        for label in &error.labels {
            let span = label.span;
            if candidate.source.get(span.start()..span.end()).is_none() {
                failures.push(format!("{code}: label escapes UTF-8 source: {label:?}"));
            }
        }
    }
    let mut absorbed = 0;
    for expected in candidate.control.file().utterances() {
        if expected.main.location.span().expect("located").start() == candidate.tier.start {
            continue;
        }
        let range = candidate.translated(expected.main.location.span().expect("located"));
        if matches!(neighbors, NativeNeighbors::AbsorbsNext)
            && expected.main.location.span().expect("located").start()
                == candidate.original_tier.end
        {
            absorbed += 1;
            let body_end = range.start
                + candidate
                    .source
                    .get(range.clone())
                    .expect("translated next tier")
                    .trim_end_matches('\n')
                    .len();
            if healthy.contains(&range)
                || !recovery
                    .iter()
                    .any(|error| error.start <= candidate.tier.start && body_end <= error.end)
                || file.utterances().any(|utterance| {
                    utterance.main.location.span().expect("located").start() == range.start
                })
            {
                failures.push(format!(
                    "{code}: expected next-turn absorption changed: {range:?}"
                ));
            }
            continue;
        }
        if !healthy.contains(&range) {
            failures.push(format!(
                "{code}: unchanged neighboring native tier is not healthy: {range:?}"
            ));
            continue;
        }
        let retained: Vec<_> = file
            .utterances()
            .filter(|utterance| {
                utterance.main.location.span().expect("located").start() == range.start
                    && utterance.main.location.span().expect("located").end() == range.end
            })
            .collect();
        if retained.len() != 1 || !expected.semantic_eq(retained[0]) {
            failures.push(format!(
                "{code}: healthy source-owned neighbor lost or changed: {range:?}"
            ));
        }
    }
    if matches!(neighbors, NativeNeighbors::AbsorbsNext) && absorbed != 1 {
        failures.push(format!(
            "{code}: expected exactly one absorbed neighboring turn"
        ));
    }
    observed
}

/// Guards: source-owned main-tier prefix mutations preserve native neighbors and reject fragments
/// Kind: transcript
/// Not a type: The admitted control restricts edit ranges, while missing prefix bytes can make Tree-sitter recover at different neighboring tiers and require an actual fragment-parser observation.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn prefix_mutations_keep_native_neighbors_and_reject_public_fragments() {
    let control = AdmittedControl::parse(RECOVERY);
    use PrefixField::{Colon, Speaker, Star, Tab};
    let mut failures = Vec::new();
    for (example, field, replacement, code) in [
        // Without a star this is an unprefixed line, not a main tier.
        ("rules/E316/delete-the-star-only.cha", Star, "", "E326"),
        (
            "rules/E316/delete-the-speaker-only.cha",
            Speaker,
            "",
            "E316",
        ),
        ("rules/E316/delete-the-colon-only.cha", Colon, "", "E316"),
        ("rules/E316/delete-the-tab-only.cha", Tab, "", "E316"),
        ("rules/E316/duplicate-the-colon.cha", Colon, "::", "E316"),
        (
            "rules/E316/space-inside-the-speaker-code.cha",
            Speaker,
            "SP K",
            "E316",
        ),
        (
            "rules/E316/replace-the-required-tab-with-a-space.cha",
            Tab,
            " ",
            "E316",
        ),
    ] {
        let candidate = Candidate::replace(control.prefix_edit(field), replacement);
        let path = candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
            example,
        ));
        observe(
            &candidate,
            Verdict::Parse(code),
            NativeNeighbors::Isolated,
            &mut failures,
        );
        let parser = TreeSitterParser::new().expect("parser");
        let input = candidate
            .source
            .get(candidate.tier.clone())
            .expect("mutated tier range");
        for input in [input, input.trim_end_matches('\n')] {
            let errors = ErrorCollector::new();
            if !matches!(
                ChatParser::parse_main_tier(&parser, input, 0, &errors),
                ParseOutcome::Rejected
            ) {
                failures.push(format!("{example}: invalid fragment admitted"));
            }
            assert_fragment_rebases(&path, input, |offset, errors| {
                ChatParser::parse_main_tier(&parser, input, offset, errors)
            });
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Guards: malformed spoken-word bytes preserve the native recovery extent and healthy neighboring turns
/// Kind: transcript
/// Not a type: A source-bound word edit cannot predict whether a bare ampersand causes native recovery to absorb the following prefix, which the authored cases explicitly distinguish.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn malformed_word_specs_preserve_healthy_source_owned_turns() {
    let control = AdmittedControl::parse(RECOVERY);
    let mut failures = Vec::new();
    use NativeNeighbors::{AbsorbsNext, Isolated};
    for (example, word, replacement, neighbors) in [
        ("rules/E316/a-bare-filler-marker.cha", "&-hm", "&", Isolated),
        (
            "rules/E316/a-filler-prefix-without-content.cha",
            "&-hm",
            "&-",
            Isolated,
        ),
        (
            "rules/E316/a-nonword-prefix-without-content.cha",
            "&-hm",
            "&~",
            Isolated,
        ),
        (
            "rules/E316/replace-the-annotation-host-with-an-unmatched-bracket.cha",
            "willow",
            "]",
            Isolated,
        ),
        // A bare ampersand inside a group lets native other_spoken_event recovery
        // consume the next prefix; that turn is not a healthy main-tier carrier.
        (
            "rules/E316/an-incomplete-marker-inside-an-annotated-group.cha",
            "ash",
            "&",
            AbsorbsNext,
        ),
    ] {
        let candidate = Candidate::word(&control, word, replacement);
        let path = candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
            example,
        ));
        observe(&candidate, Verdict::Parse("E316"), neighbors, &mut failures);
        let parser = TreeSitterParser::new().expect("parser");
        let input = candidate
            .source
            .get(candidate.tier.clone())
            .expect("mutated tier range");
        for input in [input, input.trim_end_matches('\n')] {
            assert_fragment_rebases(&path, input, |offset, errors| {
                ChatParser::parse_main_tier(&parser, input, offset, errors)
            });
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Guards: stress-marker-only source words report rejection without inventing spoken content
/// Kind: transcript
/// Not a type: Typed control words establish the original span, but the native parser must still demonstrate that the supplied marker-only byte sequences retain their tier terminator without a lexical word.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn marker_only_words_are_rejected_without_erasing_their_native_tier() {
    let control = AdmittedControl::parse(RECOVERY);
    let mut failures = Vec::new();
    for (index, replacement) in [
        ("rules/E245/primary-stress-alone.cha", "ˈ"),
        (
            "rules/E245/both-stress-levels-without-spoken-material.cha",
            "ˈˌ",
        ),
    ] {
        let candidate = Candidate::word(&control, "ˈbirch", replacement);
        let path = candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
            index,
        ));
        let file = observe(
            &candidate,
            Verdict::Parse("E245"),
            NativeNeighbors::Isolated,
            &mut failures,
        );
        let retained = file
            .utterances()
            .find(|utterance| {
                utterance.main.location.span().expect("located").start() == candidate.tier.start
            })
            .expect("marker rejection retains its terminated tier");
        let mut words = Vec::new();
        walk_words(
            &retained.main.content.content,
            None,
            &mut |item| match item {
                WordItem::Word(word) => words.push(word),
                WordItem::ReplacedWord(word) => words.push(&word.word),
                WordItem::Separator(_) => {}
            },
        );
        if !words.is_empty() || retained.main.content.terminator.is_none() {
            failures.push(format!(
                "{index}: invented spoken word or lost native terminator"
            ));
        }
        let parser = TreeSitterParser::new().expect("parser");
        let input = candidate
            .source
            .get(candidate.tier.clone())
            .expect("mutated tier range");
        for input in [input, input.trim_end_matches('\n')] {
            assert_fragment_rebases(&path, input, |offset, errors| {
                ChatParser::parse_main_tier(&parser, input, offset, errors)
            });
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Guards: stacked pause markers retain source spelling and reach the intended model rule
/// Kind: transcript
/// Not a type: The edited range is admitted, while each supplied pause placement must remain syntactically readable and reach E252 during model validation instead of becoming a parser rejection.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn stacked_pause_specs_preserve_the_word_and_the_validation_boundary() {
    let control = AdmittedControl::parse(STACKED);
    let mut failures = Vec::new();
    for (index, word, replacement) in [
        (
            "rules/E252/pause-before-all-leading-markers.cha",
            "⌈⌊orchid⌋⌉",
            "^⌈⌊orchid⌋⌉",
        ),
        (
            "rules/E252/pause-after-the-first-overlap-marker.cha",
            "⌈⌊orchid⌋⌉",
            "⌈^⌊orchid⌋⌉",
        ),
        (
            "rules/E252/pause-after-all-spoken-and-overlap-content.cha",
            "⌈⌊orchid⌋⌉",
            "⌈⌊orchid⌋⌉^",
        ),
        (
            "rules/E252/pause-after-a-leading-underline-boundary.cha",
            "⌈\u{2}\u{1}thistle\u{2}\u{2}⌉",
            "⌈\u{2}\u{1}^thistle\u{2}\u{2}⌉",
        ),
    ] {
        let candidate = Candidate::word(&control, word, replacement);
        let path = candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
            index,
        ));
        let file = observe(
            &candidate,
            Verdict::Validation("E252"),
            NativeNeighbors::Isolated,
            &mut failures,
        );
        if file.unvalidated_text().into_unvalidated_string() != candidate.source {
            failures.push(format!(
                "pause {index}: structured word source spelling lost"
            ));
        }
        let parser = TreeSitterParser::new().expect("parser");
        let input = candidate
            .source
            .get(candidate.tier.clone())
            .expect("mutated tier range");
        for input in [input, input.trim_end_matches('\n')] {
            let errors = ErrorCollector::new();
            if !matches!(
                ChatParser::parse_main_tier(&parser, input, 0, &errors),
                ParseOutcome::Parsed(_)
            ) || !errors.is_empty()
            {
                failures.push(format!(
                    "pause {index}: model policy incorrectly became parse rejection"
                ));
            }
            assert_fragment_rebases(&path, input, |offset, errors| {
                ChatParser::parse_main_tier(&parser, input, offset, errors)
            });
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[derive(Debug, PartialEq, Eq)]
enum Leaf<'a> {
    Text(&'a str),
    Overlap,
    Begin,
    End,
    PitchUp,
    Clitic,
    Compound,
    Primary,
    Pause,
}

/// Guards: authored stacked-marker words retain every typed leaf and original spelling
/// Kind: transcript
/// Not a type: Validated control ownership establishes a source model, while the precise leaf ordering produced from overlapping markers, pitch, boundaries and stress remains a lexical adapter contract.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn stacked_marker_controls_travel_the_admitted_typed_word_choices() {
    use Leaf::{
        Begin as B, Clitic as C, Compound as M, End as E, Overlap as O, Pause as S, PitchUp as U,
        Primary as P, Text as T,
    };
    let control = AdmittedControl::parse(STACKED);
    for (spelling, expected) in [
        ("⌈⌊orchid⌋⌉", vec![O, O, T("orchid"), O, O]),
        (
            "⌈\u{2}\u{1}thistle\u{2}\u{2}⌉",
            vec![O, B, T("thistle"), E, O],
        ),
        ("⌈clo↑ver⌉", vec![O, T("clo"), U, T("ver"), O]),
        (
            "⌈la~ven+der⌉",
            vec![O, T("la"), C, T("ven"), M, T("der"), O],
        ),
        ("⌈peˈtal⌉", vec![O, T("pe"), P, T("tal"), O]),
        ("⌈ir^is⌉", vec![O, T("ir"), S, T("is"), O]),
    ] {
        let word = control.word(spelling);
        let leaves: Vec<_> = word
            .content()
            .iter()
            .map(|item| match item {
                WordContent::Text(text) => T(text.as_ref()),
                WordContent::OverlapPoint(_) => O,
                WordContent::UnderlineBegin(_) => B,
                WordContent::UnderlineEnd(_) => E,
                WordContent::CAElement(value) if value.element_type == CAElementType::PitchUp => U,
                WordContent::CliticBoundary(_) => C,
                WordContent::CompoundMarker(_) => M,
                WordContent::StressMarker(value)
                    if value.marker_type == WordStressMarkerType::Primary =>
                {
                    P
                }
                WordContent::SyllablePause(_) => S,
                other @ (WordContent::Phonetic(_)
                | WordContent::Shortening(_)
                | WordContent::CAElement(_)
                | WordContent::CADelimiter(_)
                | WordContent::StressMarker(_)
                | WordContent::Lengthening(_)
                | WordContent::LinkageMarker(_)) => {
                    panic!("unexpected admitted leaf: {spelling} {other:?}")
                }
            })
            .collect();
        assert_eq!(leaves, expected, "{spelling}");
        assert_eq!(word.to_chat_string(), spelling);
    }
}

/// Guards: canonical file and fragment parsers agree on each admitted main tier and rebased span
/// Kind: transcript
/// Not a type: The retained source owner binds each selected span, while separate native fragment entry points can still lower the same external bytes differently or project diagnostics incorrectly.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn admitted_recovery_controls_preserve_file_and_fragment_main_tiers() {
    let parser = TreeSitterParser::new().expect("parser");
    for (source, path) in [
        (RECOVERY, "content/main-tier-recovery-controls.cha"),
        (STACKED, "word-features/stacked-marker-admission.cha"),
    ] {
        let control = AdmittedControl::parse(source);
        let path = workspace_root().join("corpus/reference").join(path);
        for utterance in control.file().utterances() {
            let span = utterance.main.location;
            let input = source
                .get(span.span().expect("located").start()..span.span().expect("located").end())
                .expect("owned main tier");
            for input in [input, input.trim_end_matches('\n')] {
                let errors = ErrorCollector::new();
                let actual = ChatParser::parse_main_tier(&parser, input, 0, &errors)
                    .into_option()
                    .expect("valid fragment");
                assert!(errors.is_empty(), "{input:?}: {:?}", errors.to_vec());
                assert!(utterance.main.semantic_eq(&actual));
                assert_fragment_rebases(&path, input, |offset, errors| {
                    ChatParser::parse_main_tier(&parser, input, offset, errors)
                });
            }
        }
    }
}
