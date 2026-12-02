//! Find representative CHAT files from a corpus data directory for each target language
//!
//! Walks data repositories, filters by language header, scores files by
//! construct coverage, line count, tier variety, and speaker diversity.
//!
//! Usage:
//!   cargo run --bin extract_corpus_candidates -- \
//!     --data-dir ../data \
//!     --languages eng,zho,fra,deu,spa,jpn \
//!     --node-types ../../../tree-sitter-talkbank/src/node-types.json \
//!     --max-lines 200 \
//!     --top 10

use anyhow::Context;
use clap::ArgAction;
use clap::Parser as ClapParser;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use talkbank_model::model::TranscriptName;
use talkbank_model::validation::{AlignmentValidation, ReportCoverage};
use talkbank_model::{CompletedDiagnostics, ErrorCollector, InternalFailure, RuleSelection};
use talkbank_parser::TreeSitterParser;
use walkdir::WalkDir;

#[derive(ClapParser)]
#[command(name = "extract_corpus_candidates")]
#[command(about = "Find representative CHAT files for the reference corpus")]
struct Args {
    /// Root directory containing data repositories
    #[arg(long)]
    data_dir: PathBuf,

    /// Comma-separated list of target language codes
    #[arg(long)]
    languages: String,

    /// Path to tree-sitter node-types.json (for scoring unique node types)
    #[arg(long)]
    node_types: PathBuf,

    /// Maximum line count (files above this are skipped)
    #[arg(long, default_value = "200")]
    max_lines: usize,

    /// Number of top candidates per language
    #[arg(long, default_value = "10")]
    top: usize,

    /// Optional cap on number of .cha files to inspect (for fast iteration).
    #[arg(long)]
    max_files: Option<usize>,

    /// Output as JSON
    #[arg(long)]
    json: bool,

    /// Require successful parsing via Rust parser API (not just CST parse).
    #[arg(long, default_value_t = true, action = ArgAction::Set)]
    require_rust_parse: bool,

    /// Require zero diagnostics from Rust model validation.
    #[arg(long, default_value_t = true, action = ArgAction::Set)]
    require_rust_validation: bool,

    /// Include alignment checks when Rust validation is enabled.
    #[arg(long, default_value_t = true, action = ArgAction::Set)]
    validate_alignment: bool,

    /// Optional output file for results (JSON if --json, text otherwise).
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
struct Candidate {
    path: String,
    language: String,
    line_count: usize,
    unique_node_types: usize,
    tier_variety: Vec<String>,
    speaker_count: usize,
    has_mor: bool,
    has_gra: bool,
    has_pho: bool,
    has_wor: bool,
    rust_parse_errors: usize,
    rust_validation_errors: Option<usize>,
    score: f64,
}

#[derive(Clone, Copy)]
enum ParseSelection {
    Clean,
    RetainFindings,
}

#[derive(Clone, Copy)]
struct ReviewPolicy {
    parse: ParseSelection,
    validation: Option<ReportCoverage>,
}

impl ReviewPolicy {
    fn from_args(args: &Args) -> Self {
        let parse = if args.require_rust_parse {
            ParseSelection::Clean
        } else {
            ParseSelection::RetainFindings
        };
        let validation = args.require_rust_validation.then(|| {
            let alignment = if args.validate_alignment {
                AlignmentValidation::IncludeTierAlignment
            } else {
                AlignmentValidation::Structure
            };
            ReportCoverage::new(RuleSelection::new(), alignment)
        });
        Self { parse, validation }
    }
}

/// Evidence from the single native document parse that supplied both the
/// syntax metrics and the model carrying any validation findings.
struct CandidateReview {
    unique_nodes: usize,
    parse_findings: usize,
    validation_findings: Option<usize>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    if !args.node_types.exists() {
        anyhow::bail!(
            "--node-types path does not exist: {}",
            args.node_types.display()
        );
    }

    let mut all_candidates: BTreeMap<String, Vec<Candidate>> = args
        .languages
        .split(',')
        .map(|lang| (lang.trim().to_lowercase(), Vec::new()))
        .collect();
    let parser = TreeSitterParser::new().context("initializing the CHAT parser")?;
    let policy = ReviewPolicy::from_args(&args);

    // Admit the repository selection before scanning. An enumeration failure
    // must not silently turn a partial selection into a complete report.
    let entries = fs::read_dir(&args.data_dir)
        .with_context(|| format!("reading data directory {}", args.data_dir.display()))?;
    let mut data_repos = Vec::new();
    for entry in entries {
        let entry = entry
            .with_context(|| format!("enumerating data directory {}", args.data_dir.display()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with("-data") && !name.ends_with("-xml") {
            let path = entry.path();
            let metadata = fs::metadata(&path)
                .with_context(|| format!("reading repository metadata {}", path.display()))?;
            if metadata.is_dir() {
                data_repos.push(path);
            }
        }
    }

    if data_repos.is_empty() {
        data_repos.push(args.data_dir.clone());
    }

    eprintln!(
        "Scanning {} data repos for {} languages...",
        data_repos.len(),
        all_candidates.len()
    );

    let mut scanned_files = 0usize;
    let mut accepted_files = 0usize;

    'repo_loop: for repo in &data_repos {
        for entry in WalkDir::new(repo) {
            if let Some(limit) = args.max_files
                && scanned_files >= limit
            {
                break 'repo_loop;
            }
            let entry = entry.with_context(|| format!("traversing {}", repo.display()))?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("cha") {
                continue;
            }
            scanned_files += 1;

            let source = fs::read_to_string(path)
                .with_context(|| format!("reading selected CHAT file {}", path.display()))?;

            // Check line count
            let line_count = source.lines().count();
            if line_count > args.max_lines || line_count < 10 {
                continue;
            }

            let Some(language) = extract_language(&source).map(str::to_lowercase) else {
                continue;
            };
            let Some(candidates) = all_candidates.get_mut(&language) else {
                continue;
            };

            let Some(review) = review_candidate(&parser, &source, policy)
                .with_context(|| format!("reviewing {}", path.display()))?
            else {
                continue;
            };

            let (tiers, speakers) = source_categories(&source);
            let has_mor = tiers.contains("mor");
            let has_gra = tiers.contains("gra");
            let has_pho = tiers.contains("pho");
            let has_wor = tiers.contains("wor");

            // Scoring: prefer variety, short files, multiple speakers
            let line_score = if line_count <= 50 {
                1.0
            } else if line_count <= 100 {
                0.8
            } else {
                0.5
            };

            let tier_score = tiers.len() as f64 * 0.2;
            let node_score = review.unique_nodes as f64 * 0.01;
            let speaker_score = if speakers >= 2 { 0.3 } else { 0.0 };
            let mor_bonus = if has_mor { 0.5 } else { 0.0 };

            let score = line_score + tier_score + node_score + speaker_score + mor_bonus;

            // Reason: the report gives the host path for a person to open, never as a key.
            #[allow(clippy::disallowed_methods)]
            let candidate = Candidate {
                path: path.to_string_lossy().to_string(),
                language,
                line_count,
                unique_node_types: review.unique_nodes,
                tier_variety: tiers.into_iter().map(str::to_owned).collect(),
                speaker_count: speakers,
                has_mor,
                has_gra,
                has_pho,
                has_wor,
                rust_parse_errors: review.parse_findings,
                rust_validation_errors: review.validation_findings,
                score,
            };

            candidates.push(candidate);
            accepted_files += 1;
        }
    }

    eprintln!(
        "Scanned {} .cha files; accepted {} candidates before top-N truncation.",
        scanned_files, accepted_files
    );

    // Sort by score and take top N
    for candidates in all_candidates.values_mut() {
        candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
        candidates.truncate(args.top);
    }

    let rendered = if args.json {
        serde_json::to_string_pretty(&all_candidates)?
    } else {
        let mut out = String::new();
        for (lang, candidates) in &all_candidates {
            out.push_str(&format!(
                "\n=== {} ({} candidates) ===\n",
                lang.to_uppercase(),
                candidates.len()
            ));
            for (i, c) in candidates.iter().enumerate() {
                let validation = match c.rust_validation_errors {
                    Some(count) => count.to_string(),
                    None => "not run".to_owned(),
                };
                out.push_str(&format!(
                    "  {}. [score={:.2}] {} ({} lines, {} nodes, {} speakers, tiers: [{}], rust_parse_errors: {}, rust_validation_errors: {})\n",
                    i + 1,
                    c.score,
                    c.path,
                    c.line_count,
                    c.unique_node_types,
                    c.speaker_count,
                    c.tier_variety.join(", "),
                    c.rust_parse_errors,
                    validation
                ));
            }
        }
        out
    };

    if let Some(path) = &args.output {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, &rendered)?;
        eprintln!("Wrote candidate report: {}", path.display());
    } else {
        println!("{rendered}");
    }

    Ok(())
}

fn review_candidate(
    parser: &TreeSitterParser,
    source: &str,
    policy: ReviewPolicy,
) -> Result<Option<CandidateReview>, InternalFailure> {
    let sink = ErrorCollector::new();
    let (mut file, parsed) = parser.parse_chat_file_with_source(source, &sink);
    let parse_findings = CompletedDiagnostics::admit(sink.into_vec())?
        .diagnostics()
        .len();
    let Some(parsed) = parsed else {
        return Ok(None);
    };
    let root = parsed.root_node().node();
    // Native recovery cost includes MISSING and descendant ERROR nodes.
    if root.has_error() || (matches!(policy.parse, ParseSelection::Clean) && parse_findings != 0) {
        return Ok(None);
    }

    let validation_findings = if let Some(coverage) = policy.validation {
        let sink = ErrorCollector::new();
        file.report(coverage, &sink, TranscriptName::Anonymous);
        let count = CompletedDiagnostics::admit(sink.into_vec())?
            .diagnostics()
            .len();
        if count != 0 {
            return Ok(None);
        }
        Some(count)
    } else {
        None
    };
    Ok(Some(CandidateReview {
        unique_nodes: count_unique_node_types(root),
        parse_findings,
        validation_findings,
    }))
}

fn extract_language(source: &str) -> Option<&str> {
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix("@Languages:") {
            let rest = rest.trim();
            // Take the first language code
            let lang = rest.split([',', ' ']).next()?.trim();
            if lang.len() == 3 {
                return Some(lang);
            }
        }
    }
    None
}

fn count_unique_node_types(root: tree_sitter::Node<'_>) -> usize {
    let mut types = BTreeSet::new();
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.is_named() {
            types.insert(node.kind());
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return types.len();
            }
        }
    }
}

fn source_categories(source: &str) -> (BTreeSet<&str>, usize) {
    let mut tiers = BTreeSet::new();
    let mut speakers = BTreeSet::new();
    for line in source.lines() {
        if let Some(prefix) = line.strip_prefix('%') {
            tiers.insert(prefix.split_once(':').map_or(prefix, |(tier, _)| tier));
        } else if let Some(prefix) = line.strip_prefix('*') {
            speakers.insert(
                prefix
                    .split_once(':')
                    .map_or(prefix, |(speaker, _)| speaker),
            );
        }
    }
    (tiers, speakers.len())
}
