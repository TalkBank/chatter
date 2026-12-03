//! `ca_census`: a per-mark attestation census for Conversation Analysis notation.
//!
//! CA is the one region of CHAT that chatter has never specified. The rules it
//! does have were each added because something broke, so what exists is a
//! record of what the grammar happened to accept rather than a statement of
//! what the notation MEANS. Writing that specification needs an inventory
//! first: for every CA mark, where does it actually occur, and how regular is
//! that usage?
//!
//! This tool answers exactly that, from the typed CHAT AST. For each mark it
//! records, per occurrence:
//!
//! - the ROLE it was parsed into (top-level separator, top-level overlap
//!   point, word-interior element, word-interior paired delimiter),
//! - its SLOT (first, medial, last, or sole item of its container),
//! - its GLUE (whether non-whitespace source bytes abut it on each side),
//! - the KIND of its stream neighbours,
//! - whether the file declares `@Options: CA`,
//! - which corpus the file belongs to.
//!
//! The aggregate reports each mark's share of occurrences in the most
//! common (slot, glue) shape among the selected transcripts.
//!
//! Adjacency is read from the source bytes immediately outside each mark's own
//! span. That is whitespace detection at a known byte offset, the same question
//! the validator's span-adjacency rules ask; all CHAT MEANING here comes from
//! the typed AST, never from scanning text.
//!
//! Usage:
//!   cargo run --release -p spec-runtime-tools --bin ca_census -- \
//!     --file-list /path/to/candidates.txt \
//!     --data-root /path/to/corpora \
//!     --out /path/to/ca-census.json
//!
//! The file list defines the population. Files without marks affect the
//! file totals but contribute no mark occurrences.

use anyhow::{Context, Result};
use clap::Parser as ClapParser;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use talkbank_model::alignment::helpers::{ContentItem, walk_content};
use talkbank_model::model::{
    ChatOptionFlag, Header, KnownChatOptionFlag, OverlapPointKind, Separator, Word, WordContent,
};
use talkbank_model::{CompletedDiagnostics, InternalFailure, Location};
use talkbank_parser::{ParseProduct, TreeSitterParser};

#[derive(ClapParser)]
#[command(name = "ca_census")]
#[command(about = "Per-mark attestation census for CA notation, from the typed CHAT AST")]
struct Args {
    /// Newline-separated candidate `.cha` paths.
    #[arg(long)]
    file_list: PathBuf,

    /// Corpus root; the first path component below it labels the corpus.
    #[arg(long)]
    data_root: PathBuf,

    /// Where the JSON census is written.
    #[arg(long)]
    out: PathBuf,

    /// Stop after this many files (for smoke runs).
    #[arg(long)]
    limit: Option<usize>,
}

/// Which grammatical position the parser assigned the mark to.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    /// A `Separator` item in the main-tier content stream.
    TopLevelSeparator,
    /// An `OverlapPoint` item in the main-tier content stream.
    TopLevelOverlapPoint,
    /// A single-position CA element inside a word (`↑`, `∙`).
    WordElement,
    /// One half of a paired CA span delimiter inside a word (`°`, `☺`).
    WordDelimiter,
}

impl Role {
    /// Stable label for the JSON key and the stdout summary.
    fn label(self) -> &'static str {
        match self {
            Role::TopLevelSeparator => "top_level_separator",
            Role::TopLevelOverlapPoint => "top_level_overlap_point",
            Role::WordElement => "word_element",
            Role::WordDelimiter => "word_delimiter",
        }
    }
}

/// Where the mark sat among its container's items.
#[derive(Clone, Copy)]
enum Slot {
    /// The container held nothing else.
    Only,
    First,
    Medial,
    Last,
}

impl Slot {
    /// Derive the slot from an index and a container length.
    fn of(index: usize, len: usize) -> Self {
        match (index, len) {
            (_, 0 | 1) => Slot::Only,
            (0, _) => Slot::First,
            (i, l) if i + 1 == l => Slot::Last,
            _ => Slot::Medial,
        }
    }

    fn with_neighbours(left: Option<&str>, right: Option<&str>) -> Self {
        match (left, right) {
            (None, None) => Self::Only,
            (None, Some(_)) => Self::First,
            (Some(_), None) => Self::Last,
            (Some(_), Some(_)) => Self::Medial,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Slot::Only => "only",
            Slot::First => "first",
            Slot::Medial => "medial",
            Slot::Last => "last",
        }
    }
}

/// Whether non-whitespace source bytes abut the mark on each side.
#[derive(Clone, Copy)]
enum Glue {
    /// Whitespace or a line boundary on both sides: the canonical shape.
    Free,
    LeftGlued,
    RightGlued,
    BothGlued,
    /// The model carried no source location for the mark.
    Unknown,
}

impl Glue {
    fn label(self) -> &'static str {
        match self {
            Glue::Free => "free",
            Glue::LeftGlued => "left_glued",
            Glue::RightGlued => "right_glued",
            Glue::BothGlued => "both_glued",
            Glue::Unknown => "unknown",
        }
    }
}

/// One mark's accumulated evidence.
#[derive(Serialize)]
struct MarkStats {
    role: &'static str,
    symbol: &'static str,
    total: u64,
    /// Occurrences in files that declare `@Options: CA`, and those that do not.
    ca_declared: u64,
    ca_undeclared: u64,
    files: u64,
    corpora: BTreeMap<String, u64>,
    slot: BTreeMap<String, u64>,
    glue: BTreeMap<String, u64>,
    /// Kind of the stream neighbour when glued on that side.
    glued_left_neighbour: BTreeMap<String, u64>,
    glued_right_neighbour: BTreeMap<String, u64>,
    /// Share of occurrences in the single most common `slot|glue` shape, and
    /// the shape itself. This is the regularity measure.
    dominant_shape: String,
    dominant_share: f64,
    /// Every distinct `slot|glue` shape with its count, most common first is
    /// not guaranteed by the map; read `dominant_shape` for the headline.
    shapes: BTreeMap<String, u64>,
    #[serde(skip)]
    last_file: Option<usize>,
}

impl MarkStats {
    fn new(role: Role, symbol: &'static str) -> Self {
        Self {
            role: role.label(),
            symbol,
            total: 0,
            ca_declared: 0,
            ca_undeclared: 0,
            files: 0,
            corpora: BTreeMap::new(),
            slot: BTreeMap::new(),
            glue: BTreeMap::new(),
            glued_left_neighbour: BTreeMap::new(),
            glued_right_neighbour: BTreeMap::new(),
            dominant_shape: String::new(),
            dominant_share: 0.0,
            shapes: BTreeMap::new(),
            last_file: None,
        }
    }

    /// Fold one occurrence in.
    #[allow(clippy::too_many_arguments)]
    fn observe(
        &mut self,
        slot: Slot,
        glue: Glue,
        left: Option<&'static str>,
        right: Option<&'static str>,
        file: &FileFacts,
    ) {
        self.total += 1;
        match file.declaration {
            CaDeclaration::Declared => self.ca_declared += 1,
            CaDeclaration::Undeclared => self.ca_undeclared += 1,
        }
        // The driver finishes this file before starting the next one.
        // Adjacent observations for this mark share one ordinal.
        if self.last_file != Some(file.id) {
            self.files += 1;
            self.last_file = Some(file.id);
        }
        *self.corpora.entry(file.corpus.clone()).or_default() += 1;
        *self.slot.entry(slot.label().to_owned()).or_default() += 1;
        *self.glue.entry(glue.label().to_owned()).or_default() += 1;
        *self
            .shapes
            .entry(format!("{}|{}", slot.label(), glue.label()))
            .or_default() += 1;
        if matches!(glue, Glue::LeftGlued | Glue::BothGlued)
            && let Some(kind) = left
        {
            *self
                .glued_left_neighbour
                .entry(kind.to_owned())
                .or_default() += 1;
        }
        if matches!(glue, Glue::RightGlued | Glue::BothGlued)
            && let Some(kind) = right
        {
            *self
                .glued_right_neighbour
                .entry(kind.to_owned())
                .or_default() += 1;
        }
    }

    /// Compute the derived fields once accumulation is done.
    fn finish(&mut self) {
        if let Some((shape, count)) = self.shapes.iter().max_by_key(|(_, count)| **count) {
            self.dominant_shape = shape.clone();
            self.dominant_share = if self.total == 0 {
                0.0
            } else {
                *count as f64 / self.total as f64
            };
        }
    }
}

/// Retain the exact input from which these model locations were obtained.
/// The census reads the parse, recovered or not, through its read-only form.
struct SourceModel<'a> {
    file: talkbank_model::LenientChatFile,
    source: &'a str,
}

impl<'a> SourceModel<'a> {
    fn parse(parser: &TreeSitterParser, source: &'a str) -> Result<Option<Self>, InternalFailure> {
        match parser.parse_chat_file(source) {
            ParseProduct::Built { file, diagnostics } => {
                CompletedDiagnostics::admit(diagnostics)?;
                Ok(Some(Self { file, source }))
            }
            ParseProduct::Unbuildable { diagnostics } => {
                CompletedDiagnostics::admit(diagnostics)?;
                Ok(None)
            }
        }
    }
}

/// Per-file facts every occurrence is tagged with.
struct FileFacts {
    id: usize,
    corpus: String,
    declaration: CaDeclaration,
}

#[derive(Clone, Copy)]
enum CaDeclaration {
    Declared,
    Undeclared,
}

impl CaDeclaration {
    fn from_file(file: &talkbank_model::LenientChatFile) -> Self {
        let declares_ca = file.headers().any(|header| {
            let Header::Options { options } = header else {
                return false;
            };
            options
                .iter()
                .any(|flag| matches!(flag, ChatOptionFlag::Known(KnownChatOptionFlag::Ca)))
        });
        if declares_ca {
            Self::Declared
        } else {
            Self::Undeclared
        }
    }
}

#[derive(Default)]
struct CensusMarks {
    next_file_id: usize,
    marks: BTreeMap<String, MarkStats>,
}

impl CensusMarks {
    /// A live file holds the only writable access to the marks, so two
    /// files cannot interleave their observations. File ordinals are minted here.
    fn start_file<'a>(&'a mut self, model: &'a SourceModel<'a>, corpus: String) -> FileCensus<'a> {
        let id = self.next_file_id;
        self.next_file_id += 1;
        FileCensus {
            model,
            facts: FileFacts {
                id,
                corpus,
                declaration: CaDeclaration::from_file(&model.file),
            },
            marks: &mut self.marks,
            presence: MarkPresence::Absent,
        }
    }

    fn finish(mut self) -> BTreeMap<String, MarkStats> {
        for stats in self.marks.values_mut() {
            stats.finish();
        }
        self.marks
    }
}

/// The whole census.
#[derive(Serialize)]
struct CaCensus {
    files_listed: usize,
    files_parsed: usize,
    files_unparsable: usize,
    files_with_marks: usize,
    /// Files carrying a CA mark but NOT declaring `@Options: CA`.
    files_with_marks_without_ca_option: usize,
    marks: BTreeMap<String, MarkStats>,
}

/// Stable name and symbol for a top-level separator variant.
///
/// Written out rather than derived, so the compiler forces a decision when a
/// variant is added: a census that silently skipped a new mark would be worse
/// than one that fails to build.
fn separator_identity(separator: &Separator) -> (&'static str, &'static str) {
    match separator {
        Separator::Comma { .. } => ("comma", ","),
        Separator::Semicolon { .. } => ("semicolon", ";"),
        Separator::Colon { .. } => ("colon", ":"),
        Separator::Tag { .. } => ("tag", "\u{201E}"),
        Separator::Vocative { .. } => ("vocative", "\u{2021}"),
        Separator::CaContinuation { .. } => ("ca_continuation", "[^c]"),
        Separator::UnmarkedEnding { .. } => ("unmarked_ending", "\u{221E}"),
        Separator::Uptake { .. } => ("uptake", "\u{2261}"),
        Separator::CaNoBreak { .. } => ("ca_no_break", "\u{2248}"),
        Separator::CaTechnicalBreak { .. } => ("ca_technical_break", "\u{224B}"),
        Separator::RisingToHigh { .. } => ("rising_to_high", "\u{21D7}"),
        Separator::RisingToMid { .. } => ("rising_to_mid", "\u{2197}"),
        Separator::Level { .. } => ("level", "\u{2192}"),
        Separator::FallingToMid { .. } => ("falling_to_mid", "\u{2198}"),
        Separator::FallingToLow { .. } => ("falling_to_low", "\u{21D8}"),
    }
}

/// Stable name and symbol for an overlap marker.
fn overlap_identity(kind: OverlapPointKind) -> (&'static str, &'static str) {
    match kind {
        OverlapPointKind::TopOverlapBegin => ("top_overlap_begin", "\u{2308}"),
        OverlapPointKind::TopOverlapEnd => ("top_overlap_end", "\u{2309}"),
        OverlapPointKind::BottomOverlapBegin => ("bottom_overlap_begin", "\u{230A}"),
        OverlapPointKind::BottomOverlapEnd => ("bottom_overlap_end", "\u{230B}"),
    }
}

/// Whether the byte at `offset` in `source` is CHAT whitespace or absent.
///
/// Absent counts as free: a mark at a line edge has no glued neighbour.
fn is_boundary(source: &str, offset: Option<usize>) -> bool {
    match offset {
        None => true,
        Some(offset) => match source.as_bytes().get(offset) {
            None => true,
            Some(byte) => byte.is_ascii_whitespace(),
        },
    }
}

/// Classify a mark's glue from the source bytes immediately outside its span.
fn glue_of(source: &str, location: talkbank_model::Location) -> Glue {
    let Some(span) = location.span() else {
        return Glue::Unknown;
    };
    let start = span.start();
    let end = span.end();
    let left_free = is_boundary(source, start.checked_sub(1));
    let right_free = is_boundary(source, Some(end));
    match (left_free, right_free) {
        (true, true) => Glue::Free,
        (false, true) => Glue::LeftGlued,
        (true, false) => Glue::RightGlued,
        (false, false) => Glue::BothGlued,
    }
}

/// Evidence emitted by one typed occurrence.
struct CensusMark {
    key: String,
    role: Role,
    symbol: &'static str,
    location: Location,
}

struct StreamItem {
    kind: &'static str,
    mark: Option<CensusMark>,
}

impl StreamItem {
    const fn plain(kind: &'static str) -> Self {
        Self { kind, mark: None }
    }

    fn marked(kind: &'static str, mark: CensusMark) -> Self {
        Self {
            kind,
            mark: Some(mark),
        }
    }
}

/// An item needs its right neighbour before it can be recorded. The walk
/// retains at most one pending item and a name for the item to its left.
struct PendingItem {
    item: StreamItem,
    left: Option<&'static str>,
}

enum MarkPresence {
    Absent,
    Present,
}

struct FileCensus<'a> {
    model: &'a SourceModel<'a>,
    facts: FileFacts,
    marks: &'a mut BTreeMap<String, MarkStats>,
    presence: MarkPresence,
}

impl FileCensus<'_> {
    fn collect(mut self) -> (MarkPresence, CaDeclaration) {
        let model = self.model;
        for utterance in model.file.utterances() {
            let mut pending: Option<PendingItem> = None;
            walk_content(
                utterance.main.content.content.as_slice(),
                None,
                &mut |item| {
                    let current = self.observe_item(item);
                    let left = pending.take().map(|previous| {
                        let kind = previous.item.kind;
                        self.flush(previous, Some(current.kind));
                        kind
                    });
                    pending = Some(PendingItem {
                        item: current,
                        left,
                    });
                },
            );
            if let Some(last) = pending {
                self.flush(last, None);
            }
        }
        (self.presence, self.facts.declaration)
    }

    fn flush(&mut self, pending: PendingItem, right: Option<&'static str>) {
        if let Some(mark) = pending.item.mark {
            self.observe(
                mark,
                Slot::with_neighbours(pending.left, right),
                pending.left,
                right,
            );
        }
    }

    fn observe(
        &mut self,
        mark: CensusMark,
        slot: Slot,
        left: Option<&'static str>,
        right: Option<&'static str>,
    ) {
        self.presence = MarkPresence::Present;
        self.marks
            .entry(mark.key)
            .or_insert_with(|| MarkStats::new(mark.role, mark.symbol))
            .observe(
                slot,
                glue_of(self.model.source, mark.location),
                left,
                right,
                &self.facts,
            );
    }

    fn observe_item(&mut self, item: ContentItem<'_>) -> StreamItem {
        match item {
            ContentItem::Word(word) => {
                self.observe_word(word);
                StreamItem::plain("word")
            }
            ContentItem::Separator(separator) => {
                let (name, symbol) = separator_identity(separator);
                StreamItem::marked(
                    "separator",
                    CensusMark {
                        key: format!("separator:{name}"),
                        role: Role::TopLevelSeparator,
                        symbol,
                        location: separator.location(),
                    },
                )
            }
            ContentItem::OverlapPoint(point) => {
                let (name, symbol) = overlap_identity(point.kind);
                StreamItem::marked(
                    "overlap_point",
                    CensusMark {
                        key: format!("overlap:{name}"),
                        role: Role::TopLevelOverlapPoint,
                        symbol,
                        location: point.location,
                    },
                )
            }
            ContentItem::ReplacedWord(_) => StreamItem::plain("replaced_word"),
            ContentItem::Event(_) => StreamItem::plain("event"),
            ContentItem::Pause(_) => StreamItem::plain("pause"),
            ContentItem::Action(_) => StreamItem::plain("action"),
            ContentItem::OtherSpokenEvent(_) => StreamItem::plain("other_spoken_event"),
            ContentItem::Freecode(_) => StreamItem::plain("freecode"),
            ContentItem::OrphanAnnotation(_) => StreamItem::plain("orphan_annotation"),
            ContentItem::Unreadable(_) => StreamItem::plain("unreadable"),
            ContentItem::InternalBullet(_) => StreamItem::plain("internal_bullet"),
            ContentItem::LongFeatureBegin(_) => StreamItem::plain("long_feature_begin"),
            ContentItem::LongFeatureEnd(_) => StreamItem::plain("long_feature_end"),
            ContentItem::UnderlineBegin(_) => StreamItem::plain("underline_begin"),
            ContentItem::UnderlineEnd(_) => StreamItem::plain("underline_end"),
            ContentItem::NonvocalBegin(_) => StreamItem::plain("nonvocal_begin"),
            ContentItem::NonvocalEnd(_) => StreamItem::plain("nonvocal_end"),
            ContentItem::NonvocalSimple(_) => StreamItem::plain("nonvocal_simple"),
        }
    }

    fn observe_word(&mut self, word: &Word) {
        let contents = word.content();
        for (index, content) in contents.iter().enumerate() {
            let mark = match content {
                WordContent::CAElement(element) => CensusMark {
                    key: format!("element:{:?}", element.element_type),
                    role: Role::WordElement,
                    symbol: element.element_type.to_symbol(),
                    location: element.location,
                },
                WordContent::CADelimiter(delimiter) => CensusMark {
                    key: format!("delimiter:{:?}", delimiter.delimiter_type),
                    role: Role::WordDelimiter,
                    symbol: delimiter.delimiter_type.to_symbol(),
                    location: delimiter.location,
                },
                WordContent::Text(_)
                | WordContent::Phonetic(_)
                | WordContent::Shortening(_)
                | WordContent::OverlapPoint(_)
                | WordContent::StressMarker(_)
                | WordContent::Lengthening(_)
                | WordContent::SyllablePause(_)
                | WordContent::UnderlineBegin(_)
                | WordContent::UnderlineEnd(_)
                | WordContent::CompoundMarker(_)
                | WordContent::CliticBoundary(_)
                | WordContent::LinkageMarker(_) => continue,
            };
            self.observe(mark, Slot::of(index, contents.len()), None, None);
        }
    }
}

/// The corpus label for a path: the first component below `data_root`.
fn corpus_of(path: &Path, data_root: &Path) -> String {
    path.strip_prefix(data_root)
        .ok()
        .and_then(|rest| rest.components().next())
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn main() -> Result<()> {
    let args = Args::parse();
    let list = std::fs::read_to_string(&args.file_list)
        .with_context(|| format!("reading file list {}", args.file_list.display()))?;
    let paths = list
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(Path::new)
        .take(args.limit.unwrap_or(usize::MAX));

    let parser = TreeSitterParser::new().map_err(|error| anyhow::anyhow!("{error}"))?;
    let mut marks = CensusMarks::default();
    let mut files_parsed = 0usize;
    let mut files_unparsable = 0usize;
    let mut files_with_marks = 0usize;
    let mut files_with_marks_without_ca_option = 0usize;

    let mut files_listed = 0;
    for path in paths {
        files_listed += 1;
        let Ok(source) = std::fs::read_to_string(path) else {
            files_unparsable += 1;
            continue;
        };
        // The census records marks from any built model, including one with
        // document recovery findings. A producer failure cannot give a census.
        let Some(model) = SourceModel::parse(&parser, &source)
            .with_context(|| format!("collecting CA marks from {}", path.display()))?
        else {
            files_unparsable += 1;
            continue;
        };
        files_parsed += 1;
        if files_parsed.is_multiple_of(500) {
            eprintln!("  {files_parsed} files parsed...");
        }
        let (presence, declaration) = marks
            .start_file(&model, corpus_of(path, &args.data_root))
            .collect();
        if let MarkPresence::Present = presence {
            files_with_marks += 1;
            if let CaDeclaration::Undeclared = declaration {
                files_with_marks_without_ca_option += 1;
            }
        }
    }

    let census = CaCensus {
        files_listed,
        files_parsed,
        files_unparsable,
        files_with_marks,
        files_with_marks_without_ca_option,
        marks: marks.finish(),
    };

    let json = serde_json::to_string_pretty(&census)?;
    std::fs::write(&args.out, json)
        .with_context(|| format!("writing census to {}", args.out.display()))?;

    println!(
        "files: {} listed, {} parsed, {} unparsable, {} carry a CA mark ({} of those do NOT declare @Options: CA)",
        census.files_listed,
        census.files_parsed,
        census.files_unparsable,
        census.files_with_marks,
        census.files_with_marks_without_ca_option
    );
    println!();
    println!(
        "{:<38} {:>10} {:>8} {:>26} {:>7}",
        "mark", "total", "files", "dominant shape", "share"
    );
    let mut rows: Vec<(&String, &MarkStats)> = census.marks.iter().collect();
    // Descending by total, so the key is reversed rather than the comparison.
    rows.sort_by_key(|row| std::cmp::Reverse(row.1.total));
    for (key, stats) in rows {
        println!(
            "{:<38} {:>10} {:>8} {:>26} {:>6.1}%",
            format!("{key} {}", stats.symbol),
            stats.total,
            stats.files,
            stats.dominant_shape,
            stats.dominant_share * 100.0
        );
    }
    println!();
    println!("full census written to {}", args.out.display());
    Ok(())
}
