//! `chatter experimental transform` subcommands, internal debugging / audit /
//! sanitization tools.

use crate::cli::catalog::{Contract, Shape, command_tree};
use clap::ValueEnum;
use std::path::PathBuf;
use talkbank_model::model::{LanguageCode, LanguageCodeError};

/// Admit a `--from` / `--to` language code at the argument boundary, so the
/// commands receive a `LanguageCode` and never handle a raw string.
fn language_code(raw: &str) -> Result<LanguageCode, LanguageCodeError> {
    LanguageCode::new(raw)
}

/// Scope selector for `chatter experimental transform join-retrace --scope`.
///
/// Selects which dangling-retrace kinds are eligible for the join transform.
/// See [`talkbank_transform::join_retrace::RetraceJoinScope`] for the
/// full semantics of each variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum JoinRetraceScope {
    /// Join only `[/]` partial-repetition retraces where the successor's
    /// leading words repeat the retraced material. This is the conservative
    /// default (Wave 1, OBVIOUS-only repair).
    #[default]
    Repetition,
    /// Also join `[//]`/`[///]`/`[/-]` correction retraces. Corrections
    /// replace rather than repeat, so no prefix check is applied; same-speaker
    /// presence alone is the gate (Wave 3a).
    Corrections,
    /// Join ANY dangling retrace kind (including `[/]` Partial) with the
    /// immediately-following same-speaker utterance, with NO repeat-prefix
    /// match required. Use `the default preview` first to review proposed joins (Wave 3b).
    All,
}

command_tree! {
/// Specialist transforms under `chatter experimental transform`.
pub enum DebugCommands {
    /// Rewrite whole-utterance runs of `@s` into utterance precodes (`[- LANG]`).
    ///
    /// Walks `.cha` files under the given paths, detects the same E255
    /// whole-utterance language-switch pattern that `chatter validate` rejects,
    /// and previews qualifying utterances. `--apply` publishes them in place. Files that need no changes
    /// are left untouched.
    LanguageRuns {
        /// Path to CHAT file(s) or directory trees to rewrite in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,
        /// Publish the proposed edits; without this flag only preview.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,
    } => Shape::Leaf(Contract::LanguageRuns),

    /// Preview retagging one language code as another; --apply publishes.
    ///
    /// A language code is named four ways, by `@Languages`, by a `[- code]`
    /// utterance scope, by a `word@s:code` marker and by a `<a b> [@s:code]`
    /// span, and a repair that moves some of them leaves a file contradicting
    /// itself. This moves the first three together and REFUSES a file using the
    /// fourth, rather than half-finishing.
    ///
    /// For a code the file already declares alongside the wrong one, the wrong
    /// entry is removed rather than duplicated.
    RetagLanguage {
        /// The code to replace, for example `sun`.
        #[arg(long, value_parser = language_code)]
        from: LanguageCode,

        /// The code to replace it with, for example `fin`.
        #[arg(long, value_parser = language_code)]
        to: LanguageCode,

        /// Path to CHAT file(s) or directory trees to rewrite in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,
        /// Publish the proposed edits; without this flag only preview.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,
    } => Shape::Leaf(Contract::RetagLanguage),

    /// Preview making one declared language the primary; --apply publishes.
    ///
    /// For a file whose `@Languages` lists its languages in the wrong order
    /// (`ita, deu` where the lines without a precode are German): `--to`
    /// moves to first place and the former primary to second, the other codes
    /// keep their order, and `[- code]` precodes naming the new primary are
    /// removed. A bare `@s` then switches to the new secondary language, which
    /// changes its meaning on purpose; the report counts such shortcuts.
    /// Explicit `@s:code` markers and `@ID` lines are not changed. A file
    /// that does not declare `--to` is refused.
    PrimaryLanguage {
        /// The declared code to make primary, for example `deu`.
        #[arg(long, value_parser = language_code)]
        to: LanguageCode,

        /// Path to CHAT file(s) or directory trees to rewrite in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,
        /// Publish the proposed edits; without this flag only preview.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,
    } => Shape::Leaf(Contract::PrimaryLanguage),

    /// Preview removing vetted redundant precodes (W780); --apply publishes.
    ///
    /// A `[- code]` precode naming the primary `@Languages` code repeats the
    /// language already in force, but it is often the trace of a header
    /// listed in the wrong order, so it is removed only where a language
    /// detector has confirmed its utterance is in the named language. Run
    /// `chatter-languages --format precodes PATH... > vetting.jsonl` first and
    /// pass that file as `--vetting`. A vetting is bound to the bytes it
    /// judged: a file changed since, or not in the vetting, is refused. Every
    /// redundant precode the detector did not confirm (read as another
    /// language, too short or not confident) is kept and listed by line.
    /// No word changes language, so `%mor` stays correct.
    DropRedundantPrecodes {
        /// The output of `chatter-languages --format precodes` for these files.
        #[arg(long)]
        vetting: PathBuf,

        /// Path to CHAT file(s) or directory trees to rewrite in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,
        /// Publish the proposed edits; without this flag only preview.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,
    } => Shape::Leaf(Contract::DropRedundantPrecodes),

    /// Preview applying recorded language-reading decisions; --apply publishes.
    ///
    /// An utterance with no `[- code]` precode is in the first `@Languages`
    /// language, so an untagged line in another declared language claims the
    /// wrong one. Which language an utterance is in is decided by a person
    /// reading it in context, never by a detector alone: the `--decisions`
    /// file holds, per transcript (bound to its bytes by a BLAKE3 digest), one
    /// decision per utterance read (its main-tier line; `{"tag": CODE}`,
    /// `"keep"` or `"unclear"`; a non-blank reason; and the detector's
    /// reading as evidence). Only a tag decision adds `[- CODE]`; every other
    /// unmarked utterance is listed by line with the reader's reason, a file
    /// changed since it was read is refused, and words marked by a bare `@s`
    /// in a tagged utterance that now resolve differently are counted.
    /// `chatter-languages --format unmarked` proposes candidates. Dependent
    /// tiers such as `%mor` are not changed and should be regenerated.
    TagLanguages {
        /// The reading decisions for these files (`type: read_decisions`
        /// JSON lines).
        #[arg(long)]
        decisions: PathBuf,

        /// Path to CHAT file(s) or directory trees to rewrite in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,
        /// Publish the proposed edits; without this flag only preview.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,
    } => Shape::Leaf(Contract::TagLanguages),

    /// Preview applying recorded word-level language decisions; --apply
    /// publishes.
    ///
    /// The word-level sibling of `tag-languages`. The `--decisions` file
    /// holds, per transcript (bound to its bytes by a BLAKE3 digest), one
    /// `word_decisions` record whose items each name an utterance's main-tier
    /// line, a word's spelling, which occurrence of it in the utterance, the
    /// language a person decided it is in, and a non-blank reason. Each
    /// decided word gets the smallest marker that resolves to that language:
    /// none when it is the utterance's language, a bare `@s` when it is that
    /// language's shortcut alternate, `@s:CODE` otherwise, whether or not
    /// `@Languages` declares CODE (a word-level `@s:CODE` needs no
    /// declaration, so `@Languages` is never changed). The decisions for one
    /// line are applied together or not at all: a word not found, inside a
    /// `<...> [@s]` span, or unable to take a marker leaves the line, listed
    /// with every reason. A word already in its
    /// decided language is reported as already right. A file changed since
    /// it was decided is refused. Dependent tiers such as `%mor` should be
    /// regenerated.
    TagWordLanguages {
        /// The word decisions for these files (`type: word_decisions` JSON
        /// lines).
        #[arg(long)]
        decisions: PathBuf,

        /// Path to CHAT file(s) or directory trees to rewrite in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,
        /// Publish the proposed edits; without this flag only preview.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,
    } => Shape::Leaf(Contract::TagWordLanguages),

    /// Preview setting @Languages to a decided order; --apply publishes.
    ///
    /// The first `@Languages` code is the language of every utterance
    /// without a precode, and a bare `@s` switches between the first two, so
    /// a header listed in the wrong order misstates the whole file. Which
    /// order is right is decided by a person (`chatter-languages --format
    /// orders` and `--format shortcuts` assess each order); the
    /// `--decisions` file holds, per transcript (bound to its bytes by a
    /// BLAKE3 digest), one `order_decision` record: the declared codes in
    /// the decided order and a non-blank reason. Only the `@Languages` line
    /// is rewritten: no precode is removed (one now naming the first
    /// language is counted, W780), and `@ID` lines and explicit `@s:code`
    /// markers are untouched. An order that is not the declared codes
    /// reordered, or under which a word marked by a bare `@s` would resolve
    /// to no language (E248), is refused, as is a file changed since it was
    /// decided. Dependent tiers such as `%mor` should be regenerated.
    ReorderLanguages {
        /// The order decisions for these files (`type: order_decision` JSON
        /// lines).
        #[arg(long)]
        decisions: PathBuf,

        /// Path to CHAT file(s) or directory trees to rewrite in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,
        /// Publish the proposed edits; without this flag only preview.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,
    } => Shape::Leaf(Contract::ReorderLanguages),

    /// Join dangling-retrace utterances (E370) with their successor.
    ///
    /// Repairs the unambiguous subset of E370 ("dangling retrace"): an
    /// utterance whose last main-tier content is a retrace marker with nothing
    /// after it, followed by a same-speaker utterance. The `--scope` flag
    /// selects how broadly the join applies:
    ///
    /// - `repetition` (default, Wave 1): only `[/]` partial-repetition
    ///   retraces are joined, and only when the successor's leading words
    ///   repeat the retraced material.
    /// - `corrections` (Wave 3a): also joins `[//]`/`[///]`/`[/-]`
    ///   correction retraces using same-speaker presence alone as the gate.
    /// - `all` (Wave 3b): joins ANY dangling retrace kind, including `[/]`
    ///   where the successor does NOT repeat the retraced material. Covers
    ///   genuine child-language disfluencies (false starts, partial words,
    ///   fillers). Use `the default preview` first to review proposed joins.
    ///
    /// When either side carried dependent tiers (`%mor`/`%gra`/...), those
    /// tiers are dropped on the joined utterance and reported as needing
    /// re-morphotag.
    JoinRetrace {
        /// Path to CHAT file(s) or directory trees to repair in place.
        #[arg(required = true)]
        path: Vec<PathBuf>,

        /// Write the joins, or with `the default preview` only report them.
        #[command(flatten)]
        commit: super::Flag<crate::commands::debug::Commit>,

        /// Select which dangling-retrace kinds are eligible for joining.
        /// `repetition` (default): `[/]` with prefix-match gate. `corrections`:
        /// also `[//]`/`[///]`/`[/-]`. `all`: any kind, no prefix match.
        #[arg(long, value_enum, default_value_t = JoinRetraceScope::Repetition)]
        scope: JoinRetraceScope,
    } => Shape::Leaf(Contract::JoinRetrace),

    /// Sanitize a CHAT file for protected-corpus debugging, strip
    /// contributor lexical content while preserving structure.
    ///
    /// Replaces all word content, free-text dependent tiers, and
    /// free-text headers with placeholders / `[redacted]`, while
    /// preserving timing bullets, %wor offsets, speaker codes, POS
    /// tags, language markers, and structural counts. Intended for use
    /// before loading a protected `.cha` into LLM-assisted debugging
    /// tools. Redaction preserves identifiers and structure; it is not an anonymity guarantee.
    Redact {
        /// Path to a single .cha file to sanitize.
        input: PathBuf,

        /// Output path. If omitted, writes to stdout.
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
    } => Shape::Leaf(Contract::Redact),
}
}
