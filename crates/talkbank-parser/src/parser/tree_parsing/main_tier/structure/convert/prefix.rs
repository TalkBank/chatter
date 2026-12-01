//! Prefix-field extraction for `main_tier` conversion.
//!
//! Driven by the generated typed visitor: the speaker prefix is read from the
//! `extract_main_tier` slots (`star`, `speaker`, `colon`, `tab`) instead of a
//! positional `node.kind()` hand-walk. Per-rule admission excludes Error and
//! Absent at these required positions, not lexical MISSING recovery. Missing
//! speaker and colon diagnostics retain their codes, wording and owning source;
//! star/tab placeholders retain their existing acceptance policy. Parent-level
//! recovery and the unexpected sink remain the converter's responsibility.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Speaker_ID>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError, Span};
use crate::generated_views::{AsRawNode, SourceBound, SourceMember, SourceSlice, SpeakerNode};
use crate::model::{NonEmptyStr, SpeakerCode};
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::{CstFailure, GeneratedPosition, cst_failure_diagnostic};

use super::{PrefixData, ReportedMainTierError};

/// Admitted nonempty speaker text together with the span that supplied it.
/// Fields are private to the admitting module; conversion consumes the result.
pub(super) struct ParsedSpeakerPrefix<'source> {
    code: NonEmptyStr<'source>,
    span: Span,
}

impl<'source> ParsedSpeakerPrefix<'source> {
    pub(super) fn admit<'tree>(
        node: SourceBound<'tree, 'source, SpeakerNode<'tree>>,
        errors: &impl ErrorSink,
    ) -> Result<Self, ReportedMainTierError> {
        let code = NonEmptyStr::new(node.text())
            .map_err(|_| report_empty_speaker(node.source_slice(), errors))?;
        Ok(Self {
            code,
            span: span_of(node.raw_node()),
        })
    }

    pub(super) fn into_parts(self) -> (SpeakerCode, Span) {
        (SpeakerCode::new(self.code.as_str()), self.span)
    }
}

fn report_empty_speaker(
    speaker: SourceSlice<'_, '_>,
    errors: &impl ErrorSink,
) -> ReportedMainTierError {
    let node = speaker.raw_node();
    let source = speaker.source();
    ReportedMainTierError::report(
        ParseError::new(
            ErrorCode::MissingSpeaker,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), ""),
            "Missing speaker in main tier",
        )
        .with_suggestion("Main tier should start with *SPEAKER:"),
        errors,
    )
}

/// Admit the speaker and the exact colon endpoint from the selected prefix.
pub(super) fn parse_prefix<'tree, 'source>(
    parent: SourceSlice<'tree, 'source>,
    speaker: SourceMember<'tree, 'source>,
    colon: SourceMember<'tree, 'source>,
    errors: &impl ErrorSink,
) -> Result<PrefixData<'source>, ReportedMainTierError> {
    let fail = |position| {
        ReportedMainTierError::report(
            cst_failure_diagnostic(
                parent.raw_node(),
                parent.source(),
                CstFailure::AbsentRequiredPosition {
                    rule: "main_tier",
                    position: GeneratedPosition::new(position),
                },
            ),
            errors,
        )
    };
    let speaker = match speaker {
        SourceMember::Present(speaker) => speaker
            .typed::<SpeakerNode>()
            .ok_or_else(|| fail("speaker"))
            .and_then(|speaker| ParsedSpeakerPrefix::admit(speaker, errors)),
        SourceMember::Missing(speaker) => Err(report_empty_speaker(speaker, errors)),
        SourceMember::Absent => Err(fail("speaker")),
    };
    let colon = match colon {
        SourceMember::Present(colon) => colon,
        SourceMember::Missing(colon) => {
            report_empty_colon(colon, errors);
            colon
        }
        SourceMember::Absent => return Err(fail("colon")),
    };
    Ok(PrefixData {
        speaker,
        colon_end: colon.raw_node().end_byte(),
    })
}

/// Report the `EmptyColon` diagnostic for a zero-width colon slot.
///
/// Location and context use the same zero-width colon range in the complete
/// parse source. The diagnostic code, message and suggestion are preserved.
fn report_empty_colon(colon: SourceSlice<'_, '_>, errors: &impl ErrorSink) {
    let node = colon.raw_node();
    errors.report(
        ParseError::new(
            ErrorCode::EmptyColon,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(colon.source(), span_of(node), ""),
            "Empty colon (zero-width node) in main tier".to_string(),
        )
        .with_suggestion("Add ':' after speaker code (e.g., '*CHI:')"),
    );
}
