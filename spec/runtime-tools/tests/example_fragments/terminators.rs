//! Independent model expectations for authored main/dependent-tier ending combinations.

use super::policy::Invocation;
use super::{Failure, Placement, Transport, observation::check_parse};
use talkbank_model::model::dependent_tier::wor::WorItem;
use talkbank_model::{ChatParser, DependentTier, Separator, Utterance, UtteranceContent};

#[derive(Clone, Copy)]
enum ExpectedTier {
    MorEnding(&'static str),
    WorEnding(&'static str),
    WorTagMarker(&'static str),
}

impl ExpectedTier {
    fn ending(self) -> &'static str {
        match self {
            Self::MorEnding(ending) | Self::WorEnding(ending) => ending,
            Self::WorTagMarker(_) => ".",
        }
    }

    fn wrong(self) -> Self {
        match self {
            Self::MorEnding(_) => Self::MorEnding("."),
            Self::WorEnding(_) => Self::WorEnding("."),
            Self::WorTagMarker(_) => Self::WorTagMarker(","),
        }
    }
}

/// One utterance of an authored reference file, with the ending declared for it.
struct UtteranceWitness<'a> {
    input: &'a str,
    expected: ExpectedTier,
}

impl UtteranceWitness<'_> {
    fn check(&self, utterance: &Utterance) -> Result<(), String> {
        let main = utterance
            .main
            .content
            .terminator
            .as_ref()
            .ok_or("main terminator was dropped")?;
        let [entry] = utterance.dependent_tiers.as_slice() else {
            return Err("expected exactly one retained dependent tier".into());
        };
        match (self.expected, utterance.main.content.content.as_slice()) {
            (
                ExpectedTier::WorTagMarker(_),
                [
                    UtteranceContent::Word(_),
                    UtteranceContent::Separator(Separator::Tag { .. }),
                ],
            ) => {}
            (
                ExpectedTier::MorEnding(_) | ExpectedTier::WorEnding(_),
                [UtteranceContent::Word(_)],
            ) => {}
            _ => return Err("main word/separator sequence differs from the spec".into()),
        }
        let ending = match self.expected {
            ExpectedTier::MorEnding(_) => {
                let DependentTier::Mor(mor) = &entry.tier else {
                    return Err("MOR tier was rejected or reclassified".into());
                };
                mor.terminator.to_string()
            }
            ExpectedTier::WorEnding(_) | ExpectedTier::WorTagMarker(_) => {
                let DependentTier::Wor(wor) = &entry.tier else {
                    return Err("WOR tier was rejected or reclassified".into());
                };
                match (self.expected, wor.items.as_slice()) {
                    (ExpectedTier::WorEnding(_), [WorItem::Word(_)]) => {}
                    (
                        ExpectedTier::WorTagMarker(expected),
                        [WorItem::Word(_), WorItem::Separator { marker, .. }],
                    ) if marker.as_str() == expected => {}
                    _ => return Err("WOR word/separator sequence differs from the spec".into()),
                }
                wor.terminator
                    .as_ref()
                    .ok_or("WOR terminator was dropped")?
                    .to_string()
            }
        };
        let expected = self.expected.ending();
        if main.to_string() != expected || ending != expected {
            return Err(format!(
                "expected {expected}, main={main}, dependent={ending}"
            ));
        }
        Ok(())
    }
}

// Test state ending-reference-inputs: two immutable authored reference files, each read once per
// test; parser objects and observations are local. No writes, subprocesses, environment or network.

// Test concurrency ending-reference-isolation: every input is read-only and every parser and
// model is owned by its test.

// Specific fixture expectations, not a replacement terminator vocabulary: the
// ending each utterance of the reference file declares, in file order.
const MOR_REFERENCE: &str = "corpus/reference/tiers/mor-ending-combinations.cha";
const MOR_WITNESSES: &[ExpectedTier; 8] = &[
    ExpectedTier::MorEnding("+..."),
    ExpectedTier::MorEnding("+/."),
    ExpectedTier::MorEnding("+//."),
    ExpectedTier::MorEnding("+..?"),
    ExpectedTier::MorEnding("+/?"),
    ExpectedTier::MorEnding("+//?"),
    ExpectedTier::MorEnding("+!?"),
    ExpectedTier::MorEnding("+."),
];
const WOR_REFERENCE: &str = "corpus/reference/tiers/wor-ending-combinations.cha";
const WOR_WITNESSES: &[ExpectedTier; 8] = &[
    ExpectedTier::WorEnding("+\"/."),
    ExpectedTier::WorEnding("+//."),
    ExpectedTier::WorEnding("+..."),
    ExpectedTier::WorEnding("+/."),
    ExpectedTier::WorTagMarker("„"),
    ExpectedTier::WorEnding("+/?"),
    ExpectedTier::WorEnding("+..?"),
    ExpectedTier::WorEnding("+//?"),
];

/// A complete reference file and the ending declared for each of its utterances.
struct ReferenceEndingWitness {
    source: String,
    declarations: &'static [ExpectedTier],
}

impl ReferenceEndingWitness {
    fn admit(
        root: &generators::repo_paths::RepoRoot,
        path: &str,
        declarations: &'static [ExpectedTier],
    ) -> Result<Self, Failure> {
        let witness = Self {
            source: std::fs::read_to_string(root.join(path))?,
            declarations,
        };
        let observed = witness.utterances().count();
        if observed != declarations.len() {
            return Err(format!(
                "{path}: {} declared endings, {observed} utterances",
                declarations.len()
            )
            .into());
        }
        Ok(witness)
    }

    /// Each utterance's text, its main tier through its last dependent tier,
    /// paired with its declared ending.
    fn utterances(&self) -> impl Iterator<Item = UtteranceWitness<'_>> {
        let source = self.source.as_str();
        let end = source.find("\n@End").map_or(source.len(), |at| at + 1);
        let starts = source[..end].match_indices("\n*").map(|(at, _)| at + 1);
        let ends = starts.clone().skip(1).chain(std::iter::once(end));
        starts
            .zip(ends)
            .map(move |(start, stop)| &source[start..stop])
            .zip(self.declarations.iter().copied())
            .map(|(input, expected)| UtteranceWitness { input, expected })
    }

    fn check(&self, parser: &impl ChatParser, transport: Transport) -> Result<(), String> {
        let source = transport.apply(&self.source);
        check_parse(
            |sink| parser.parse_chat_file(&source, 0, sink),
            |chat| {
                let utterances: Vec<_> = chat.utterances().collect();
                if utterances.len() != self.declarations.len() {
                    return Err(format!(
                        "expected {} utterances, observed {}",
                        self.declarations.len(),
                        utterances.len()
                    ));
                }
                for (utterance, witness) in utterances.into_iter().zip(self.utterances()) {
                    witness.check(utterance)?;
                }
                Ok(())
            },
        )
    }
}

/// Guards: Each declared MOR and WOR ending survives public contextual utterance parsing
/// Kind: contract
/// Not a type: ReferenceEndingWitness admits an authored reference file only when its utterance
///   count equals its declared endings, and yields each utterance with its ending. CleanModel
///   consumes intrinsic completion and ParseWarnings admission before comparison while
///   retaining that evidence. Sixteen
///   authored witnesses require exact main and dependent ending spellings retained word/separator
///   sequences and refusal of deliberately wrong expectations. Those semantic bytes remain
///   independent of parser equality.
/// State: [ending-reference-inputs]
/// Concurrency: [ending-reference-isolation]
#[test]
fn authored_dependent_endings_survive_both_public_utterance_parsers() -> Result<(), Failure> {
    let root = generators::repo_paths::RepoRoot::resolve(None)?;
    let references = [
        ReferenceEndingWitness::admit(&root, MOR_REFERENCE, MOR_WITNESSES)?,
        ReferenceEndingWitness::admit(&root, WOR_REFERENCE, WOR_WITNESSES)?,
    ];
    let witnesses: Vec<_> = references
        .iter()
        .flat_map(ReferenceEndingWitness::utterances)
        .collect();
    let primary = talkbank_parser::TreeSitterParser::new()?;
    let native = talkbank_parser_re2c::Re2cParser::new();

    fn check(
        parser: &impl ChatParser,
        witness: &UtteranceWitness<'_>,
        input: &str,
        invocation: Invocation,
        placement: Placement,
    ) -> Result<(), String> {
        let context = invocation.context();
        check_parse(
            |sink| match &context {
                None => parser.parse_utterance(input, placement.offset(), sink),
                Some(context) => {
                    parser.parse_utterance_with_context(input, placement.offset(), context, sink)
                }
            },
            |utterance| witness.check(utterance),
        )
    }

    let mut observations = 0;
    for witness in &witnesses {
        for transport in [Transport::Authored, Transport::CrLf, Transport::Cr] {
            let input = transport.apply(witness.input);
            for invocation in Invocation::ALL {
                for placement in [Placement::Start, Placement::Embedded] {
                    check(&primary, witness, &input, invocation, placement)?;
                    check(&native, witness, &input, invocation, placement)?;
                    observations += 2;
                }
            }
        }
        // Both backends must refuse an incorrect expectation even if they agree.
        let wrong = UtteranceWitness {
            input: witness.input,
            expected: witness.expected.wrong(),
        };
        assert!(
            check(
                &primary,
                &wrong,
                wrong.input,
                Invocation::Implicit,
                Placement::Start
            )
            .is_err()
        );
        assert!(
            check(
                &native,
                &wrong,
                wrong.input,
                Invocation::Implicit,
                Placement::Start
            )
            .is_err()
        );
    }
    eprintln!(
        "{} dependent-tier ending witnesses; {observations} independent model observations",
        witnesses.len()
    );
    Ok(())
}

/// Guards: Complete ending references retain every declared native dependent tier
/// Kind: transcript
/// Not a type: ReferenceEndingWitness admits an authored reference file only when its utterance
///   count equals its declared endings. CleanModel consumes intrinsic completion and
///   ParseWarnings admission before comparison while retaining that evidence. Two real
///   full-file references across three line endings and two native backends must retain the exact
///   declared eight utterances and each tier ending. A successful parse alone cannot establish
///   content completeness.
/// State: [ending-reference-inputs]
/// Concurrency: [ending-reference-isolation]
#[test]
fn authored_ending_references_retain_every_declared_tier() -> Result<(), Failure> {
    let root = generators::repo_paths::RepoRoot::resolve(None)?;
    let primary = talkbank_parser::TreeSitterParser::new()?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    for (path, declarations) in [
        (MOR_REFERENCE, MOR_WITNESSES.as_slice()),
        (WOR_REFERENCE, WOR_WITNESSES.as_slice()),
    ] {
        let witness = ReferenceEndingWitness::admit(&root, path, declarations)?;
        for transport in [Transport::Authored, Transport::CrLf, Transport::Cr] {
            witness.check(&primary, transport)?;
            witness.check(&native, transport)?;
        }
    }
    Ok(())
}
