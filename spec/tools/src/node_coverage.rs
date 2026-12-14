//! Which grammar node types the reference corpus actually exercises.
//!
//! # Why this is a library module
//!
//! It lived entirely in `bin/corpus_node_coverage.rs`, ending in
//! `std::process::exit(1)`. CI runs `cargo test`, never `cargo run`, so the
//! exit code had never been observed by anything, while
//! `book/src/contributing/reference-corpus.md` cites the tool as the coverage
//! check. The gate is now `tests/node_coverage.rs`.
//!
//! # An exclusion has a KIND, and the kind decides what else to check
//!
//! The exclusion list was `&[&str]` with its reasons in comment groups. That
//! is fine for reading and useless for checking, and it hid a question nobody
//! could ask: some missing types (`blank_line`, `illegal_curly_quote`,
//! `repeated_form_marker`) are not gaps at all. They are nodes the grammar
//! carries so the parser can DETECT invalid CHAT, and each has an error code
//! (E747, E256, E203, E233). A valid reference corpus cannot contain them.
//!
//! Once that reason is data rather than prose, it implies a check that did not
//! exist: if an invalid-by-construction node ever DOES appear in the reference
//! corpus, the corpus has acquired invalid content, and that is a finding
//! rather than an improvement in coverage. A flat string list can only ever
//! say "ignore this one", which is the same answer for both kinds and the
//! wrong one for this kind.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use tree_sitter::Parser as TSParser;
use tree_sitter_talkbank::LANGUAGE;
use walkdir::WalkDir;

use crate::repo_paths::RepoRoot;

/// Syntax whose occurrence is invalid independently of document options.
/// Context-dependent rules cannot be reported through this closed vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ForbiddenSyntax {
    BlankLine,
    CurlyQuote,
    RepeatedFormMarker,
    TrailingCompoundMarkers,
    /// The grammar's error production for a bracketed code no rule reads
    /// where it stands, and its two parts; always refused (E207).
    UnknownBracketedCode,
    UnknownCodeMarker,
    UnknownCodeRest,
}

impl ForbiddenSyntax {
    const fn kind(self) -> &'static str {
        match self {
            Self::BlankLine => "blank_line",
            Self::CurlyQuote => "illegal_curly_quote",
            Self::RepeatedFormMarker => "repeated_form_marker",
            Self::TrailingCompoundMarkers => "trailing_compound_markers",
            Self::UnknownBracketedCode => "unknown_bracketed_code",
            Self::UnknownCodeMarker => "unknown_code_marker",
            Self::UnknownCodeRest => "unknown_code_rest",
        }
    }

    const fn code(self) -> &'static str {
        match self {
            Self::BlankLine => "E747",
            Self::CurlyQuote => "E256",
            Self::RepeatedFormMarker => "E203",
            Self::TrailingCompoundMarkers => "E233",
            Self::UnknownBracketedCode | Self::UnknownCodeMarker | Self::UnknownCodeRest => "E207",
        }
    }
}

const INVALID_BY_CONSTRUCTION: &[ForbiddenSyntax] = &[
    ForbiddenSyntax::BlankLine,
    ForbiddenSyntax::CurlyQuote,
    ForbiddenSyntax::RepeatedFormMarker,
    ForbiddenSyntax::TrailingCompoundMarkers,
    ForbiddenSyntax::UnknownBracketedCode,
    ForbiddenSyntax::UnknownCodeMarker,
    ForbiddenSyntax::UnknownCodeRest,
];

/// Nodes absent from the valid reference corpus, pending policy-aware review.
/// This includes unselected lexical alternatives, recovery syntax and currently
/// unsupported forms, not only missing legal specimens. Appearance requires
/// adjudication before either the specimen or the exclusion can be accepted.
///
/// Checked in that direction too. Seven entries were deleted on the day this
/// check was written because the corpus had come to exercise them and nothing
/// had ever asked, which had been silently understating the coverage figure.
const NOT_YET_IN_CORPUS: &[&str] = &[
    // Generic fallbacks preserve unrecognised values for downstream validation.
    // Their presence alone certifies neither acceptance nor invalidity.
    // Canonical dates/times and separated ID language codes now select their
    // strict alternatives. Do not add malformed fallback specimens to the
    // valid corpus merely to exercise those lexical nodes (E518/E540/E541
    // and language-code admission retain their separate error controls).
    "generic_date",
    "generic_time",
    "generic_id_language",
    "generic_id_sex",
    "generic_media_status",
    "generic_media_type",
    "generic_number",
    "generic_option_name",
    "generic_recording_quality",
    "generic_transcription",
    // Parser-recovery concession: `;` is a `non_colon_separator` choice so
    // malformed input parses gracefully, but in well-formed CHAT semicolons
    // appear only inside `age_format` tokens (2;06.), never standalone.
    "semicolon",
    // Unsupported @ID SES values belong in the error specs.
    "generic_id_ses",
    // Recognized but unsupported syntax; not a request for valid specimens.
    "thumbnail_header",
    "thumbnail_prefix",
    "unsupported_dependent_tier",
    "unsupported_header",
    "unsupported_header_prefix",
    "unsupported_line",
    "unsupported_tier_prefix",
];

// Static policy sets are disjoint before any corpus or report can be built.
const _: () = {
    let mut i = 0;
    while i < INVALID_BY_CONSTRUCTION.len() {
        let left = INVALID_BY_CONSTRUCTION[i].kind().as_bytes();
        let mut j = 0;
        while j < NOT_YET_IN_CORPUS.len() {
            let right = NOT_YET_IN_CORPUS[j].as_bytes();
            let mut same = left.len() == right.len();
            let mut k = 0;
            while same && k < left.len() {
                same = left[k] == right[k];
                k += 1;
            }
            assert!(!same, "node type has two exclusion policies");
            j += 1;
        }
        i += 1;
    }
};

/// An unconditional syntax finding with at least one observed source file.
/// Its diagnostic code is derived from the closed syntax kind, never paired
/// independently or recovered from a second map with an empty fallback.
pub struct InvalidNodePresent {
    syntax: ForbiddenSyntax,
    first_file: PathBuf,
    additional_files: Vec<PathBuf>,
}

impl std::fmt::Display for InvalidNodePresent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ({}) in: {}",
            self.syntax.kind(),
            self.syntax.code(),
            self.first_file.display()
        )?;
        for file in &self.additional_files {
            write!(f, ", {}", file.display())?;
        }
        Ok(())
    }
}

/// One entry from `node-types.json`.
#[derive(Debug, Deserialize)]
struct NodeTypeEntry {
    #[serde(rename = "type")]
    type_name: String,
    named: bool,
    /// Only the COUNT matters (a non-empty list means a supertype), so the
    /// elements are skipped rather than modelled. A `SubtypeEntry` struct
    /// existed with both fields `#[allow(dead_code)]`, which is a shape that
    /// exists only to be ignored.
    #[serde(default)]
    subtypes: Vec<serde::de::IgnoredAny>,
}

/// One run's inputs.
pub struct Request {
    pub corpus_dir: PathBuf,
    pub node_types: PathBuf,
}

impl Request {
    /// The two paths this repository's own corpus run uses.
    ///
    /// # Why this is not a `Default`
    ///
    /// It was one, and the `Default` impl reached into the filesystem to
    /// resolve the repository root. `Default::default()` cannot fail, so a
    /// wrong or missing root had nowhere to go but a `panic!` two crates away,
    /// and that panic was the reason the root resolver could not return a
    /// `Result`. Taking an already-proved [`RepoRoot`] moves the failure to the
    /// one place that can report it, and states in the signature that this
    /// request is ABOUT a particular checkout rather than about nothing.
    #[must_use]
    pub fn for_repo(root: &RepoRoot) -> Self {
        Self {
            corpus_dir: root.join("corpus").join("reference"),
            node_types: root.join("grammar").join("src").join("node-types.json"),
        }
    }
}

/// A completed, nonempty corpus measurement and its required node inventory.
pub struct Report {
    required: NonZeroUsize,
    missing: Vec<String>,
    invalid_present: Vec<InvalidNodePresent>,
    stale_exclusions: Vec<&'static str>,
    files_parsed: NonZeroUsize,
    files_with_errors: usize,
    supertype_count: usize,
}

impl Report {
    #[must_use]
    pub const fn required(&self) -> usize {
        self.required.get()
    }

    #[must_use]
    pub const fn exercised(&self) -> usize {
        self.required() - self.missing.len()
    }

    #[must_use]
    pub fn coverage_pct(&self) -> f64 {
        (self.exercised() as f64 / self.required() as f64) * 100.0
    }

    #[must_use]
    pub fn missing(&self) -> &[String] {
        &self.missing
    }

    #[must_use]
    pub fn invalid_present(&self) -> &[InvalidNodePresent] {
        &self.invalid_present
    }

    #[must_use]
    pub fn stale_exclusions(&self) -> &[&'static str] {
        &self.stale_exclusions
    }

    #[must_use]
    pub const fn files_parsed(&self) -> usize {
        self.files_parsed.get()
    }

    #[must_use]
    pub const fn files_with_errors(&self) -> usize {
        self.files_with_errors
    }

    #[must_use]
    pub const fn supertype_count(&self) -> usize {
        self.supertype_count
    }

    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "concrete node types: {}/{} exercised ({:.1}%); {} excluded; \
             {} file(s) parsed, {} with ERROR or MISSING nodes",
            self.exercised(),
            self.required,
            self.coverage_pct(),
            INVALID_BY_CONSTRUCTION.len() + NOT_YET_IN_CORPUS.len(),
            self.files_parsed,
            self.files_with_errors
        )
    }

    /// The operator-facing result: `Ok` is the clean summary, `Err` is what to
    /// do about it.
    ///
    /// ONE call, consumed by both the renderer and the gate, so the two cannot
    /// print different text for the same state. With `is_clean()` beside
    /// `summary()` each caller assembled its own failure text and they had
    /// already diverged: the gate said "add it to EXCLUDED with the reason"
    /// where the binary said "STALE EXCLUSION, delete it", and only one of the
    /// two applied the exclusion rules at all.
    pub fn outcome(&self) -> Result<String, String> {
        if self.missing.is_empty()
            && self.invalid_present.is_empty()
            && self.stale_exclusions.is_empty()
            && self.files_with_errors == 0
        {
            return Ok(self.summary());
        }

        let mut out = self.summary();
        if self.files_with_errors != 0 {
            out.push_str("\n\nParser recovery (ERROR or MISSING nodes) prevents a clean reference-corpus result; node presence alone is not clean parsing.");
        }
        if !self.missing.is_empty() {
            out.push_str(&format!(
                "\n\n{} concrete node type(s) are exercised by no reference file.\n\
                 Add a file that uses the construct, or, if it cannot appear in\n\
                 valid CHAT, add it to INVALID_BY_CONSTRUCTION with its code:",
                self.missing.len()
            ));
            for kind in &self.missing {
                out.push_str(&format!("\n  {kind}"));
            }
        }
        // The check that only exists because the exclusion KIND is data. A flat
        // string list can say "ignore this one" and nothing more.
        if !self.invalid_present.is_empty() {
            out.push_str(&format!(
                "\n\n{} node type(s) marked INVALID BY CONSTRUCTION appear in the\n\
                 reference corpus. This is not new coverage: the corpus has\n\
                 acquired content the validator rejects. Fix the file(s):",
                self.invalid_present.len()
            ));
            for found in &self.invalid_present {
                out.push_str(&format!("\n  {found}"));
            }
        }
        if !self.stale_exclusions.is_empty() {
            out.push_str(&format!(
                "\n\n{} exclusion(s) name a node type the corpus now exercises.\n\
                 Review support and validation policy before changing the corpus\n\
                 or exclusion. Node presence does not prove valid supported CHAT.\n\
                 Remove an exclusion only after its supported legal witness is verified:",
                self.stale_exclusions.len()
            ));
            for kind in &self.stale_exclusions {
                out.push_str(&format!("\n  {kind}"));
            }
        }
        Err(out)
    }
}

/// Load the node types, parse every corpus file, and compare.
///
/// # Errors
///
/// When `node-types.json` cannot be read or parsed, when the corpus holds no
/// `.cha` files (a coverage run over nothing reports 100%), or when any corpus
/// file cannot be read or parsed. The predecessor warned and continued on the
/// last of these, which silently shrinks the exercised set.
pub fn run(request: &Request) -> Result<Report, String> {
    let catalog = RequiredKinds::load(&request.node_types)?;
    let mut census = CorpusCensus::new()?;

    for entry in WalkDir::new(&request.corpus_dir) {
        let entry =
            entry.map_err(|err| format!("walking {}: {err}", request.corpus_dir.display()))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("cha") {
            if !entry.file_type().is_file() {
                return Err(format!(
                    "reference entry is not a regular file: {}",
                    path.display()
                ));
            }
            census.observe(&request.corpus_dir, path)?;
        }
    }

    census.finish(catalog, &request.corpus_dir)
}

/// Nonempty after excluding every kind outside the present coverage contract.
struct RequiredKinds {
    first: String,
    rest: BTreeSet<String>,
    supertype_count: usize,
}

impl RequiredKinds {
    fn load(path: &Path) -> Result<Self, String> {
        let json = std::fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let entries: Vec<NodeTypeEntry> = serde_json::from_str(&json)
            .map_err(|err| format!("failed to parse {}: {err}", path.display()))?;

        let excluded: BTreeSet<&str> = INVALID_BY_CONSTRUCTION
            .iter()
            .map(|syntax| syntax.kind())
            .chain(NOT_YET_IN_CORPUS.iter().copied())
            .collect();
        let mut supertype_count = 0;
        let mut required = BTreeSet::new();
        for entry in entries {
            if !entry.named {
                continue;
            }
            if !entry.subtypes.is_empty() {
                supertype_count += 1;
            } else if !excluded.contains(entry.type_name.as_str()) {
                required.insert(entry.type_name);
            }
        }
        let first = required.pop_first().ok_or_else(|| {
            format!(
                "no required concrete named node types in {} after exclusions",
                path.display()
            )
        })?;
        Ok(Self {
            first,
            rest: required,
            supertype_count,
        })
    }

    fn compare(self, observed: &BTreeSet<&str>) -> (NonZeroUsize, Vec<String>) {
        let total = NonZeroUsize::MIN.saturating_add(self.rest.len());
        let missing = std::iter::once(self.first)
            .chain(self.rest)
            .filter(|kind| !observed.contains(kind.as_str()))
            .collect();
        (total, missing)
    }
}

/// Native symbol identity and the parser share one language. Per-file evidence
/// is held only for forbidden kinds that actually occur.
struct CorpusCensus {
    parser: TSParser,
    language: tree_sitter::Language,
    forbidden: BTreeMap<TreeSitterKindId, ForbiddenSyntax>,
    exercised: BTreeSet<TreeSitterKindId>,
    invalid_files: BTreeMap<ForbiddenSyntax, InvalidNodePresent>,
    files: usize,
    recovered: usize,
}

impl CorpusCensus {
    fn new() -> Result<Self, String> {
        let language: tree_sitter::Language = LANGUAGE.into();
        let mut parser = TSParser::new();
        parser
            .set_language(&language)
            .map_err(|err| format!("failed to set tree-sitter language: {err}"))?;
        let forbidden = INVALID_BY_CONSTRUCTION
            .iter()
            .map(|&syntax| {
                let id = language.id_for_node_kind(syntax.kind(), true);
                if language.node_kind_for_id(id) != Some(syntax.kind()) {
                    return Err(format!(
                        "the native grammar does not expose {}",
                        syntax.kind()
                    ));
                }
                Ok((TreeSitterKindId(id), syntax))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            parser,
            language,
            forbidden,
            exercised: BTreeSet::new(),
            invalid_files: BTreeMap::new(),
            files: 0,
            recovered: 0,
        })
    }

    fn observe(&mut self, source_root: &Path, path: &Path) -> Result<(), String> {
        let source = std::fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let tree = self
            .parser
            .parse(&source, None)
            .ok_or_else(|| format!("tree-sitter returned no tree for {}", path.display()))?;
        let root = tree.root_node();
        self.files += 1;
        // The native summary includes ERROR and MISSING descendants.
        self.recovered += usize::from(root.has_error());

        let mut here = BTreeSet::new();
        observe_named_kinds(root, |kind| {
            self.exercised.insert(kind);
            if let Some(&syntax) = self.forbidden.get(&kind) {
                here.insert(syntax);
            }
        });
        if here.is_empty() {
            return Ok(());
        }
        let file = path.strip_prefix(source_root).map_err(|err| {
            format!(
                "{} is outside {}: {err}",
                path.display(),
                source_root.display()
            )
        })?;
        for syntax in here {
            match self.invalid_files.entry(syntax) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(InvalidNodePresent {
                        syntax,
                        first_file: file.to_owned(),
                        additional_files: Vec::new(),
                    });
                }
                std::collections::btree_map::Entry::Occupied(mut entry) => {
                    entry.get_mut().additional_files.push(file.to_owned());
                }
            }
        }
        Ok(())
    }

    fn finish(self, catalog: RequiredKinds, source_root: &Path) -> Result<Report, String> {
        let files_parsed = NonZeroUsize::new(self.files)
            .ok_or_else(|| format!("no .cha files under {}", source_root.display()))?;
        let names = self
            .exercised
            .into_iter()
            .map(|id| {
                self.language.node_kind_for_id(id.raw()).ok_or_else(|| {
                    format!(
                        "tree-sitter returned unknown exercised node-kind id {}",
                        id.raw()
                    )
                })
            })
            .collect::<Result<BTreeSet<_>, _>>()?;

        let supertype_count = catalog.supertype_count;
        let (required, missing) = catalog.compare(&names);
        Ok(Report {
            required,
            missing,
            invalid_present: self.invalid_files.into_values().collect(),
            stale_exclusions: NOT_YET_IN_CORPUS
                .iter()
                .copied()
                .filter(|kind| names.contains(kind))
                .collect(),
            files_parsed,
            files_with_errors: self.recovered,
            supertype_count,
        })
    }
}

/// A node-kind ID proven to come from Tree-sitter's current parse language.
///
/// Keeping this distinct from byte offsets, field IDs, and ordinary counts
/// prevents the primitive `u16` from crossing the collection boundary with an
/// ambiguous meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TreeSitterKindId(u16);

impl TreeSitterKindId {
    const fn raw(self) -> u16 {
        self.0
    }
}

impl From<tree_sitter::Node<'_>> for TreeSitterKindId {
    fn from(node: tree_sitter::Node<'_>) -> Self {
        Self(node.kind_id())
    }
}

/// Walk once with one native cursor. Only named kinds enter the inventory.
fn observe_named_kinds(root: tree_sitter::Node<'_>, mut observe: impl FnMut(TreeSitterKindId)) {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.is_named() {
            observe(TreeSitterKindId::from(node));
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::INVALID_BY_CONSTRUCTION;
    use crate::repo_paths::RepoRoot;
    use talkbank_spec_vocabulary::SpecErrorCode;

    // Test concurrency tools-node-coverage-isolation: the invocation only reads immutable registry inputs.

    // Test state tools-node-coverage-state: reads the actual immutable checkout registry.

    /// SURVIVES: a roundtrip between two separate owners. The table names codes
    /// as strings and the registry owns which codes exist; no type of this
    /// crate's spans both, because `generators` is what GENERATES `ErrorCode`
    /// and so cannot depend on it.
    ///
    /// Nothing checked this before. The code is read only when an
    /// invalid-by-construction node turns up in the reference corpus, so a code
    /// naming nothing would have stayed silent until the one run that had a
    /// real corpus defect to report, and then named nothing in the report.
    /// Guards: each forbidden syntax names a real current registered code
    /// Kind: contract
    /// Not a type: ForbiddenSyntax is closed and derives diagnostic identity; static exclusion sets
    ///   are const-checked as disjoint, while Report retains the completed corpus observations. The
    ///   independent loaded registry can change despite closed syntax variants.
    /// State: [tools-node-coverage-state]
    /// Concurrency: [tools-node-coverage-isolation]
    #[test]
    fn every_invalid_by_construction_code_is_registered() -> Result<(), String> {
        let root = RepoRoot::resolve(None).map_err(|why| why.to_string())?;
        let registry = root.code_registry().map_err(|why| why.to_string())?;
        for syntax in INVALID_BY_CONSTRUCTION {
            let kind = syntax.kind();
            let code = syntax.code();
            let parsed = SpecErrorCode::parse(code)
                .ok_or_else(|| format!("{kind}: `{code}` is not a well-formed code token"))?;
            registry
                .resolve(&parsed)
                .map_err(|why| format!("{kind}: {why}"))?;
        }
        Ok(())
    }
}
