//! Scoped semantic search for `talkbank/scopedFind`.

use std::collections::HashSet;

use crate::backend::documents::AnalyzedRevision;
use regex::{Regex, RegexBuilder};
use serde::Serialize;
use talkbank_model::model::Line;
use tower_lsp::lsp_types::Range;

use crate::backend::LspBackendError;
use crate::backend::execute_commands::{ScopedFindQuery, ScopedFindRequest, ScopedFindScope};
use crate::backend::state::Backend;

use crate::backend::chat_file_cache::with_required_analysis;
use crate::backend::utils::LineIndex;

/// One scoped-find match returned to the extension.
#[derive(Serialize)]
struct ScopedFindMatch<'source> {
    /// Exact UTF-16 source range, including both lines for a multiline match.
    range: Range,
    /// Tier label such as `main` or `mor`.
    tier: &'source str,
    /// Speaker code for the containing utterance.
    speaker: &'source str,
    /// Source line text used in pickers.
    line_text: &'source str,
}

/// Handle `talkbank/scopedFind`.
pub(crate) fn handle_scoped_find(
    backend: &Backend,
    request: &ScopedFindRequest,
) -> Result<serde_json::Value, crate::backend::LspBackendError> {
    with_required_analysis(backend, &request.uri, |source| {
        let Some(matcher) = build_matcher(&request.query)? else {
            return Ok(serde_json::Value::Array(Vec::new()));
        };
        let speaker_filter: HashSet<&str> = request
            .speakers
            .iter()
            .map(|speaker| speaker.as_str())
            .collect();
        let matches = find_in_scoped_tiers(source, &request.scope, &speaker_filter, &matcher)?;

        serde_json::to_value(&matches).map_err(Into::into)
    })
}

/// Plain queries overlap; explicit regex queries use regex iteration semantics.
enum Matcher {
    Plain(Regex),
    Regex(Regex),
}

fn build_matcher(query: &ScopedFindQuery) -> Result<Option<Matcher>, LspBackendError> {
    let compiled = match query {
        ScopedFindQuery::Regex(query) => Regex::new(query).map(Matcher::Regex),
        ScopedFindQuery::Literal(query) if query.is_empty() => return Ok(None),
        ScopedFindQuery::Literal(query) => RegexBuilder::new(&regex::escape(query))
            .case_insensitive(true)
            .build()
            .map(Matcher::Plain),
    };
    compiled
        .map(Some)
        .map_err(|e| LspBackendError::InvalidRegex {
            reason: e.to_string(),
        })
}

/// The source and coordinate index are created together, never supplied as
/// independent arguments to match projection.
struct SearchDocument<'a> {
    index: LineIndex<'a>,
}

/// A regex-issued match borrowing the admitted original source span.
struct SourceHit<'a> {
    origin: usize,
    matched: regex::Match<'a>,
}

impl SourceHit<'_> {
    fn offset(&self) -> usize {
        self.origin + self.matched.start()
    }
}

impl<'a> SearchDocument<'a> {
    fn new(index: LineIndex<'a>) -> Self {
        Self { index }
    }

    fn visit_matches(
        &self,
        start: usize,
        end: usize,
        matcher: &Matcher,
        mut visit: impl FnMut(SourceHit<'a>) -> Result<(), LspBackendError>,
    ) -> Result<(), LspBackendError> {
        let slice =
            self.index
                .source()
                .get(start..end)
                .ok_or(LspBackendError::InvalidSourceSpan {
                    start,
                    end,
                    source_len: self.index.source().len(),
                })?;
        if slice.is_empty() {
            return Ok(());
        }
        match matcher {
            Matcher::Plain(re) => {
                let mut cursor = 0;
                while let Some(matched) = re.find_at(slice, cursor) {
                    // A plain query is nonempty. Advance by the first matched
                    // scalar to retain overlapping hits without splitting UTF-8.
                    let Some(first) = matched.as_str().chars().next() else {
                        break;
                    };
                    cursor = matched.start() + first.len_utf8();
                    visit(SourceHit {
                        origin: start,
                        matched,
                    })?;
                }
            }
            Matcher::Regex(re) => {
                for matched in re.find_iter(slice) {
                    visit(SourceHit {
                        origin: start,
                        matched,
                    })?;
                }
            }
        }
        Ok(())
    }

    fn project(
        &self,
        hit: SourceHit<'a>,
        tier: &'a str,
        speaker: &'a str,
    ) -> Result<ScopedFindMatch<'a>, LspBackendError> {
        let start_offset = hit.offset();
        let end_offset = hit.origin + hit.matched.end();
        let ((start, line_text), (end, _)) = self
            .index
            .exact_position_and_line(start_offset)
            .zip(self.index.exact_position_and_line(end_offset))
            .ok_or(LspBackendError::UnrepresentableSearchMatch {
                start: start_offset,
                end: end_offset,
            })?;
        Ok(ScopedFindMatch {
            range: Range { start, end },
            tier,
            speaker,
            line_text,
        })
    }
}

/// Collect all tier matches for the requested scope and speaker filter.
fn find_in_scoped_tiers<'source>(
    source: &'source AnalyzedRevision,
    scope: &ScopedFindScope,
    speaker_filter: &HashSet<&str>,
    matcher: &Matcher,
) -> Result<Vec<ScopedFindMatch<'source>>, LspBackendError> {
    let chat_file = source.file();
    let document = SearchDocument::new(source.line_index());
    let mut results = Vec::new();

    for model_line in chat_file.lines() {
        let Line::Utterance(utterance) = model_line else {
            continue;
        };

        let speaker = utterance.main.speaker.as_str();
        if !speaker_filter.is_empty() && !speaker_filter.contains(speaker) {
            continue;
        }

        let mut search = |tier, span: talkbank_model::Span| {
            document.visit_matches(span.start(), span.end(), matcher, |hit| {
                results.push(document.project(hit, tier, speaker)?);
                Ok(())
            })
        };

        if matches!(scope, ScopedFindScope::Main | ScopedFindScope::All)
            && let Some(span) = utterance.main.location.span()
        {
            search("main", span)?;
        }

        if !matches!(scope, ScopedFindScope::Main) {
            for entry in &utterance.dependent_tiers {
                let dt = &entry.tier;
                let tier_label = dt.kind();
                if matches!(scope, ScopedFindScope::Dependent(label) if label != tier_label) {
                    continue;
                }

                let Some(span) = dt.location().span() else {
                    continue;
                };

                search(tier_label, span)?;
            }
        }
    }

    Ok(results)
}

#[cfg(test)]
mod admission_tests {
    use super::*;

    /// Guards: Only the admitted slice can emit hits, and malformed ranges yield a source error.
    /// Kind: boundary
    /// Not a type: The index and source stay together, but only a source read can decide
    ///   whether input offsets split an emoji or fall outside that source. The callback
    ///   must see no hits for either malformed ranges or legal ranges excluding the query.
    /// State: none
    /// Concurrency: none
    #[test]
    fn only_an_admitted_slice_can_emit_hits() {
        let document = SearchDocument::new(LineIndex::new("a😀z"));
        let matcher = build_matcher(&ScopedFindQuery::Literal("z".into()))
            .unwrap()
            .unwrap();
        let mut hits = Vec::new();
        let mut collect_hit = |hit: SourceHit<'_>| {
            hits.push(hit.offset());
            Ok(())
        };
        for (start, end) in [(2, 6), (0, 2), (5, 4), (0, 7)] {
            assert!(matches!(
                document.visit_matches(start, end, &matcher, &mut collect_hit),
                Err(LspBackendError::InvalidSourceSpan { .. })
            ));
        }
        for (start, end) in [(0, 5), (5, 5)] {
            document
                .visit_matches(start, end, &matcher, &mut collect_hit)
                .unwrap();
        }
        assert!(hits.is_empty());
    }

    /// Guards: Explicit empty regex reports zero-width hits at Unicode scalar boundaries.
    /// Kind: boundary
    /// Not a type: A regex match owns its source extent. The regex engine must still
    ///   identify exactly the three boundaries of the ASCII and supplementary-plane scalars.
    /// State: none
    /// Concurrency: none
    #[test]
    fn scoped_find_explicit_regex_preserves_zero_width_matches() {
        let document = SearchDocument::new(LineIndex::new("x😀"));
        let matcher = build_matcher(&ScopedFindQuery::Regex(String::new()))
            .unwrap()
            .unwrap();
        let mut hits = Vec::new();
        document
            .visit_matches(0, 5, &matcher, |hit| {
                hits.push((hit.offset(), hit.matched.len()));
                Ok(())
            })
            .unwrap();
        assert_eq!(hits, [(0, 0), (1, 0), (5, 0)]);
    }
}
