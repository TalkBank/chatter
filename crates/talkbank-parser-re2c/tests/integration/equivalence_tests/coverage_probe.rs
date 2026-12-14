//! Run a generated batch with the same model-comparison code as the authored measure.

use std::num::NonZeroUsize;
use std::ops::Range;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use talkbank_model::model::{
    ContentStructure, Descend, LeafContent, Line, Pause, PauseDuration, Terminator, TimedPause,
    WriteChat,
};
use talkbank_model::validation::{ClassifiedFailure, ValidChatFile, ValidationFailure};
use talkbank_model::{ErrorCode, Location, RuleSelection, TranscriptName, errors::LineMap};

use super::{
    both_parsers,
    comparison::{admit_source_pair, observe_identical},
};

#[derive(Serialize)]
struct SourceEdit {
    range: Range<usize>,
    replacement: String,
}

/// The requested main-tier construct must survive at this exact byte range.
#[derive(Deserialize)]
struct TerminatorClaim {
    range: Range<usize>,
    spelling: String,
}

#[derive(Deserialize)]
struct Case {
    path: PathBuf,
    #[serde(flatten)]
    expectation: Expectation,
}

#[derive(Deserialize)]
#[serde(tag = "expect", rename_all = "snake_case")]
enum Expectation {
    Valid { terminator: Option<TerminatorClaim> },
    SemanticRefusal { code: ErrorCode, line: NonZeroUsize },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Request {
    Pause(String),
    Terminators(Vec<String>),
}

#[derive(Deserialize)]
struct ProbeInput {
    cases: Vec<Case>,
    mutation: Request,
}

enum Mutation {
    Pause(String),
    Terminators(Vec<String>),
}

impl TryFrom<Request> for Mutation {
    type Error = String;

    fn try_from(request: Request) -> Result<Self, Self::Error> {
        match request {
            Request::Pause(text) => {
                let duration = TimedPause::new(text).map_err(|error| error.to_string())?;
                let pause = Pause::new(Location::unlocated(), PauseDuration::Timed(duration));
                Ok(Self::Pause(pause.to_chat_string()))
            }
            Request::Terminators(spellings) => {
                let accepted = spellings
                    .into_iter()
                    .map(|spelling| {
                        Terminator::try_from_chat_str(Location::unlocated(), &spelling)
                            .map(|marker| marker.to_chat_string())
                            .ok_or_else(|| {
                                format!("no model terminator for grammar spelling {spelling:?}")
                            })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Self::Terminators(accepted))
            }
        }
    }
}

#[derive(Serialize, Default)]
struct Edits {
    mutations: Vec<SourceEdit>,
    reductions: Vec<SourceEdit>,
}

fn plan_edits(
    model: &ValidChatFile,
    source: &str,
    mutation: &Mutation,
    claim: Option<&TerminatorClaim>,
) -> Result<Edits, String> {
    let mut edits = Edits::default();
    let mut pending_claim = claim;
    let lines = model
        .document()
        .canonical_source_lines(source)
        .ok_or("CHAT serialization changed the candidate")?;
    for (line, range) in lines {
        let Line::Utterance(utterance) = line else {
            continue;
        };
        let start = utterance
            .main
            .location
            .span()
            .ok_or("unlocated main tier")?
            .start();
        if !range.contains(&start) || !source.is_char_boundary(start) {
            return Err("main tier does not belong to its canonical source line".to_owned());
        }
        // A model line can own preceding headers. Keep those headers and
        // remove only the main tier and its dependent tiers.
        edits.reductions.push(SourceEdit {
            range: start..range.end,
            replacement: String::new(),
        });
        let body = &utterance.main.content;
        match mutation {
            Mutation::Pause(pause) => {
                for item in &body.content {
                    item.structure().walk(&mut |node| {
                        if let ContentStructure::Leaf(leaf) = node
                            && let LeafContent::Pause = leaf.content
                            && let Some(span) = leaf.location.span()
                            && span.start() >= start
                            && span.end() <= range.end
                            && let Some(written) = source.get(span.start()..span.end())
                            && written.starts_with('(')
                            && written.ends_with(')')
                            && written != pause
                        {
                            edits.mutations.push(SourceEdit {
                                range: span.start()..span.end(),
                                replacement: pause.clone(),
                            });
                        }
                        Descend::Into
                    });
                }
            }
            Mutation::Terminators(spellings) => {
                let Some(marker) = body.ending.terminator() else {
                    continue;
                };
                let marker_range = marker
                    .location()
                    .span()
                    .ok_or("unlocated terminator")?
                    .to_range();
                let written = marker.to_chat_string();
                if marker_range.start < start
                    || marker_range.end > range.end
                    || source.get(marker_range.clone()) != Some(written.as_str())
                {
                    return Err("terminator span does not name the modeled CHAT marker".to_owned());
                }
                if pending_claim.is_some_and(|target| {
                    target.range == marker_range && target.spelling == written
                }) {
                    pending_claim = None;
                }
                edits.mutations.extend(
                    spellings
                        .iter()
                        .filter(|spelling| **spelling != written)
                        .map(|spelling| SourceEdit {
                            range: marker_range.clone(),
                            replacement: spelling.clone(),
                        }),
                );
            }
        }
    }
    if pending_claim.is_some() {
        return Err(
            "the replacement did not parse as the requested main-tier terminator".to_owned(),
        );
    }
    Ok(edits)
}

fn check_refusal(
    failure: ValidationFailure,
    code: ErrorCode,
    line: NonZeroUsize,
    source_lines: &LineMap,
) -> Result<(), String> {
    let ClassifiedFailure::Invalid(invalid) = failure.classify() else {
        return Err("validation did not establish semantic invalidity".to_owned());
    };
    let mut errors = invalid
        .failure()
        .diagnostics()
        .iter()
        .filter(|d| d.is_error());
    if let Some(diagnostic) = errors.next()
        && diagnostic.code == code
        && diagnostic
            .location
            .span()
            .is_some_and(|span| source_lines.line_of(span.start()) + 1 == line.get())
        && errors.next().is_none()
    {
        return Ok(());
    }
    Err(format!(
        "expected only {code} on line {line}, got {:?}",
        invalid.failure().diagnostics()
    ))
}

/// Guards: Each exact input earns a coverage verdict through both parsers.
///   Valid inputs preserve their CHAT and JSON. A claimed refusal must parse
///   identically and then trigger exactly the named semantic error on the given line.
/// Kind: measurement
/// Not a type: The peer comparison owns one admitted model and its exact export. The
/// two independent parsers and the serializers still have to agree on the input bytes.
/// State: A development tool supplies immutable, generated CHAT derived from authored sources
/// and an exclusive result path. No cache, published example or model export is written.
/// Concurrency: Each process owns its parsers and writes its own result file once.
#[test]
#[ignore = "invoked only by coverage-search with a generated batch"]
fn authored_witness_batch() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = std::env::var_os("CHATTER_COVERAGE_BATCH").ok_or("missing probe batch")?;
    let result = std::env::var_os("CHATTER_COVERAGE_RESULTS").ok_or("missing probe result path")?;
    let ProbeInput { cases, mutation } = serde_json::from_slice(&std::fs::read(manifest)?)?;
    if cases.is_empty() {
        return Err("empty probe batch".into());
    }
    let mutation = Mutation::try_from(mutation)?;
    let (tree_sitter, re2c) = both_parsers();
    let results = cases
        .iter()
        .map(|Case { path, expectation }| {
            let source = std::fs::read_to_string(path)?;
            let name = TranscriptName::for_path(path);
            let outcome = match expectation {
                Expectation::Valid { terminator } => {
                    observe_identical(&tree_sitter, &re2c, &source, RuleSelection::default(), name)
                        .and_then(|agreed| {
                            let edits =
                                plan_edits(&agreed.model, &source, &mutation, terminator.as_ref())?;
                            let json = std::str::from_utf8(&agreed.json)
                                .map_err(|error| error.to_string())?;
                            let imported = ValidChatFile::from_json(json, name)
                                .map_err(|error| error.to_string())?;
                            if serde_json::to_vec(&imported).map_err(|error| error.to_string())?
                                != agreed.json
                            {
                                return Err("JSON roundtrip changed the candidate".to_owned());
                            }
                            Ok(edits)
                        })
                }
                Expectation::SemanticRefusal { code, line } => {
                    admit_source_pair(&tree_sitter, &re2c, &source).and_then(|(left, right)| {
                        let lines = LineMap::new(&source);
                        for parsed in [left, right] {
                            let Err(failure) = parsed.align().validate(
                                RuleSelection::default(),
                                &talkbank_model::NullErrorSink,
                                name,
                            ) else {
                                return Err("validation accepted the proposed refusal".to_owned());
                            };
                            check_refusal(failure, *code, *line, &lines)?;
                        }
                        Ok(Edits::default())
                    })
                }
            };
            Ok::<_, std::io::Error>(outcome)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let result = std::fs::File::create_new(result)?;
    serde_json::to_writer(result, &results)?;
    Ok(())
}
