//! Every committed valid example exercises both parsers through each public API.
//!
//! The deck is the specification's own examples: every `.cha` file under
//! `spec/notation/`, `spec/gallery/` and the rule pages whose claim leaves
//! the transcript valid. Each file is compared whole,
//! and cut into the fragments a caller may hand the fragment APIs: each
//! header line (and an `@ID` header and each `@Participants` entry through
//! their own entry points), each utterance (its main tier and dependent
//! tiers), each main tier, each dependent tier (and a standard tier's content
//! through its own entry point, with each `%mor`, `%gra` and `%pho` item),
//! and each main-tier word (a replacement's words included), cut at the span
//! the Tree-sitter file parse gives the word. This
//! is parse-only semantic comparison, not
//! CST identity or file validation; the example harness owns those.

mod observation;
mod policy;
mod terminators;
use generators::repo_paths::RepoRoot;
use observation::{Demand, compare_under};
use policy::Invocation;
use std::collections::HashMap;
use talkbank_model::ChatParser;
use talkbank_model::validation::ConversationMode;
use talkbank_spec_vocabulary::claims::Claim;

type Failure = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Api {
    File,
    Fragment(FragmentApi),
}

/// File parsing has no contextual overload. Only fragment calls carry a policy.
#[derive(Clone, Copy, Debug)]
enum Call {
    File,
    Fragment(FragmentApi, Invocation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FragmentApi {
    Header,
    IdHeader,
    ParticipantEntry,
    MainTier,
    Utterance,
    DependentTier,
    /// A standard tier's content (no `%label:\t` prefix), through its own entry point.
    TierContent(TierApi),
    Word,
    MorWord,
    GraRelation,
    PhoWord,
}

/// The standard tiers with their own content entry point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TierApi {
    Mor,
    Gra,
    Pho,
    Sin,
    Act,
    Cod,
    Com,
    Exp,
    Add,
    Gpx,
    Int,
    Spa,
    Sit,
    Wor,
}

impl TierApi {
    /// The tier a `%label` names, when it has its own entry point.
    fn of_label(label: &str) -> Option<Self> {
        Some(match label {
            "mor" => Self::Mor,
            "gra" => Self::Gra,
            "pho" => Self::Pho,
            "sin" => Self::Sin,
            "act" => Self::Act,
            "cod" => Self::Cod,
            "com" => Self::Com,
            "exp" => Self::Exp,
            "add" => Self::Add,
            "gpx" => Self::Gpx,
            "int" => Self::Int,
            "spa" => Self::Spa,
            "sit" => Self::Sit,
            "wor" => Self::Wor,
            _ => return None,
        })
    }

    const fn item_api(self) -> Option<TierItemApi> {
        match self {
            Self::Mor => Some(TierItemApi::MorWord),
            Self::Gra => Some(TierItemApi::GraRelation),
            Self::Pho => Some(TierItemApi::PhoWord),
            Self::Sin
            | Self::Act
            | Self::Cod
            | Self::Com
            | Self::Exp
            | Self::Add
            | Self::Gpx
            | Self::Int
            | Self::Spa
            | Self::Sit
            | Self::Wor => None,
        }
    }
}

#[derive(Clone, Copy)]
enum TierItemApi {
    MorWord,
    GraRelation,
    PhoWord,
}

impl TierItemApi {
    const fn fragment_api(self) -> FragmentApi {
        match self {
            Self::MorWord => FragmentApi::MorWord,
            Self::GraRelation => FragmentApi::GraRelation,
            Self::PhoWord => FragmentApi::PhoWord,
        }
    }

    fn admits(self, token: &str) -> bool {
        match self {
            Self::MorWord => token.contains('|') && !token.contains('~'),
            Self::GraRelation => true,
            Self::PhoWord => !token.contains(['‹', '›']),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Placement {
    Start,
    Embedded,
}

impl Placement {
    fn offset(self) -> usize {
        match self {
            Self::Start => 0,
            Self::Embedded => "@Comment:\tPréface café\n".len(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Transport {
    Authored,
    CrLf,
    Cr,
}

impl Transport {
    fn apply(self, input: &str) -> String {
        let ending = match self {
            Self::Authored => return input.to_owned(),
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        };
        input
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', ending)
    }
}

impl Api {
    /// The calls a case makes: the file API once, or a fragment API under
    /// every invocation consistent with the file's conversation mode.
    fn calls(self, mode: ContextEvidence) -> impl Iterator<Item = Call> + Clone {
        let (file, fragment) = match self {
            Self::File => (Some(Call::File), None),
            Self::Fragment(api) => (None, Some(api)),
        };
        file.into_iter()
            .chain(fragment.into_iter().flat_map(move |api| {
                Invocation::ALL
                    .into_iter()
                    .filter(move |invocation| mode.permits(*invocation))
                    .map(move |invocation| Call::Fragment(api, invocation))
            }))
    }
}

impl Call {
    /// Compare what `primary` builds from `primary_input` with what
    /// `native` builds from `native_input`: the two parsers on one input, or
    /// one parser on one input under two line endings.
    fn compare(
        self,
        demand: Demand,
        (primary, primary_input): (&impl ChatParser, &str),
        (native, native_input): (&impl ChatParser, &str),
        placement: Placement,
    ) -> Result<(), String> {
        let offset = placement.offset();
        let (api, invocation) = match self {
            Self::File => {
                return compare_under(
                    demand,
                    |sink| primary.parse_chat_file(primary_input, offset, sink),
                    |sink| native.parse_chat_file(native_input, offset, sink),
                );
            }
            Self::Fragment(api, invocation) => (api, invocation),
        };
        let context = invocation.context();
        macro_rules! pair {
            ($ordinary:ident, $explicit:ident) => {
                compare_under(
                    demand,
                    |sink| match &context {
                        None => primary.$ordinary(primary_input, offset, sink),
                        Some(context) => primary.$explicit(primary_input, offset, context, sink),
                    },
                    |sink| match &context {
                        None => native.$ordinary(native_input, offset, sink),
                        Some(context) => native.$explicit(native_input, offset, context, sink),
                    },
                )
            };
        }
        match api {
            FragmentApi::Header => pair!(parse_header, parse_header_with_context),
            FragmentApi::IdHeader => pair!(parse_id_header, parse_id_header_with_context),
            FragmentApi::ParticipantEntry => {
                pair!(
                    parse_participant_entry,
                    parse_participant_entry_with_context
                )
            }
            FragmentApi::MainTier => pair!(parse_main_tier, parse_main_tier_with_context),
            FragmentApi::Utterance => pair!(parse_utterance, parse_utterance_with_context),
            FragmentApi::DependentTier => {
                pair!(parse_dependent_tier, parse_dependent_tier_with_context)
            }
            FragmentApi::TierContent(tier) => match tier {
                TierApi::Mor => pair!(parse_mor_tier, parse_mor_tier_with_context),
                TierApi::Gra => pair!(parse_gra_tier, parse_gra_tier_with_context),
                TierApi::Pho => pair!(parse_pho_tier, parse_pho_tier_with_context),
                TierApi::Sin => pair!(parse_sin_tier, parse_sin_tier_with_context),
                TierApi::Act => pair!(parse_act_tier, parse_act_tier_with_context),
                TierApi::Cod => pair!(parse_cod_tier, parse_cod_tier_with_context),
                TierApi::Com => pair!(parse_com_tier, parse_com_tier_with_context),
                TierApi::Exp => pair!(parse_exp_tier, parse_exp_tier_with_context),
                TierApi::Add => pair!(parse_add_tier, parse_add_tier_with_context),
                TierApi::Gpx => pair!(parse_gpx_tier, parse_gpx_tier_with_context),
                TierApi::Int => pair!(parse_int_tier, parse_int_tier_with_context),
                TierApi::Spa => pair!(parse_spa_tier, parse_spa_tier_with_context),
                TierApi::Sit => pair!(parse_sit_tier, parse_sit_tier_with_context),
                TierApi::Wor => pair!(parse_wor_tier, parse_wor_tier_with_context),
            },
            FragmentApi::Word => pair!(parse_word, parse_word_with_context),
            FragmentApi::MorWord => pair!(parse_mor_word, parse_mor_word_with_context),
            FragmentApi::GraRelation => {
                pair!(parse_gra_relation, parse_gra_relation_with_context)
            }
            FragmentApi::PhoWord => pair!(parse_pho_word, parse_pho_word_with_context),
        }
    }
}

/// Which examples a deck holds, by their page's claim.
#[derive(Clone, Copy, Debug)]
enum Claimed {
    /// The claim permits validity, including warning-bearing files.
    Valid,
    /// The claim records an invalidity. Many of its fragments may still parse.
    Invalid,
}

impl Claimed {
    fn holds(self, claim: &Claim) -> bool {
        match self {
            Self::Valid => !claim.invalidates(),
            Self::Invalid => claim.invalidates(),
        }
    }
}

/// Fragment context observed from the file parse. If a diagnostic example
/// has no model, run all fragment invocations without claiming a CA decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ContextEvidence {
    Observed(ConversationMode),
    NoModel,
}

impl ContextEvidence {
    const fn permits(self, invocation: Invocation) -> bool {
        match self {
            Self::Observed(mode) => invocation.fits(mode),
            Self::NoModel => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct FragmentRoute {
    api: Api,
    mode: ContextEvidence,
}

/// Every authored occurrence enters the deck. Identical original bytes with
/// the same API and admitted context have identical parser invocations, so
/// the route's table retains one input and the first place it was observed.
#[derive(Default)]
struct ExampleDeck {
    routes: HashMap<FragmentRoute, HashMap<Box<str>, Witness>>,
    occurrences: usize,
}

struct Witness {
    first_location: String,
    occurrences: usize,
}

struct Case<'deck> {
    route: FragmentRoute,
    input: &'deck str,
    witness: &'deck Witness,
}

/// The directories whose pages hold examples, relative to `spec/`.
const AREAS: [&str; 3] = ["rules", "notation", "gallery"];

impl ExampleDeck {
    fn load(root: &RepoRoot, primary: &impl ChatParser, claimed: Claimed) -> Result<Self, Failure> {
        let mut cases = Self::default();
        for area in AREAS {
            let mut pages: Vec<_> = walkdir::WalkDir::new(root.join("spec").join(area))
                .into_iter()
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .filter(|entry| entry.file_name() == "README.md")
                .map(walkdir::DirEntry::into_path)
                .collect();
            pages.sort();
            for page in pages {
                let directory = page.parent().ok_or("page without a directory")?;
                let rows = talkbank_spec_vocabulary::claim_table::parse_table(
                    &std::fs::read_to_string(&page)?,
                )
                .map_err(|error| format!("{}: {error:?}", page.display()))?;
                for row in rows {
                    let claim = Claim::parse(row.claim())
                        .map_err(|error| format!("{}:{}: {error}", page.display(), row.line()))?;
                    if !claimed.holds(&claim) {
                        continue;
                    }
                    let path = directory.join(row.file());
                    let source = std::fs::read_to_string(&path)?;
                    let label = path
                        .strip_prefix(root.join("spec"))
                        .unwrap_or(&path)
                        .display()
                        .to_string();
                    cases.record_document(primary, claimed, &label, &source)?;
                }
            }
        }
        if cases.occurrences == 0 {
            return Err(format!("no committed {claimed:?} example was found").into());
        }
        Ok(cases)
    }

    fn record(&mut self, route: FragmentRoute, input: &str, label: impl FnOnce() -> String) {
        self.occurrences += 1;
        let witnesses = self.routes.entry(route).or_default();
        if let Some(witness) = witnesses.get_mut(input) {
            witness.occurrences += 1;
            return;
        }
        witnesses.insert(
            input.into(),
            Witness {
                first_location: label(),
                occurrences: 1,
            },
        );
    }

    fn cases(&self) -> impl Iterator<Item = Case<'_>> {
        self.routes.iter().flat_map(|(&route, entries)| {
            entries.iter().map(move |(input, witness)| Case {
                route,
                input,
                witness,
            })
        })
    }

    fn distinct_cases(&self) -> usize {
        self.routes.values().map(HashMap::len).sum()
    }

    /// Capture each file's real option headers once, then emit exact input
    /// cuts. A diagnosed unbuildable file supplies lines but no word locations.
    fn record_document(
        &mut self,
        primary: &impl ChatParser,
        claimed: Claimed,
        label: &str,
        source: &str,
    ) -> Result<(), Failure> {
        use talkbank_model::alignment::helpers::{WordItem, walk_words};
        use talkbank_model::model::ReadChatFile;

        let sink = talkbank_model::ErrorCollector::new();
        let file = match (claimed, primary.parse_chat_file(source, 0, &sink)) {
            (_, talkbank_model::ParseOutcome::Parsed(file)) => file,
            (Claimed::Valid, talkbank_model::ParseOutcome::Rejected) => {
                return Err(format!("{label}: a valid example did not parse").into());
            }
            (Claimed::Invalid, talkbank_model::ParseOutcome::Rejected) => {
                self.cut(label, source, ContextEvidence::NoModel);
                return Ok(());
            }
        };
        let mode = ContextEvidence::Observed(ConversationMode::from_flags(file.option_flags()));
        self.cut(label, source, mode);
        let mut words = Vec::new();
        for utterance in file.utterances() {
            walk_words(
                &utterance.main.content.content,
                None,
                &mut |item| match item {
                    WordItem::Word(word) => words.push(word.location),
                    WordItem::ReplacedWord(replaced) => {
                        words.push(replaced.word.location);
                        words.extend(replaced.replacement.words.iter().map(|word| word.location));
                    }
                    WordItem::Separator(_) => {}
                },
            );
        }
        for location in words {
            let talkbank_model::Location::Located(span) = location else {
                return Err(format!("{label}: a parsed word is unlocated").into());
            };
            let text = source
                .get(span.start()..span.end())
                .filter(|text| !text.is_empty())
                .ok_or_else(|| format!("{label}: a word span {span:?} cuts no text"))?;
            let route = FragmentRoute {
                api: Api::Fragment(FragmentApi::Word),
                mode,
            };
            self.record(route, text, || {
                format!("{label} word {text:?} at byte {}", span.start())
            });
        }
        Ok(())
    }

    /// A standard tier's content for its own entry point, and the items of
    /// `%mor`, `%gra` and `%pho` for theirs: each whitespace-separated token,
    /// leaving out what the item entry points do not take (a `%mor`
    /// terminator or clitic chain, a `%pho` group).
    fn cut_tier_content(line: usize, tier: &str, push: &mut impl FnMut(String, Api, &str)) {
        let Some((label, content)) = tier
            .strip_prefix('%')
            .and_then(|rest| rest.split_once(":\t"))
        else {
            return;
        };
        let Some(api) = TierApi::of_label(label) else {
            return;
        };
        push(
            format!("line {line} %{label} content"),
            Api::Fragment(FragmentApi::TierContent(api)),
            content,
        );
        let Some(item) = api.item_api() else {
            return;
        };
        for token in content
            .split_whitespace()
            .filter(|token| item.admits(token))
        {
            push(
                format!("line {line} %{label} item {token:?}"),
                Api::Fragment(item.fragment_api()),
                token,
            );
        }
    }

    /// The whole file, and each fragment a caller may hand a fragment API.
    fn cut(&mut self, label: &str, source: &str, mode: ContextEvidence) {
        let mut record = |suffix: String, api, input: &str| {
            self.record(FragmentRoute { api, mode }, input, || {
                format!("{label} {suffix}")
            });
        };
        record("file".into(), Api::File, source);
        // Logical lines: a line and the continuation lines (leading tab) after it.
        let mut logical: Vec<(usize, &str)> = Vec::new();
        let mut start = 0;
        let mut first = 1;
        for (number, (at, _)) in (1..).zip(source.match_indices('\n')) {
            let next = at + 1;
            if !source[next..].starts_with('\t') {
                logical.push((first, &source[start..next]));
                start = next;
                first = number + 1;
            }
        }
        let mut index = 0;
        while index < logical.len() {
            let (line, text) = logical[index];
            if text.starts_with('@') {
                record(
                    format!("line {line} header"),
                    Api::Fragment(FragmentApi::Header),
                    text,
                );
                if text.starts_with("@ID:") {
                    record(
                        format!("line {line} @ID header"),
                        Api::Fragment(FragmentApi::IdHeader),
                        text,
                    );
                }
                if let Some(entries) = text.strip_prefix("@Participants:\t") {
                    for entry in entries.split(',').map(str::trim).filter(|e| !e.is_empty()) {
                        record(
                            format!("line {line} participant {entry:?}"),
                            Api::Fragment(FragmentApi::ParticipantEntry),
                            entry,
                        );
                    }
                }
                index += 1;
            } else if text.starts_with('*') {
                let begin = text.as_ptr() as usize - source.as_ptr() as usize;
                let mut end = begin + text.len();
                record(
                    format!("line {line} main tier"),
                    Api::Fragment(FragmentApi::MainTier),
                    text,
                );
                index += 1;
                while let Some(&(tier_line, tier)) = logical.get(index) {
                    if !tier.starts_with('%') {
                        break;
                    }
                    record(
                        format!("line {tier_line} dependent tier"),
                        Api::Fragment(FragmentApi::DependentTier),
                        tier,
                    );
                    Self::cut_tier_content(tier_line, tier, &mut |suffix, api, input| {
                        record(suffix, api, input);
                    });
                    end += tier.len();
                    index += 1;
                }
                record(
                    format!("line {line} utterance"),
                    Api::Fragment(FragmentApi::Utterance),
                    &source[begin..end],
                );
            } else {
                index += 1;
            }
        }
    }
}

// Test concurrency example-deck-isolation: every parser, deck and observation is locally owned.
// Authored inputs are immutable during qualification.

// Test state example-deck-inputs: the committed example pages and their CHAT files are read-only.
// Native parser objects, admitted decks and completed observations are local. No subprocess,
// mutable environment, clock, network or write is needed.

/// Guards: Every committed valid example and each of its header, `@ID`, participant-entry,
///   utterance, main-tier, dependent-tier, tier-content, word and `%mor`/`%gra`/`%pho` item
///   fragments parse to the same model on both parsers through the matching public API, under every invocation fitting the file's conversation mode, three line endings and two
///   origins, and to the same model under CRLF and CR as under the authored LF (a model holds
///   one line-break convention, `canonical_line_breaks`). A fragment API that drifts from the
///   file API, from its peer, or with the line endings, turns this red.
/// Kind: contract
/// Not a type: The shared claim type admits reports that leave a file valid, and the deck maps each cut to
///   a closed API. Each comparison binds the exact bytes, API and observed context once, even
///   when several authored sources supply that same invocation. Calls carry only compatible modes.
///   `CleanModel` consumes completed diagnostics before comparison. Whether the peer parsers give
///   equal models for these bytes through each entry point is decided only by running them.
/// State: [example-deck-inputs]
/// Concurrency: [example-deck-isolation]
#[test]
fn every_valid_example_agrees_through_each_public_api() -> Result<(), Failure> {
    let root = RepoRoot::resolve(None)?;
    let primary = talkbank_parser::TreeSitterParser::new()?;
    let deck = ExampleDeck::load(&root, &primary, Claimed::Valid)?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut observations = 0;
    let mut failures = Vec::new();
    for case in deck.cases() {
        let calls = case.route.api.calls(case.route.mode);
        let authored = case.input;
        for transport in [Transport::Authored, Transport::CrLf, Transport::Cr] {
            let input = transport.apply(case.input);
            for placement in [Placement::Start, Placement::Embedded] {
                for call in calls.clone() {
                    observations += 1;
                    if let Err(failure) = call.compare(
                        Demand::BothAdmitEqual,
                        (&primary, &input),
                        (&native, &input),
                        placement,
                    ) {
                        failures.push(format!(
                            "{} [{call:?} {transport:?} {placement:?}]: {failure}",
                            case.witness.first_location
                        ));
                    }
                    // The model does not depend on the line endings: each
                    // parser builds from these bytes what it builds from the
                    // authored ones. The peer comparison above then carries
                    // the equality to the other parser.
                    if matches!(transport, Transport::Authored) {
                        continue;
                    }
                    observations += 1;
                    if let Err(failure) = call.compare(
                        Demand::BothAdmitEqual,
                        (&primary, authored),
                        (&primary, &input),
                        placement,
                    ) {
                        failures.push(format!(
                            "{} [{call:?} authored against {transport:?} {placement:?}, \
                             Tree-sitter on both sides]: {failure}",
                            case.witness.first_location
                        ));
                    }
                }
            }
        }
    }
    eprintln!(
        "{} authored occurrences; {} distinct cases; {observations} comparisons; {} failures",
        deck.occurrences,
        deck.distinct_cases(),
        failures.len()
    );
    if failures.is_empty() {
        Ok(())
    } else {
        failures.sort();
        Err(failures.join("\n").into())
    }
}

/// Guards: Every committed example claimed invalid, whole and cut into each
///   fragment a public API takes, under every invocation fitting the file's mode and two origins:
///   neither parser reports an internal failure. The error and recovery arms of every entry point
///   run here; a parser that fails on input it should only diagnose turns this red.
/// Kind: contract
/// Not a type: `Demand::NoInternalFailure` is the closed statement of what is specified for such
///   bytes; findings and recovered models are deliberately not compared, since neither diagnostic
///   parity nor recovery fidelity is a goal. Whether a parser fails internally on these bytes is
///   decided only by running it.
/// State: [example-deck-inputs]
/// Concurrency: [example-deck-isolation]
#[test]
fn no_error_example_fragment_fails_either_parser() -> Result<(), Failure> {
    let root = RepoRoot::resolve(None)?;
    let primary = talkbank_parser::TreeSitterParser::new()?;
    let deck = ExampleDeck::load(&root, &primary, Claimed::Invalid)?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut observations = 0;
    let mut failures = Vec::new();
    for case in deck.cases() {
        for placement in [Placement::Start, Placement::Embedded] {
            for call in case.route.api.calls(case.route.mode) {
                observations += 1;
                if let Err(failure) = call.compare(
                    Demand::NoInternalFailure,
                    (&primary, case.input),
                    (&native, case.input),
                    placement,
                ) {
                    failures.push(format!(
                        "{} [{call:?} {placement:?}]: {failure}",
                        case.witness.first_location
                    ));
                }
            }
        }
    }
    eprintln!(
        "{} authored error occurrences; {} distinct cases; {observations} comparisons; {} failures",
        deck.occurrences,
        deck.distinct_cases(),
        failures.len()
    );
    if failures.is_empty() {
        Ok(())
    } else {
        failures.sort();
        Err(failures.join("\n").into())
    }
}
