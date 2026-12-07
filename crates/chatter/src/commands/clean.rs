//! Clean command, show raw vs cleaned text for utterance words.
//!
//! Debugging aid for understanding what [`Word::cleaned_text()`] produces. CHAT words
//! carry markup (e.g. `word@s:eng`, `wo(r)d`, `word [*]`) that NLP pipelines strip
//! before sending text to Stanza or other processors. This command surfaces the
//! before/after for every word in a file so developers can diagnose tokenisation
//! mismatches.
//!
//! Use `--diff-only` to show only words where raw != cleaned. The output is available
//! as plain text (tabular) or JSON for programmatic consumption.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use std::fs;
use std::path::Path;

use tracing::{Level, debug, info, span, warn};

use crate::cli::OutputFormat;
use talkbank_model::LineMap;
use talkbank_model::alignment::helpers::visit_counted_words;
use talkbank_model::model::{CountingPolicy, MainTier, Word};

/// A single word entry with raw and cleaned forms.
#[derive(serde::Serialize)]
struct WordEntry<'a> {
    raw: String,
    cleaned: &'a str,
}

/// An utterance's worth of word entries.
#[derive(serde::Serialize)]
struct UtteranceEntry<'a> {
    speaker: &'a str,
    line: usize,
    words: Vec<WordEntry<'a>>,
}

#[derive(Debug, Clone, Copy)]
pub enum WordSelection {
    /// Show every counted word.
    All,
    /// Show only words whose cleaned spelling differs.
    Changed,
}

impl crate::cli::FlagMode for WordSelection {
    const LONG: &'static str = "diff-only";
    const HELP: &'static str = "Only show words where raw text differs from cleaned text";

    fn absent() -> Self {
        Self::All
    }

    fn present() -> Self {
        Self::Changed
    }
}

/// Show cleaned text for each word in a CHAT file's utterances.
///
/// The command is intended for debugging the talkbank_utils pipeline: it highlights what `Word::cleaned_text()`
/// produces before data goes to NLP gateways such as Stanza or the talkbank-alignment stack. The headers referenced
/// in the CHAT manual’s Main Tier and Dependent Tier sections define which tokens are considered words and how they
/// should be iterated, so we reuse the validated `ChatFile` and line map to keep the output aligned with that
/// structure when emitting JSON or text diffs.
pub fn clean_file(
    input: &Path,
    selection: WordSelection,
    format: OutputFormat,
) -> crate::exit_codes::CommandResult {
    let _span = span!(Level::INFO, "clean_file", input = %input.display()).entered();
    info!("Showing cleaned text for utterance words");

    let content = match fs::read_to_string(input) {
        Ok(c) => {
            debug!("Read {} bytes from file", c.len());
            c
        }
        Err(e) => {
            warn!("Failed to read file: {}", e);
            eprintln!("Error reading file {:?}: {}", input, e);
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    let options = talkbank_model::ParseValidateOptions::default();
    let chat_file = match talkbank_transform::parse_and_validate(&content, options) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Error parsing {:?}: {}", input, e);
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    let line_map = LineMap::new(&content);

    let mut entries = Vec::new();

    for utt in chat_file.utterances() {
        let main = &utt.main;
        // 0-indexed → 1-indexed for display
        // 0 marks an utterance with no source position (a parsed file has none).
        let line_num = main
            .location
            .span()
            .map_or(0, |span| line_map.line_of(span.start()) + 1);
        let mut words = Vec::new();
        collect_words_from_main(main, selection, &mut words);

        if matches!(selection, WordSelection::All) || !words.is_empty() {
            entries.push(UtteranceEntry {
                speaker: main.speaker.as_ref(),
                line: line_num,
                words,
            });
        }
    }

    match format {
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&entries).map_err(|error| {
                eprintln!("Error encoding word inspection: {error}");
                crate::exit_codes::CommandStop::Reported(
                    crate::exit_codes::ReportedFailure::Internal,
                )
            })?;
            outln!("{json}");
        }
        OutputFormat::Text => {
            for (i, entry) in entries.iter().enumerate() {
                if i > 0 {
                    outln!();
                }
                outln!("*{}: (line {})", entry.speaker, entry.line);
                for w in &entry.words {
                    outln!("  {:<24}{}", w.raw, w.cleaned);
                }
            }
        }
    }
    Ok(())
}

/// Collect word entries from a main tier's content.
///
/// Walks the validated `MainTier` content and delegates to `collect_words_from_utterance_content`,
/// ensuring that punctuation, pauses, and other non-word constituents are skipped per the CHAT manual’s
/// Main Tier blueprint.
fn collect_words_from_main<'a>(
    main: &'a MainTier,
    selection: WordSelection,
    out: &mut Vec<WordEntry<'a>>,
) {
    visit_counted_words(&main.content.content, CountingPolicy::WRITTEN, |word| {
        push_word(word, selection, out);
    });
}

fn push_word<'a>(word: &'a Word, selection: WordSelection, out: &mut Vec<WordEntry<'a>>) {
    let raw = word.raw_text();
    let cleaned = word.cleaned_text();
    if matches!(selection, WordSelection::All) || raw != cleaned {
        out.push(WordEntry { raw, cleaned });
    }
}
