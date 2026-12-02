//! Public token parsing API for coarsened grammar tokens.
//!
//! When the tree-sitter grammar coarsens a structured rule into an atomic `token(...)`,
//! the CST node becomes an opaque string. This module provides the canonical parse
//! functions to extract typed model values from that string.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps>
//! - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single>
//!
//! These functions are used by:
//! - The tree-sitter parser's CST-to-model conversion
//! - The LSP and VS Code extension for hover/diagnostic info
//! - External tools (Python bindings, etc.) that read the CST directly
//!
//! # Token catalog
//!
//! | Token | Example | Function |
//! |-------|---------|----------|
//! | `langcode` | `[- eng]` | `parse_langcode_token` |
//! | `explanation_annotation` | `[= laughing]` | `parse_explanation_token` |
//! | `para_annotation` | `[=! whispers]` | `parse_para_token` |
//! | `alt_annotation` | `[=? word]` | `parse_alt_token` |
//! | `percent_annotation` | `[% comment]` | `parse_percent_token` |
//! | `duration_annotation` | `[# 2.5]` | `parse_duration_token` |
//! | `error_marker_annotation` | `[*]`, `[* s:r]` | `parse_error_marker_token` |
//! | `indexed_overlap_precedes` | `[<]`, `[<2]` | `parse_overlap_precedes_token` |
//! | `indexed_overlap_follows` | `[>]`, `[>2]` | `parse_overlap_follows_token` |
//! | `age_format` | `2;05.24` | `parse_age_format_token` |

use talkbank_model::model::{
    AgeValue, ContentAnnotation, LanguageCode, OverlapMarkerIndex, ScopedAlternative, ScopedError,
    ScopedExplanation, ScopedOverlapFollows, ScopedOverlapPrecedes, ScopedParalinguistic,
    ScopedPercentComment, ScopedText,
};

// ---------------------------------------------------------------------------
// Language code: [- eng]
// ---------------------------------------------------------------------------

/// Parse an atomic `langcode` token into a [`LanguageCode`].
///
/// Input: the full token text, e.g. `"[- eng]"`.
/// Returns `None` if the format doesn't match `[- <code>]` (including an
/// empty code, `"[- ]"`, which `LanguageCode::new` rejects fallibly).
///
/// Spaces before `]` are the grammar's `padded_right_bracket`, extra
/// whitespace trimmed here (ruling of 2026-11-18), never part of the code.
pub fn parse_langcode_token(token_text: &str) -> Option<LanguageCode> {
    let code = token_text
        .strip_prefix("[- ")?
        .strip_suffix(']')?
        .trim_end_matches(' ');
    LanguageCode::new(code).ok()
}

// ---------------------------------------------------------------------------
// Text-bearing annotations: [= text], [=! text], [=? text], [% text], [# time]
// ---------------------------------------------------------------------------

/// Strip a known prefix and closing `]` from a token, returning the inner text.
///
/// Trims whitespace at BOTH ends. The prefix already consumes the one space a
/// well-formed annotation carries (`"[=! "`), so this only changes annotations
/// written with more than one, where the extra is separator rather than
/// content: a caller asking for the text of `[=! whispers]` wants `whispers`.
///
/// It trimmed only the trailing end until 2026-08-15, which made
/// `[=!  contacts:tomato]` (two spaces) parse as `" contacts:tomato"` here and
/// as `"contacts:tomato"` in the re2c backend. That was the ONLY content-level
/// disagreement between the two parsers across all 107,403 corpus files, and
/// the maintainer's ruling was that the separator is not content. Neighbouring
/// helpers in this file already trimmed both ends, so the two halves of one
/// idea disagreed inside a single module.
///
/// Roundtrip is unaffected: serialization reconstructs the annotation rather
/// than echoing this string, verified on the file above under both backends.
fn strip_annotation(token_text: &str, prefix: &str) -> Option<ScopedText> {
    let inner = token_text.strip_prefix(prefix)?.strip_suffix(']')?;
    // The model's admission is the grammar's `annotation_content` class; text
    // it refuses (empty, after the separator is trimmed) is no annotation.
    ScopedText::new(inner.trim()).ok()
}

/// Parse an atomic `explanation_annotation` token `[= text]`.
///
/// Returns `None` if the format doesn't match.
pub fn parse_explanation_token(token_text: &str) -> Option<ContentAnnotation> {
    strip_annotation(token_text, "[= ")
        .map(|text| ContentAnnotation::Explanation(ScopedExplanation::new(text)))
}

/// Parse an atomic `para_annotation` token `[=! text]`.
///
/// Returns `None` if the format doesn't match.
pub fn parse_para_token(token_text: &str) -> Option<ContentAnnotation> {
    strip_annotation(token_text, "[=! ")
        .map(|text| ContentAnnotation::Paralinguistic(ScopedParalinguistic::new(text)))
}

/// Parse an atomic `alt_annotation` token `[=? text]`.
///
/// Returns `None` if the format doesn't match.
pub fn parse_alt_token(token_text: &str) -> Option<ContentAnnotation> {
    strip_annotation(token_text, "[=? ")
        .map(|text| ContentAnnotation::Alternative(ScopedAlternative::new(text)))
}

/// Parse an atomic `percent_annotation` token `[% text]`.
///
/// Returns `None` if the format doesn't match.
pub fn parse_percent_token(token_text: &str) -> Option<ContentAnnotation> {
    strip_annotation(token_text, "[% ")
        .map(|text| ContentAnnotation::PercentComment(ScopedPercentComment::new(text)))
}

// ---------------------------------------------------------------------------
// Error marker: [*] or [* code]
// ---------------------------------------------------------------------------

/// Parse an atomic `error_marker_annotation` token `[*]` or `[* code]`.
///
/// Returns `ContentAnnotation::Error` with an optional error code string.
/// Returns `None` only if the token doesn't match the `[*...]` format at all.
pub fn parse_error_marker_token(token_text: &str) -> Option<ContentAnnotation> {
    let inner = token_text.strip_prefix('[')?.strip_suffix(']')?;
    let after_star = inner.strip_prefix('*')?;

    let code = if after_star.is_empty() {
        // [*], no code
        None
    } else {
        // [* code]: the code, its surrounding space trimmed (the space after
        // the star is whitespace like any other, so no separate strip).
        let trimmed = after_star.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(ScopedText::new(trimmed).ok()?)
        }
    };

    Some(ContentAnnotation::Error(ScopedError::new(code)))
}

// ---------------------------------------------------------------------------
// Overlap annotations: [<], [<N], [>], [>N]
// ---------------------------------------------------------------------------

/// Extract optional overlap index (1-9) from inside the brackets.
fn extract_overlap_index(inner: &str) -> Result<Option<OverlapMarkerIndex>, ()> {
    // Match the grammar's optional ASCII space on either side of the digit.
    // Invalid content must not become a valid unindexed overlap.
    let inner = inner.strip_prefix(' ').unwrap_or(inner);
    let inner = inner.strip_suffix(' ').unwrap_or(inner);
    match inner.as_bytes() {
        [] => Ok(None),
        [digit] => OverlapMarkerIndex::from_ascii_digit(*digit)
            .map(Some)
            .ok_or(()),
        _ => Err(()),
    }
}

/// Parse an atomic `indexed_overlap_precedes` token `[<]` or `[<N]`.
///
/// Returns `ContentAnnotation::OverlapPrecedes` with optional index.
/// Returns `None` if the format doesn't match.
pub fn parse_overlap_precedes_token(token_text: &str) -> Option<ContentAnnotation> {
    let inner = token_text.strip_prefix("[<")?.strip_suffix(']')?;
    let index = extract_overlap_index(inner).ok()?;
    Some(ContentAnnotation::OverlapPrecedes(ScopedOverlapPrecedes {
        index,
    }))
}

/// Parse an atomic `indexed_overlap_follows` token `[>]` or `[>N]`.
///
/// Returns `ContentAnnotation::OverlapFollows` with optional index.
/// Returns `None` if the format doesn't match.
pub fn parse_overlap_follows_token(token_text: &str) -> Option<ContentAnnotation> {
    let inner = token_text.strip_prefix("[>")?.strip_suffix(']')?;
    let index = extract_overlap_index(inner).ok()?;
    Some(ContentAnnotation::OverlapFollows(ScopedOverlapFollows {
        index,
    }))
}

// ---------------------------------------------------------------------------
// Age format: years;months.days
// ---------------------------------------------------------------------------

/// Parse an atomic `age_format` token `years;months.days`.
///
/// Accepts formats: `"2;05.24"`, `"1;08."`, `"3;06"`, `"10;0"`.
/// Returns `None` if the format doesn't match `DIGITS;DIGITS[.DIGITS?]`.
pub fn parse_age_format_token(token_text: &str) -> Option<AgeValue> {
    let (years, rest) = token_text.split_once(';')?;
    if years.is_empty() || !years.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // rest is "months" or "months." or "months.days"
    let months_days = rest;
    if months_days.is_empty() {
        return None;
    }
    if let Some((months, days)) = months_days.split_once('.') {
        if months.is_empty()
            || !months.bytes().all(|b| b.is_ascii_digit())
            || !days.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
    } else if !months_days.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(AgeValue::from_text(token_text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests langcode basic.
    /// Guards: A scoped language token preserves its eng code.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The raw bracket-minus-space-eng-close token must strip only
    ///   its structural wrapper.
    /// State: none
    /// Concurrency: none
    #[test]
    fn langcode_basic() {
        let lc = parse_langcode_token("[- eng]").unwrap();
        assert_eq!(lc.to_string(), "eng");
    }

    /// Tests langcode missing code.
    /// Guards: A scoped language token without code is refused.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The raw bracket-minus-space-close token must fail
    ///   nonempty-code admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn langcode_missing_code() {
        assert!(parse_langcode_token("[- ]").is_none());
    }

    /// Tests explanation.
    /// Guards: Explanation token syntax selects its typed annotation payload.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-equals laughing specimen must produce
    ///   Explanation with the exact lexical text.
    /// State: none
    /// Concurrency: none
    #[test]
    fn explanation() {
        let ann = parse_explanation_token("[= laughing]").unwrap();
        assert!(
            matches!(ann, ContentAnnotation::Explanation(e) if e.text().as_str() == "laughing")
        );
    }

    /// Tests para.
    /// Guards: Paralinguistic token syntax selects its typed annotation payload.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-equals-bang whispers specimen must produce
    ///   Paralinguistic with exact text.
    /// State: none
    /// Concurrency: none
    #[test]
    fn para() {
        let ann = parse_para_token("[=! whispers]").unwrap();
        assert!(
            matches!(ann, ContentAnnotation::Paralinguistic(p) if p.text().as_str() == "whispers")
        );
    }

    /// Tests alt.
    /// Guards: Alternative token syntax selects its typed annotation payload.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-equals-question word specimen must produce
    ///   Alternative with exact text.
    /// State: none
    /// Concurrency: none
    #[test]
    fn alt() {
        let ann = parse_alt_token("[=? word]").unwrap();
        assert!(matches!(ann, ContentAnnotation::Alternative(a) if a.text().as_str() == "word"));
    }

    /// Tests percent.
    /// Guards: Percent-comment syntax selects its typed annotation payload.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-percent some-comment specimen must preserve its
    ///   two lexical words.
    /// State: none
    /// Concurrency: none
    #[test]
    fn percent() {
        let ann = parse_percent_token("[% some comment]").unwrap();
        assert!(
            matches!(ann, ContentAnnotation::PercentComment(p) if p.text().as_str() == "some comment")
        );
    }

    /// Tests error marker no code.
    /// Guards: A bare error marker retains genuine code absence.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-star-close bytes must become Error with no
    ///   invented code.
    /// State: none
    /// Concurrency: none
    #[test]
    fn error_marker_no_code() {
        let ann = parse_error_marker_token("[*]").unwrap();
        assert!(matches!(ann, ContentAnnotation::Error(e) if e.code().is_none()));
    }

    /// Tests error marker with code.
    /// Guards: An error marker preserves an authored code payload.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-star s-colon-r specimen must retain that exact
    ///   error-code spelling.
    /// State: none
    /// Concurrency: none
    #[test]
    fn error_marker_with_code() {
        let ann = parse_error_marker_token("[* s:r]").unwrap();
        assert!(
            matches!(ann, ContentAnnotation::Error(e) if e.code().map(ScopedText::as_str) == Some("s:r"))
        );
    }

    /// Tests overlap precedes no index.
    /// Guards: A bare precedes marker retains genuine index absence.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-less-than-close bytes must select OverlapPrecedes
    ///   without a numeric index.
    /// State: none
    /// Concurrency: none
    #[test]
    fn overlap_precedes_no_index() {
        let ann = parse_overlap_precedes_token("[<]").unwrap();
        assert!(matches!(ann, ContentAnnotation::OverlapPrecedes(o) if o.index.is_none()));
    }

    /// Tests overlap precedes with index.
    /// Guards: An indexed precedes marker carries its checked numeric index.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-less-than-two-close bytes must admit
    ///   OverlapPrecedes index two.
    /// State: none
    /// Concurrency: none
    #[test]
    fn overlap_precedes_with_index() {
        let ann = parse_overlap_precedes_token("[<2]").unwrap();
        assert!(
            matches!(ann, ContentAnnotation::OverlapPrecedes(o) if o.index.map(|i| i.get()) == Some(2))
        );
    }

    /// Tests overlap follows no index.
    /// Guards: A bare follows marker retains genuine index absence.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-greater-than-close bytes must select OverlapFollows
    ///   without a numeric index.
    /// State: none
    /// Concurrency: none
    #[test]
    fn overlap_follows_no_index() {
        let ann = parse_overlap_follows_token("[>]").unwrap();
        assert!(matches!(ann, ContentAnnotation::OverlapFollows(o) if o.index.is_none()));
    }

    /// Tests overlap follows with index.
    /// Guards: An indexed follows marker carries its checked numeric index.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-greater-than-three-close bytes must admit
    ///   OverlapFollows index three.
    /// State: none
    /// Concurrency: none
    #[test]
    fn overlap_follows_with_index() {
        let ann = parse_overlap_follows_token("[>3]").unwrap();
        assert!(
            matches!(ann, ContentAnnotation::OverlapFollows(o) if o.index.map(|i| i.get()) == Some(3))
        );
    }

    /// Tests overlap with spaces.
    /// Guards: A spaced unindexed overlap remains a valid absent-index annotation.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The bracket-less-than-space-close spelling must preserve
    ///   grammar-sanctioned optional whitespace.
    /// State: none
    /// Concurrency: none
    #[test]
    fn overlap_with_spaces() {
        // [< ], space but no index
        let ann = parse_overlap_precedes_token("[< ]").unwrap();
        assert!(matches!(ann, ContentAnnotation::OverlapPrecedes(o) if o.index.is_none()));
    }

    /// Malformed external tokens must not turn into valid unindexed overlaps.
    /// Guards: Malformed overlap indices are rejected instead of becoming valid unindexed markers.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. Raw zero multidigit tab repeated-space and alphabetic
    ///   specimens must be distinguished from admitted one-digit forms.
    /// State: none
    /// Concurrency: none
    #[test]
    fn overlap_invalid_indices_are_not_absence() {
        for inner in ["0", "10", "255", "x", "01", "\t1", "  1", "1  ", "   "] {
            assert!(parse_overlap_precedes_token(&format!("[<{inner}]")).is_none());
            assert!(parse_overlap_follows_token(&format!("[>{inner}]")).is_none());
        }
        for inner in ["", " ", "  ", "1", "9", " 1", "9 ", " 9 "] {
            assert!(parse_overlap_precedes_token(&format!("[<{inner}]")).is_some());
            assert!(parse_overlap_follows_token(&format!("[>{inner}]")).is_some());
        }
    }

    /// Tests age format full.
    /// Guards: A full age token preserves years months and days spelling.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The two-semicolon-zero-five-dot-two-four bytes must produce
    ///   the unchanged age value.
    /// State: none
    /// Concurrency: none
    #[test]
    fn age_format_full() {
        let age = parse_age_format_token("2;05.24").unwrap();
        assert_eq!(age.to_string(), "2;05.24");
    }

    /// Tests age format no days.
    /// Guards: An age without day syntax preserves its original shape.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The three-semicolon-zero-six bytes must admit absence of a
    ///   day component.
    /// State: none
    /// Concurrency: none
    #[test]
    fn age_format_no_days() {
        let age = parse_age_format_token("3;06").unwrap();
        assert_eq!(age.to_string(), "3;06");
    }

    /// Tests age format trailing dot.
    /// Guards: An age with an empty day suffix preserves its trailing dot.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. The one-semicolon-zero-eight-dot bytes must retain
    ///   explicitly written day omission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn age_format_trailing_dot() {
        let age = parse_age_format_token("1;08.").unwrap();
        assert_eq!(age.to_string(), "1;08.");
    }

    /// Tests age format invalid.
    /// Guards: Malformed age syntax is refused before model construction.
    /// Kind: boundary
    /// Not a type: Raw coarsened token strings cross lexical admission before typed annotations and
    ///   bounded overlap indices exist. Alphabetic missing-year and missing-month specimens must
    ///   fail the token format edge.
    /// State: none
    /// Concurrency: none
    #[test]
    fn age_format_invalid() {
        assert!(parse_age_format_token("abc").is_none());
        assert!(parse_age_format_token(";05").is_none());
        assert!(parse_age_format_token("2;").is_none());
    }
}
