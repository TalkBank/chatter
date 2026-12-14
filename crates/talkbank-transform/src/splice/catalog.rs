//! The fix catalog: one answer to "what fix does error code X get".
//!
//! The CLI and editor share the source-bound proposals exposed by
//! [`crate::splice::FixFinding::catalog`]. The producing diagnosis owns the
//! source and finding. [`BatchSafety`] records the judgment needed before
//! a proposal can be selected for an unattended batch.
//!
//! # Why a tier, not just a fix
//!
//! The LSP catalog can afford to be liberal because a human reviews and
//! accepts each action individually. A batch CLI applying the same catalog
//! over a corpus turns twenty reviewed decisions into twenty unreviewed
//! ones. A rewrite can remain structurally valid while changing meaning, so
//! revalidation alone cannot establish preservation. [`BatchSafety`] makes
//! that risk explicit for each proposal:
//!
//! - [`BatchSafety::Mechanical`]: one right answer, no semantic judgment.
//!   Safe for a bare `--apply` to write unattended.
//! - [`BatchSafety::Semantic`]: deterministic, but consequential enough
//!   (deletes content or changes what a speaker
//!   said) that a batch run should require the caller to name the code.
//! - [`BatchSafety::Ambiguous`]: several valid answers exist and no
//!   evidence in the file picks one. Never batch-applied; only reported.
//!
//! Missing participant, role and language facts have no catalog proposal:
//! E308/E504/E507 require actual user-supplied values, not placeholders.
//!
//! # Porting from the LSP catalog: verified, not copied
//!
//! The observations below record the original porting rationale, not today's
//! diagnostic reachability. The current E301/E501/E507 specs assign their
//! malformed-header/speaker specimens to E316 grammar rejection; the catalog
//! refuses those specimens rather than inventing the historical diagnostics.
//!
//! The catalog exposed through [`crate::splice::FixFinding::catalog`] is not a mechanical port of
//! `crates/talkbank-lsp/src/backend/features/code_action_fixes.rs`. Every
//! ported code was checked against what the CURRENT `ErrorCode` variant and
//! a real `chatter validate` run actually produce (`chatter validate` is
//! this repo's authority on CHAT validity; see the root `AGENTS.md`
//! "CHAT-validity authority" section). Several of the LSP's ~21 entries
//! turned out to be stale, most likely surviving an `ErrorCode` renumbering
//! that the string-keyed LSP match arms never tracked:
//!
//! - **E301** (`"E301" | "E305" => missing_terminator_actions`, LSP):
//!   `ErrorCode::MissingMainTier` (E301) is currently "Empty speaker code"
//!   (verified: `*:\thello world .` produces `error[E301]: Empty speaker
//!   code in main tier`), unrelated to terminators. There is no
//!   discoverable correct speaker code to insert, so E301 gets no catalog
//!   entry; only E305 carries the terminator fix.
//! - **E242** (LSP: inserts `" +..."`, "trailing off marker"):
//!   `ErrorCode::UnbalancedQuotation` (E242) is actually "Unbalanced
//!   quotation in word content" (verified against
//!   `spec/rules/E242` and a live run). Appending a trailing-off
//!   marker does not balance a quotation mark. No confident single-answer
//!   fix exists (a missing open and a missing close both produce the same
//!   diagnostic), so E242 gets no catalog entry.
//! - **E501** (LSP: `insert_after_utf8(..., "@Begin\n", "Insert '@Begin'
//!   after @UTF8")`): `ErrorCode::DuplicateHeader` (E501) is a DUPLICATE
//!   `@Begin` (verified: two `@Begin` lines produce `error[E501]:
//!   Duplicate @Begin header: only one @Begin is allowed per file`), the
//!   opposite condition from "missing @Begin". This module gives E501 a
//!   correct fix instead (delete the flagged duplicate line).
//! - **E362** (LSP: swaps the two numbers inside the flagged bullet):
//!   verified the real diagnostic ("Media bullet timestamp Nms comes before
//!   previous timestamp") is a CROSS-utterance monotonicity check, not a
//!   within-bullet backwards range. Swapping this bullet's own two numbers
//!   does not fix cross-utterance ordering and can introduce a new
//!   within-bullet backwards range. No catalog entry.
//! - **E322** (LSP: `delete_diagnostic_line`, "Delete empty colon line"):
//!   `ErrorCode::EmptyColon` describes a missing colon TOKEN, not a line
//!   worth deleting wholesale; deleting the entire utterance to fix a
//!   missing punctuation mark is disproportionate. Also currently
//!   unreachable (registry status `not_implemented`, `spec/rules/E322/`).
//!   No catalog entry.
//! - **E506** (LSP: `replace_diagnostic_range` with a participant
//!   template): every real E506 diagnostic observed here was unlocated
//!   (formerly the `0..0` sentinel), regardless of where the empty
//!   `@Participants` header actually is, and the catalog refuses an unlocated
//!   diagnosis (`CatalogIneligibility::Unlocated`) rather than guessing at
//!   file start. This is a `chatter` diagnostic-emission defect (E506 should
//!   carry a real location), not a catalog design gap; fixing it is out of
//!   this module's scope. No catalog entry until it is fixed upstream.
//! - **E312 / E313 / E323** (LSP: append `]` / `)` / `:`): the fixes
//!   themselves are sound in intent, but all three codes are currently
//!   unreachable via the tree-sitter parser (`spec/codes/error-codes.toml`
//!   calls E312 and E313 `deprecated` and E323 `not_implemented`; the
//!   grammar produces a different code, usually E304/E316/E375, for every
//!   input tried, as the examples in `spec/rules/E316/` and
//!   `spec/rules/E375/` show). A catalog entry with no way to construct a real
//!   `ParseError` to test it against is speculative, not verified, so
//!   these get no entry either. Add them once the grammar can reach them.
//!
//! Two more ports needed a span-precision correction, not an exclusion:
//!
//! - **E244**: the LSP replaces the WHOLE diagnostic span (which covers
//!   the entire word, e.g. `"ˈˈhello"`) with a single `"ˈ"`, which would
//!   delete `"hello"`. This module locates the run of consecutive stress
//!   marks WITHIN the span and replaces only that run.
//! - **E258**: the diagnostic span here covers exactly ONE of the two
//!   commas (one byte), not both. Replacing that one byte with `","` (the
//!   LSP's literal action) is a no-op. This module deletes the flagged
//!   byte instead, which collapses `",,"` to `","`, the same intent the
//!   LSP's title states.
//!
//! Every ported entry additionally verifies the text actually at its span
//! matches what the fix assumes before building an edit, and reports a
//! non-offer [`CatalogResolution`] rather than guessing when it does not.
//! E241 is the entry that shows what
//! that check should look like: it asks the model's vocabulary owner whether
//! the span reads as a misspelled marker, rather than comparing it to a
//! literal, which is what the rest of this catalog still does. The retained
//! diagnosis supplies its own parse capability to the private resolver behind
//! [`crate::splice::FixFinding::catalog`]
//! for exactly this: a diagnostic's span is trusted data about WHERE, never
//! about WHAT is there.
//!
//! # `DiagnosticKind` was checked and found orthogonal
//!
//! `talkbank_model::errors::diagnostic_kind` classifies every code into
//! `Invalidity` / `Unmodeled` / `Deprecation` / `Style`, an axis about the
//! RULE's nature. [`BatchSafety`] is a different axis, about how safe an
//! unattended REWRITE is, and the two do not line up (E501, E502, E503,
//! E506, E507 are all `DiagnosticKind::Invalidity` despite needing very
//! different `BatchSafety` treatment here). There was nothing to derive
//! from that registry for this module.
//!
//! # Header-scoped codes need a recovery-free parse, not utterance gating
//!
//! [`crate::splice::admit_edits`] admits an edit only when
//! `ChatFile::utterance_containing` finds an enclosing utterance whose
//! parse health is `Clean`. E501, E502 and E503 proposals target headers
//! outside utterances, so `utterance_containing`
//! will never find an enclosing utterance for them and `admit_edits` will
//! always report `SkipReason::OutsideAnyUtterance`. That is a real,
//! documented limitation for those entries. W109 has a separate, narrow
//! capability: its catalog resolves a filename token from a recovery-free,
//! source-bound generated media header. Only that token is admitted outside
//! utterances; no generic header-edit bypass is exposed.
//! E501 additionally requires proven identical source-bound declarations;
//! conflicting information is never a mechanical deletion proposal.

use talkbank_model::model::content::word::MarkerSpelling;
use talkbank_model::{DiagnosticLocation, ErrorCode, ParseError, Span};
use talkbank_parser::BoundKind;

use super::engine::{EditProvenance, EditTarget, Replacement, SpliceEdit};
mod headers;
mod proposal;
mod refusal;
pub use proposal::{BatchSafety, CatalogFix, FixKind, NamedAlternative};
use refusal::CatalogRefusal;
pub use refusal::{CatalogFault, CatalogIneligibility, CatalogResolution};
type CatalogResult = Result<CatalogFix, CatalogRefusal>;

/// The located part of a finding that a source-reading fix consumes: its code
/// and the span it diagnoses. Built once in [`catalog_fix`], so no fix reads a
/// diagnostic location that might be unlocated.
#[derive(Clone, Copy)]
struct Diagnosis {
    code: ErrorCode,
    span: Span,
}

type LocatedRule =
    fn(Diagnosis, &talkbank_parser::generated_views::ParsedSource<'_>) -> CatalogResult;

/// A catalog entry determines whether its edit needs a located finding.
enum CatalogRule {
    Located(LocatedRule),
    Header(headers::HeaderRepair),
}

impl CatalogRule {
    fn for_code(code: ErrorCode) -> Option<Self> {
        const LOCATED: [(ErrorCode, LocatedRule); 9] = [
            (ErrorCode::IllegalUntranscribed, e241_illegal_untranscribed),
            (
                ErrorCode::ConsecutiveStressMarkers,
                e244_consecutive_stress_markers,
            ),
            (ErrorCode::ConsecutiveCommas, e258_consecutive_commas),
            (
                ErrorCode::CommaAfterNonSpokenContent,
                e259_comma_after_non_spoken_content,
            ),
            (ErrorCode::MissingTerminator, e305_missing_terminator),
            (ErrorCode::EmptyUtterance, e306_empty_utterance),
            (ErrorCode::DuplicateHeader, e501_duplicate_header),
            (ErrorCode::GraWithoutMor, e604_gra_without_mor),
            (ErrorCode::MediaFilenameNonCanonicalUnicode, w109_media_name),
        ];
        if code == ErrorCode::MissingEndHeader {
            return Some(Self::Header(headers::HeaderRepair::End));
        }
        if code == ErrorCode::MissingUTF8Header {
            return Some(Self::Header(headers::HeaderRepair::Utf8));
        }
        LOCATED
            .iter()
            .find_map(|&(supported, apply)| (supported == code).then_some(Self::Located(apply)))
    }
}

/// Private resolver: only an owner-issued finding supplies this associated pair.
pub(super) fn catalog_fix(
    error: &ParseError,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResolution {
    let Some(rule) = CatalogRule::for_code(error.code) else {
        return CatalogResolution::Unsupported;
    };
    let result = match rule {
        CatalogRule::Header(header) => Ok(header.propose(parsed.source())),
        CatalogRule::Located(apply) => {
            let DiagnosticLocation::Known { span, .. } = error.location else {
                return CatalogResolution::Ineligible(CatalogIneligibility::Unlocated);
            };
            apply(
                Diagnosis {
                    code: error.code,
                    span,
                },
                parsed,
            )
        }
    };
    match result {
        Ok(fix) => CatalogResolution::Offered(fix),
        Err(CatalogRefusal::Ineligible(reason)) => CatalogResolution::Ineligible(reason),
        Err(CatalogRefusal::Fault(fault)) => CatalogResolution::Fault(fault),
    }
}

/// Locate a typed enclosing node without reconstructing CHAT from source text.
fn enclosing_node<'tree, 'source, T>(
    parsed: &'tree talkbank_parser::generated_views::ParsedSource<'source>,
    span: Span,
) -> Result<talkbank_parser::generated_views::SourceBound<'tree, 'source, T>, CatalogRefusal>
where
    T: BoundKind<'tree>,
{
    crate::cst_source::enclosing(parsed, span, |child| child.typed::<T>())?
        .ok_or_else(|| CatalogIneligibility::MissingCarrier.into())
}

/// Normalize only the generated CST's filename token in a clean media header.
/// URL tokens and already-canonical names never produce edits.
fn w109_media_name(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{AsRawNode, MediaHeaderNode, Verdict};
    use unicode_normalization::UnicodeNormalization;
    let header = enclosing_node::<MediaHeaderNode>(parsed, diagnosis.span)?;
    if header.raw_node().has_error() {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    let mut cursor = header.raw_node().walk();
    let view = talkbank_parser::generated_views::media_header::SourceView::of(header, &mut cursor)
        .map_err(|_| {
            CatalogFault::from(talkbank_parser::CstFailure::DeterministicRuleMismatch {
                rule: "media_header",
            })
        })?;
    if view.walk().verdict() != Verdict::Clean {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    let contents = crate::cst_source::typed::<talkbank_parser::generated_views::MediaContentsNode>(
        view.body().part2(),
    )
    .ok_or(CatalogIneligibility::MissingCarrier)?;
    let fields =
        talkbank_parser::generated_views::media_contents::SourceView::of(contents, &mut cursor)
            .map_err(|_| {
                CatalogFault::from(talkbank_parser::CstFailure::DeterministicRuleMismatch {
                    rule: "media_contents",
                })
            })?;
    if fields.walk().verdict() != Verdict::Clean {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    let filename = crate::cst_source::present(fields.body().media_filename())
        .ok_or(CatalogIneligibility::MissingCarrier)?;
    let text = filename.text();
    if talkbank_model::model::MediaFilename::parse(text)
        .map_err(|_| CatalogIneligibility::MediaToken)?
        .is_remote_url()
    {
        return Err(CatalogIneligibility::MediaToken.into());
    }
    let canonical: String = text.nfc().collect();
    if canonical == text {
        return Err(CatalogIneligibility::MediaToken.into());
    }
    let range = filename.raw_node().byte_range();
    let edit = SpliceEdit::new_header_token(
        EditTarget::Replace(Span::new(range.start, range.end)),
        Replacement::new(canonical),
        diagnosis.code,
    );
    Ok(CatalogFix::mechanical(vec![edit]))
}

/// E241 replaces a complete source-bound word only when the model-owned
/// [`MarkerSpelling::of`] classifies its spelling as a misspelled marker.
/// Do not duplicate that vocabulary or erase omission/shortening notation.
fn e241_illegal_untranscribed(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{AsRawNode, StandaloneWordNode};
    let span = diagnosis.span;
    let word = enclosing_node::<StandaloneWordNode>(parsed, span)?;
    if word.raw_node().byte_range() != span.to_range() {
        return Err(CatalogIneligibility::TokenMismatch.into());
    }
    if word.raw_node().has_error() {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    // The token itself must be a marker, not merely its cleaned spelling.
    let intended = MarkerSpelling::of(word.text())
        .misspelled()
        .ok_or(CatalogIneligibility::NoRepairableToken)?;
    let edit = SpliceEdit::new(
        EditTarget::Replace(span),
        Replacement::new(intended.canonical()),
        EditProvenance::Diagnostic(diagnosis.code),
    );
    Ok(CatalogFix::mechanical(vec![edit]))
}

/// E244 `ConsecutiveStressMarkers`: collapse runs of consecutive primary
/// stress marks (`ˈ`, U+02C8) to one, without touching the word content the
/// diagnostic span also covers (see the module-level doc for why the naive
/// whole-span replace this was ported from is unsafe).
fn e244_consecutive_stress_markers(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{
        AsRawNode, SourceBound, StandaloneWordNode, StressMarkerNode,
    };
    // Only a checked primary token can become the previous primary witness.
    struct PrimaryStress<'tree, 'source>(SourceBound<'tree, 'source, StressMarkerNode<'tree>>);
    let word = enclosing_node::<StandaloneWordNode>(parsed, diagnosis.span)?;
    if word.raw_node().has_error() {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    let mut previous: Option<PrimaryStress<'_, '_>> = None;
    let mut edits = Vec::new();
    for node in word.source_slice().descendants() {
        let Some(mark) = node?.typed::<StressMarkerNode>() else {
            continue;
        };
        if mark.text() != "ˈ" {
            previous = None;
            continue;
        }
        let current = PrimaryStress(mark);
        if let Some(previous) = previous.as_ref()
            && previous.0.raw_node().end_byte() == current.0.raw_node().start_byte()
        {
            edits.push(SpliceEdit::new(
                EditTarget::Replace(Span::new(
                    current.0.raw_node().start_byte(),
                    current.0.raw_node().end_byte(),
                )),
                Replacement::new(""),
                EditProvenance::Diagnostic(diagnosis.code),
            ));
        }
        previous = Some(current);
    }
    if edits.is_empty() {
        Err(CatalogIneligibility::NoRepairableToken.into())
    } else {
        Ok(CatalogFix::mechanical(edits))
    }
}

/// E258 `ConsecutiveCommas`: the diagnostic span covers exactly one of the
/// pair; deleting it collapses `",,"` to `","`.
fn e258_consecutive_commas(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{AsRawNode, TierBodyNode};
    let comma = diagnostic_comma(parsed, diagnosis.span)?;
    let body = enclosing_node::<TierBodyNode>(parsed, diagnosis.span)?;
    if body.raw_node().has_error() {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    let edit = SpliceEdit::new(
        EditTarget::Replace(Span::new(
            comma.raw_node().start_byte(),
            comma.raw_node().end_byte(),
        )),
        Replacement::new(""),
        EditProvenance::Diagnostic(diagnosis.code),
    );
    Ok(CatalogFix::mechanical(vec![edit]))
}

/// Admit only a complete grammar comma at the diagnostic's exact source range.
fn diagnostic_comma<'tree, 'source>(
    parsed: &'tree talkbank_parser::generated_views::ParsedSource<'source>,
    span: Span,
) -> Result<
    talkbank_parser::generated_views::SourceBound<
        'tree,
        'source,
        talkbank_parser::generated_views::CommaNode<'tree>,
    >,
    CatalogRefusal,
> {
    use talkbank_parser::generated_views::{AsRawNode, CommaNode};
    let comma = enclosing_node::<CommaNode>(parsed, span)?;
    if comma.raw_node().byte_range() == span.to_range() {
        Ok(comma)
    } else {
        Err(CatalogIneligibility::TokenMismatch.into())
    }
}

/// E259 `CommaAfterNonSpokenContent`: delete the comma that has no
/// preceding spoken word to attach to. Semantic, not mechanical: unlike
/// E258's redundant comma, this comma is the ONLY one at its position, so
/// deleting it is a real content change rather than de-duplication.
fn e259_comma_after_non_spoken_content(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{AsRawNode, TierBodyNode, WhitespacesNode};
    let span = diagnosis.span;
    let comma = diagnostic_comma(parsed, span)?;
    let body = enclosing_node::<TierBodyNode>(parsed, span)?;
    if body.raw_node().has_error() {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    let mut delete_span = span;
    if comma.raw_node().start_byte() == body.raw_node().start_byte() {
        // Only a body-initial comma owns the following separator: deleting it
        // alone would introduce leading whitespace. Interior commas retain it.
        for node in body.source_slice().descendants() {
            if let Some(space) = node?.typed::<WhitespacesNode>()
                && space.raw_node().start_byte() == comma.raw_node().end_byte()
            {
                delete_span = Span::new(comma.raw_node().start_byte(), space.raw_node().end_byte());
                break;
            }
        }
    }
    let edit = SpliceEdit::new(
        EditTarget::Replace(delete_span),
        Replacement::new(""),
        EditProvenance::Diagnostic(diagnosis.code),
    );
    Ok(CatalogFix::semantic(vec![edit]))
}

/// E305 `MissingTerminator`: fires both for a main-tier utterance and a
/// `%mor` tier missing its own terminator; either way there are three
/// equally valid answers (`.`, `?`, `!`) and no evidence in the file picks
/// one, so this is never a single deterministic fix.
///
/// Main tiers insert before the ending (postcodes and the terminal bullet),
/// which since the lenient main-tier grammar are items of `contents`, not of
/// `utterance_end` (now only the newline); MOR inserts before its terminal
/// newline. Neither splits CRLF or guesses structure from diagnostic text.
/// Recovered tiers decline a proposal.
fn e305_missing_terminator(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{
        AsRawNode, ContentsNode, MainTierNode, MorDependentTierNode, NewlineNode,
    };
    let insert_at = match enclosing_node::<MainTierNode>(parsed, diagnosis.span) {
        Ok(main) => {
            if main.raw_node().has_error() {
                return Err(CatalogIneligibility::RecoveredCarrier.into());
            }
            // The tier body's own contents is the first in preorder; a
            // nested construct's contents can only come later.
            let contents = main
                .source_slice()
                .descendants()
                .find_map(|node| node.ok()?.typed::<ContentsNode>())
                .ok_or(CatalogIneligibility::MissingCarrier)?;
            ending_insert_offset(contents.source_slice())?
        }
        Err(CatalogRefusal::Ineligible(CatalogIneligibility::MissingCarrier)) => {
            let mor = enclosing_node::<MorDependentTierNode>(parsed, diagnosis.span)?;
            terminal_descendant::<NewlineNode>(mor.source_slice())?
                .source_slice()
                .raw_node()
                .start_byte()
        }
        Err(reason) => return Err(reason),
    };
    let alternatives = [
        (".", "Add '.' (declarative/default)"),
        ("?", "Add '?' (question)"),
        ("!", "Add '!' (exclamation)"),
    ]
    .into_iter()
    .map(|(terminator, label)| NamedAlternative {
        label: label.to_string(),
        edits: vec![SpliceEdit::new(
            EditTarget::InsertAt(insert_at),
            Replacement::new(format!(" {terminator}")),
            EditProvenance::Diagnostic(diagnosis.code),
        )],
    })
    .collect();
    Ok(CatalogFix::alternatives(alternatives))
}

/// Where a missing terminator belongs: before the trailing run of postcodes
/// and bullets in `contents`, or at the contents' end when there is none.
/// Inserting at the tier's newline instead would put it after them.
fn ending_insert_offset(
    contents: talkbank_parser::generated_views::SourceSlice<'_, '_>,
) -> Result<usize, CatalogRefusal> {
    use talkbank_parser::generated_views::{AsRawNode, BulletNode, PostcodeNode, WhitespacesNode};
    let mut cursor = contents.raw_node().walk();
    let mut insert_at = None;
    let mut last_end = contents.raw_node().start_byte();
    for child in contents.children(&mut cursor) {
        let child = child?;
        if child.typed::<PostcodeNode>().is_some() || child.typed::<BulletNode>().is_some() {
            // The terminator goes after the last content item and before the
            // ending; the whitespace already before the ending separates them.
            insert_at.get_or_insert(last_end);
        } else if child.typed::<WhitespacesNode>().is_none() {
            // Any other item ends the ending run: a later bullet or postcode
            // starts a new one.
            insert_at = None;
            last_end = child.raw_node().end_byte();
        }
    }
    if let Some(at) = insert_at {
        return Ok(at);
    }
    // The media bullet is nested in a content item, so the scan above counts
    // it as content. When it is the last thing written, the terminator still
    // belongs before it (the ending type keeps the bullet after the
    // terminator). Found as a typed node, never by its source character.
    let mut bullet = None;
    let mut last_named_end = contents.raw_node().start_byte();
    for node in contents.descendants() {
        let node = node?;
        if node.typed::<BulletNode>().is_some() {
            bullet = Some(node.raw_node());
        }
        if node.raw_node().is_named() {
            last_named_end = node.raw_node().end_byte();
        }
    }
    if let Some(bullet) = bullet
        && bullet.end_byte() == last_named_end
    {
        return Ok(bullet.start_byte());
    }
    Ok(contents.raw_node().end_byte())
}
/// Admit a unique typed descendant ending at its clean carrier's boundary.
fn terminal_descendant<'tree, 'source, T>(
    tier: talkbank_parser::generated_views::SourceSlice<'tree, 'source>,
) -> Result<talkbank_parser::generated_views::SourceBound<'tree, 'source, T>, CatalogRefusal>
where
    T: BoundKind<'tree>,
{
    use talkbank_parser::generated_views::AsRawNode;
    if tier.raw_node().has_error() {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    let mut terminal = None;
    for node in tier.descendants() {
        if let Some(anchor) = node?.typed::<T>()
            && anchor.raw_node().end_byte() == tier.raw_node().end_byte()
        {
            if terminal.is_some() {
                return Err(CatalogIneligibility::NonUniqueCarrier.into());
            }
            terminal = Some(anchor);
        }
    }
    terminal.ok_or(CatalogIneligibility::MissingCarrier.into())
}

/// E306: delete a complete, clean main-tier-only utterance. Dependent tiers
/// must never be orphaned, reassigned or discarded by this semantic proposal.
fn e306_empty_utterance(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{AsRawNode, MainTierNode, UtteranceNode};
    let main = enclosing_node::<MainTierNode>(parsed, diagnosis.span)?;
    let owner = enclosing_node::<UtteranceNode>(parsed, diagnosis.span)?;
    if owner.raw_node().has_error() {
        return Err(CatalogIneligibility::RecoveredCarrier.into());
    }
    if owner.raw_node().byte_range() != main.raw_node().byte_range() {
        return Err(CatalogIneligibility::DependentTiers.into());
    }
    let range = main.raw_node().byte_range();
    let edit = SpliceEdit::new(
        EditTarget::Replace(Span::new(range.start, range.end)),
        Replacement::new(""),
        EditProvenance::Diagnostic(diagnosis.code),
    );
    Ok(CatalogFix::semantic(vec![edit]))
}

/// Evidence that the selected complete header repeats earlier identical text,
/// and no declaration of the same grammar variant conflicts with it.
struct IdenticalHeaderDuplicate<'tree, 'source>(
    talkbank_parser::generated_views::SourceSlice<'tree, 'source>,
);

impl<'tree, 'source> IdenticalHeaderDuplicate<'tree, 'source> {
    fn admit(
        parsed: &'tree talkbank_parser::generated_views::ParsedSource<'source>,
        span: Span,
    ) -> Result<Self, CatalogRefusal> {
        use talkbank_parser::generated_views::{AsRawNode, HeaderChoice};
        let root = parsed.root()?;
        if root.raw_node().has_error() {
            return Err(CatalogIneligibility::RecoveredCarrier.into());
        }
        // The header's slice, with the concrete header kind it is.
        let (target, kind) = crate::cst_source::enclosing(parsed, span, |child| {
            child
                .typed::<HeaderChoice>()
                .map(|choice| (child, std::mem::discriminant(&choice)))
        })?
        .ok_or(CatalogIneligibility::MissingCarrier)?;
        let mut earlier = false;
        for node in root.descendants() {
            let header = node?;
            let Some(choice) = header.typed::<HeaderChoice>() else {
                continue;
            };
            if std::mem::discriminant(&choice) != kind {
                continue;
            }
            // Exact source equality is deliberately conservative: a whitespace
            // difference is not proof of interchangeable declarations.
            if header.text() != target.text() {
                return Err(CatalogIneligibility::HeaderConflict.into());
            }
            earlier |= header.raw_node().end_byte() <= target.raw_node().start_byte();
        }
        earlier
            .then_some(Self(target))
            .ok_or(CatalogIneligibility::HeaderConflict.into())
    }

    fn into_fix(self, code: ErrorCode) -> CatalogFix {
        use talkbank_parser::generated_views::AsRawNode;
        let range = self.0.raw_node().byte_range();
        CatalogFix::mechanical(vec![SpliceEdit::new(
            EditTarget::Replace(Span::new(range.start, range.end)),
            Replacement::new(""),
            EditProvenance::Diagnostic(code),
        )])
    }
}

/// E501 proposes deleting only a proven identical, complete header.
/// Conflicts and recovered structure refuse a proposal. Header edit admission
/// still reports OutsideAnyUtterance; this proof does not bypass that boundary.
fn e501_duplicate_header(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    Ok(IdenticalHeaderDuplicate::admit(parsed, diagnosis.span)?.into_fix(diagnosis.code))
}

/// E604 `GraWithoutMor`: the diagnostic anchors to the main tier the
/// orphaned `%gra` belongs to, not to the tier itself. Select one complete,
/// recovery-free generated GRA tier within that typed utterance. Intervening
/// tiers and continuation lines do not affect ownership. Multiple GRA tiers
/// refuse selection rather than guessing. Semantic: removes tier content.
fn e604_gra_without_mor(
    diagnosis: Diagnosis,
    parsed: &talkbank_parser::generated_views::ParsedSource<'_>,
) -> CatalogResult {
    use talkbank_parser::generated_views::{AsRawNode, GraDependentTierNode, UtteranceNode};
    let utterance = enclosing_node::<UtteranceNode>(parsed, diagnosis.span)?;
    let mut selected = None;
    for child in utterance.descendants() {
        if let Some(gra) = child?.typed::<GraDependentTierNode>() {
            if gra.raw_node().has_error() {
                return Err(CatalogIneligibility::RecoveredCarrier.into());
            }
            if selected.is_some() {
                return Err(CatalogIneligibility::NonUniqueCarrier.into());
            }
            selected = Some(gra);
        }
    }
    let gra = selected.ok_or(CatalogIneligibility::MissingCarrier)?;
    let range = gra.raw_node().byte_range();
    let edit = SpliceEdit::new(
        EditTarget::Replace(Span::new(range.start, range.end)),
        Replacement::new(""),
        EditProvenance::Diagnostic(diagnosis.code),
    );
    Ok(CatalogFix::semantic(vec![edit]))
}
