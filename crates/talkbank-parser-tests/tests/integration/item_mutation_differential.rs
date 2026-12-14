//! The item-level differential: one item edit per mutant, both parsers asked.
//!
//! It takes each authored valid main tier in `corpus/reference`, performs
//! exactly one item edit (delete, duplicate, or move to another item
//! boundary) on an annotation, a replacement, the terminator, a postcode or a
//! group bracket, and asks both parsers whether the result is still valid.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::ops::Range;

use strum::VariantArray;
use talkbank_parser::generated_views::{
    AsRawNode, BaseAnnotationChoice, GreaterThanNode, LessThanNode, MainTierNode, ParsedSource,
    PostcodeNode, ReplacementNode, TerminatorChoice,
};

use crate::two_parsers::{TwoParsers, Verdict};

/// What one mutated item is, taken from the generated view's own type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, VariantArray)]
enum ItemRole {
    /// A scoped annotation after its host.
    Annotation,
    /// A `[: ...]` replacement.
    Replacement,
    /// The tier's terminator.
    Terminator,
    /// One tier-level postcode.
    Postcode,
    /// A group's opening `<`.
    GroupOpen,
    /// A group's closing `>`.
    GroupClose,
}

impl ItemRole {
    fn label(self) -> &'static str {
        match self {
            Self::Annotation => "annotation",
            Self::Replacement => "replacement",
            Self::Terminator => "terminator",
            Self::Postcode => "postcode",
            Self::GroupOpen => "group-open",
            Self::GroupClose => "group-close",
        }
    }
}

/// One classified item of a main tier: its role, from its generated kind, and
/// its exact source span.
#[derive(Clone)]
struct Item {
    role: ItemRole,
    span: Range<usize>,
}

/// The one item edit a mutant applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ItemEdit {
    Delete,
    Duplicate,
    /// Move the item to the boundary numbered `to` (see [`TierItems`]).
    MoveTo(usize),
}

/// The kind of an [`ItemEdit`], without its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum EditKind {
    Delete,
    Duplicate,
    Move,
}

impl ItemEdit {
    const fn kind(self) -> EditKind {
        match self {
            Self::Delete => EditKind::Delete,
            Self::Duplicate => EditKind::Duplicate,
            Self::MoveTo(_) => EditKind::Move,
        }
    }

    fn label(self) -> String {
        match self {
            Self::Delete => "delete".to_string(),
            Self::Duplicate => "duplicate".to_string(),
            Self::MoveTo(to) => format!("move-to-{to}"),
        }
    }
}

/// One main tier's mutable items and the boundaries between them, all in one
/// file's byte coordinates.
#[derive(Clone)]
struct TierItems {
    items: Vec<Item>,
    /// Sorted, deduplicated start offsets of every item, then the end of the
    /// last one: boundary `k` is at `boundaries[k]`.
    boundaries: Vec<usize>,
}

impl TierItems {
    /// The items of `parsed` that lie inside a main tier, grouped per tier.
    fn of(parsed: &ParsedSource<'_>) -> Result<Vec<Self>, Box<dyn std::error::Error>> {
        let root = parsed.root()?;
        let mut tiers: Vec<Range<usize>> = Vec::new();
        let mut items: Vec<Item> = Vec::new();
        for region in root.descendants() {
            let region = region?;
            let span = region.raw_node().byte_range();
            if region.typed::<MainTierNode>().is_some() {
                tiers.push(span);
                continue;
            }
            let Some(role) = classify(region) else {
                continue;
            };
            // Items of dependent tiers and headers are not this test's.
            if tiers
                .iter()
                .any(|tier| tier.start <= span.start && span.end <= tier.end)
            {
                items.push(Item { role, span });
            }
        }
        let mut grouped = Vec::new();
        for tier in tiers {
            let mut of_tier: Vec<Item> = items
                .iter()
                .filter(|item| tier.start <= item.span.start && item.span.end <= tier.end)
                .cloned()
                .collect();
            if of_tier.len() < 2 {
                continue;
            }
            of_tier.sort_by_key(|item| item.span.start);
            let mut boundaries: Vec<usize> = of_tier.iter().map(|item| item.span.start).collect();
            if let Some(last) = of_tier.last() {
                boundaries.push(last.span.end);
            }
            boundaries.sort_unstable();
            boundaries.dedup();
            grouped.push(Self {
                items: of_tier,
                boundaries,
            });
        }
        Ok(grouped)
    }

    /// Every mutant of this tier: one edit of one item.
    fn mutants<'text>(
        &self,
        text: &'text str,
    ) -> impl Iterator<Item = (ItemRole, ItemEdit, String)> + 'text {
        let items = self.items.clone();
        let boundaries = self.boundaries.clone();
        items.into_iter().flat_map(move |item| {
            let mut edits = vec![ItemEdit::Delete, ItemEdit::Duplicate];
            for (index, boundary) in boundaries.iter().copied().enumerate() {
                // A move onto the item's own start, or to the next boundary
                // with nothing but spaces between, rebuilds the seed: it is
                // not a mutant, and would count a no-op as a both-accept.
                let between = if boundary > item.span.start {
                    &text[item.span.end.min(boundary)..boundary]
                } else {
                    &text[boundary..item.span.start]
                };
                if !between.trim().is_empty() {
                    edits.push(ItemEdit::MoveTo(index));
                }
            }
            let span = item.span.clone();
            let role = item.role;
            let boundaries = boundaries.clone();
            edits
                .into_iter()
                .map(move |edit| (role, edit, apply(text, &span, edit, &boundaries)))
        })
    }
}

/// Classify one source region by the generated type it is, never by its text.
fn classify(region: talkbank_parser::generated_views::SourceSlice<'_, '_>) -> Option<ItemRole> {
    if region.typed::<BaseAnnotationChoice>().is_some() {
        Some(ItemRole::Annotation)
    } else if region.typed::<ReplacementNode>().is_some() {
        Some(ItemRole::Replacement)
    } else if region.typed::<TerminatorChoice>().is_some() {
        Some(ItemRole::Terminator)
    } else if region.typed::<PostcodeNode>().is_some() {
        Some(ItemRole::Postcode)
    } else if region.typed::<LessThanNode>().is_some() {
        Some(ItemRole::GroupOpen)
    } else if region.typed::<GreaterThanNode>().is_some() {
        Some(ItemRole::GroupClose)
    } else {
        None
    }
}

/// The file text with one item edit applied.
fn apply(text: &str, span: &Range<usize>, edit: ItemEdit, boundaries: &[usize]) -> String {
    let item = &text[span.clone()];
    match edit {
        ItemEdit::Delete => {
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..span.start]);
            out.push_str(&text[span.end..]);
            out
        }
        ItemEdit::Duplicate => {
            let mut out = String::with_capacity(text.len() + item.len());
            out.push_str(&text[..span.end]);
            insert_separated(&mut out, item);
            out.push_str(&text[span.end..]);
            out
        }
        ItemEdit::MoveTo(to) => {
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..span.start]);
            out.push_str(&text[span.end..]);
            let at = boundaries[to];
            // The insertion point in the text without the item.
            let at = if at > span.start { at - item.len() } else { at };
            let (before, after) = out.split_at(at);
            let mut moved = String::with_capacity(out.len() + item.len() + 2);
            moved.push_str(before);
            insert_separated(&mut moved, item);
            moved.push_str(after);
            moved
        }
    }
}

/// Append `item`, keeping at least one space between it and its neighbours so
/// the mutant tests attachment, not spacing (whitespace is never a topic).
fn insert_separated(out: &mut String, item: &str) {
    if !out.ends_with(char::is_whitespace) && !item.starts_with(char::is_whitespace) {
        out.push(' ');
    }
    out.push_str(item);
    if !item.ends_with(char::is_whitespace) {
        out.push(' ');
    }
}

/// The run's counts, one named field per verdict, and the roles mutated.
#[derive(Debug, Default)]
struct Tally {
    seeds_refused: usize,
    both_accept: usize,
    both_flag: usize,
    main_accepts_re2c_flags: usize,
    re2c_accepts_main_flags: usize,
    roles_mutated: BTreeSet<ItemRole>,
    /// Mutants both parsers accept, by role and edit kind: the one place a
    /// false acceptance the two parsers share could hide, which this
    /// differential cannot see, so it is printed for reading.
    both_accept_by_edit: BTreeMap<(ItemRole, EditKind), usize>,
}

impl Tally {
    fn record(&mut self, role: ItemRole, edit: ItemEdit, verdict: Verdict) {
        self.roles_mutated.insert(role);
        if verdict == Verdict::BothAccept {
            *self
                .both_accept_by_edit
                .entry((role, edit.kind()))
                .or_default() += 1;
        }
        let count = match verdict {
            Verdict::BothAccept => &mut self.both_accept,
            Verdict::BothFlag => &mut self.both_flag,
            Verdict::MainAcceptsRe2cFlags => &mut self.main_accepts_re2c_flags,
            Verdict::Re2cAcceptsMainFlags => &mut self.re2c_accepts_main_flags,
        };
        *count += 1;
    }
}

/// One mutant both parsers judged differently, for the report.
struct Divergence {
    file: String,
    role: ItemRole,
    edit: ItemEdit,
    /// Which way the two disagreed (never an agreeing verdict).
    verdict: Verdict,
    tier: String,
}

/// Run the differential over every `.cha` under `dir`.
fn run(dir: &std::path::Path) -> Tally {
    let parsers = TwoParsers::new();
    let mut files: Vec<_> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("cha"))
        })
        .map(|entry| entry.into_path())
        .collect();
    files.sort();
    let mut tally = Tally::default();
    let mut divergences: Vec<Divergence> = Vec::new();
    let (mut tiers, mut items) = (0_usize, 0_usize);
    for path in files {
        let text = std::fs::read_to_string(&path).expect("a readable reference file");
        // A seed must be clean in both backends, or its fault cannot be
        // attributed to the edit.
        if parsers.verdict(&text) != Verdict::BothAccept {
            tally.seeds_refused += 1;
            continue;
        }
        let parsed = parsers
            .tree_sitter
            .parse_source(&text)
            .expect("the seed parsed with the linked grammar");
        for tier in TierItems::of(&parsed).expect("the seed's tree is readable") {
            tiers += 1;
            items += tier.items.len();
            for (role, edit, mutant) in tier.mutants(&text) {
                let verdict = parsers.verdict(&mutant);
                tally.record(role, edit, verdict);
                if let Verdict::MainAcceptsRe2cFlags | Verdict::Re2cAcceptsMainFlags = verdict {
                    divergences.push(Divergence {
                        file: path
                            .strip_prefix(dir)
                            .unwrap_or(&path)
                            .display()
                            .to_string(),
                        role,
                        edit,
                        verdict,
                        tier: text[..tier.boundaries[0]].rfind('\n').map_or_else(
                            || text[..tier.boundaries[0]].to_string(),
                            |newline| text[newline + 1..tier.boundaries[0]].to_string(),
                        ),
                    });
                }
            }
        }
    }
    let mut by_role: BTreeMap<(Verdict, ItemRole, ItemEdit), usize> = BTreeMap::new();
    for divergence in &divergences {
        *by_role
            .entry((divergence.verdict, divergence.role, divergence.edit))
            .or_default() += 1;
    }
    let mut report = String::new();
    let _ = writeln!(report, "tiers: {tiers}, items: {items}");
    let _ = writeln!(report, "tally: {tally:?}");
    let _ = writeln!(report, "direction\trole\tedit\tcount");
    for ((verdict, role, edit), count) in by_role {
        let _ = writeln!(
            report,
            "{}\t{}\t{}\t{count}",
            verdict.label(),
            role.label(),
            edit.label()
        );
    }
    let _ = writeln!(report, "file\trole\tedit\ttier");
    for divergence in divergences.iter().take(40) {
        let _ = writeln!(
            report,
            "{}\t{}\t{}\t{:?}",
            divergence.file,
            divergence.role.label(),
            divergence.edit.label(),
            divergence.tier
        );
    }
    println!("{report}");
    tally
}

/// The differential runs on the authored reference corpus and reports both
/// directions. The baseline is recorded in the design study; see the
/// assertion below for what may not grow.
/// Guards: the lenient main-tier grammar (design study section 6, item 3).
///   A grammar that accepts by shape rejects nothing itself, so every
///   rejection becomes a hand-written rule that can be forgotten. This is the
///   one check independent of the examples its author thought of: it reports
///   every mutant the main parser accepts and the re2c parser flags, and every
///   one the re2c parser accepts and the main parser flags, and the first
///   direction is the false acceptance the lenient grammar risks.
/// Kind: measurement
/// Not a type: the two parsers are independent implementations by design
///   (sharing a builder would blind them to exactly these rules), so no type
///   can make their disagreement unrepresentable. Items are classified by
///   their generated view type, not by searching the text, but a mutant's
///   span and boundary are still plain offsets; the floors (no refused seed,
///   every role mutated) are runtime checks because the sample is data.
/// State: the committed reference corpus text, read once; no parser state is
///   shared between backends.
/// Concurrency: none; both parsers run on this thread, one mutant at a time.
#[test]
fn item_edits_diverge_no_more_than_the_baseline() {
    let corpus = talkbank_parser_tests::repo_paths::workspace_root().join("corpus/reference");
    let tally = run(&corpus);
    // A refused seed or an unmutated role shrinks the sample without a
    // word, and an empty sample diverges zero times: both are failures.
    assert_eq!(tally.seeds_refused, 0, "every reference file is a seed");
    let missing: Vec<ItemRole> = ItemRole::VARIANTS
        .iter()
        .copied()
        .filter(|role| !tally.roles_mutated.contains(role))
        .collect();
    assert!(missing.is_empty(), "roles never mutated: {missing:?}");
    // The first measured run found no divergence in either direction.
    assert_eq!(
        tally.main_accepts_re2c_flags, 0,
        "mutants the main parser accepts and re2c flags"
    );
    assert_eq!(
        tally.re2c_accepts_main_flags, 0,
        "mutants re2c accepts and the main parser flags"
    );
}
