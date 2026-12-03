//! Structural/header-level validation for CHAT file preambles.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#ID_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Bg_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Eg_Header>

use crate::model::participant::join::{IdOccurrence, IdReference, IdSpeaker, ParticipantHeaders};
use crate::model::{
    FixedKind, GemEndFailure, GemEvent, GemState, Header, HeaderKind, ParticipantEntries,
    PlainKind, StructuredKind, TextKind,
};
use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, Location, ParseError, Span};
use std::collections::HashSet;

use super::preamble::{BeginBoundary, HeaderRegion, ObservedHeaders, OpeningPrefix, body_finding};

/// How often a checked header occurs, keeping the location a duplicate report
/// needs. E501 points at the first REPEATED occurrence, the line to delete; the
/// first occurrence is legitimate, so it is not stored at all.
#[derive(Clone, Copy, Default)]
enum Occurrences {
    #[default]
    Absent,
    Once,
    Repeated {
        count: usize,
        first_repeat: crate::Location,
    },
}

impl Occurrences {
    const fn record(&mut self, location: crate::Location) {
        *self = match *self {
            Self::Absent => Self::Once,
            Self::Once => Self::Repeated {
                count: 2,
                first_repeat: location,
            },
            Self::Repeated {
                count,
                first_repeat,
            } => Self::Repeated {
                count: count + 1,
                first_repeat,
            },
        };
    }
}

/// Header kinds with checked file-level presence or uniqueness.
#[derive(Clone, Copy)]
enum PrologueSlot {
    Utf8,
    Begin,
    Languages,
    Participants,
    Types,
    Media,
    Videos,
    /// `@PID`: a file has one persistent identifier (maintainer ruling,
    /// 2026-12-03; CLAN CHECK accepts a repeat, Chatter is stricter).
    Pid,
    End,
}

impl PrologueSlot {
    /// Headers that appear once. `@Participants` is among them (a second one
    /// is E501, as the E501 page has always said); it still records as
    /// `CheckPlacement` in [`PrologueSlots::record`], so the placement of a
    /// repeat is checked as well as its count.
    const SINGLE: [Self; 9] = [
        Self::Languages,
        Self::Participants,
        Self::Types,
        Self::Media,
        Self::Videos,
        Self::Pid,
        Self::Utf8,
        Self::Begin,
        Self::End,
    ];

    const REQUIRED_PREAMBLE: [Self; 3] = [Self::Begin, Self::Languages, Self::Participants];

    const fn for_kind(kind: HeaderKind) -> Option<Self> {
        match kind {
            HeaderKind::Fixed(fixed) => match fixed {
                FixedKind::Utf8 => Some(Self::Utf8),
                FixedKind::Begin => Some(Self::Begin),
                FixedKind::End => Some(Self::End),
                FixedKind::Languages => Some(Self::Languages),
                FixedKind::Participants => Some(Self::Participants),
                FixedKind::Id | FixedKind::NewEpisode | FixedKind::Blank => None,
            },
            HeaderKind::Plain(PlainKind::Structured(structured)) => match structured {
                StructuredKind::Types => Some(Self::Types),
                StructuredKind::Media => Some(Self::Media),
                StructuredKind::Comment | StructuredKind::Options | StructuredKind::Page => None,
            },
            HeaderKind::Plain(PlainKind::Text(TextKind::Videos)) => Some(Self::Videos),
            HeaderKind::Plain(PlainKind::Text(TextKind::Pid)) => Some(Self::Pid),
            HeaderKind::Plain(PlainKind::Text(_) | PlainKind::Gem(_))
            | HeaderKind::Qualified(_)
            | HeaderKind::Unknown => None,
        }
    }

    const fn kind(self) -> HeaderKind {
        match self {
            Self::Utf8 => HeaderKind::Fixed(FixedKind::Utf8),
            Self::Begin => HeaderKind::Fixed(FixedKind::Begin),
            Self::End => HeaderKind::Fixed(FixedKind::End),
            Self::Languages => HeaderKind::Fixed(FixedKind::Languages),
            Self::Participants => PARTICIPANTS,
            Self::Types => HeaderKind::Plain(PlainKind::Structured(StructuredKind::Types)),
            Self::Media => HeaderKind::Plain(PlainKind::Structured(StructuredKind::Media)),
            Self::Videos => HeaderKind::Plain(PlainKind::Text(TextKind::Videos)),
            Self::Pid => HeaderKind::Plain(PlainKind::Text(TextKind::Pid)),
        }
    }
}

/// Whether a header of `kind` has a checked file-level presence or
/// uniqueness slot, so a second one would be reported.
pub(crate) const fn counted_once(kind: HeaderKind) -> bool {
    PrologueSlot::for_kind(kind).is_some()
}

/// Each checked header owns a single occurrence state in this pass.
#[derive(Default)]
struct PrologueSlots([Occurrences; PrologueSlot::End as usize + 1]);

enum RecordedHeader {
    CheckPlacement,
    DuplicateSingleton,
}

impl PrologueSlots {
    const fn record(&mut self, kind: HeaderKind, span: crate::Location) -> RecordedHeader {
        let Some(slot) = PrologueSlot::for_kind(kind) else {
            return RecordedHeader::CheckPlacement;
        };
        let occurrences = &mut self.0[slot as usize];
        let recorded = match (slot, *occurrences) {
            (PrologueSlot::Participants, _) | (_, Occurrences::Absent) => {
                RecordedHeader::CheckPlacement
            }
            (_, Occurrences::Once | Occurrences::Repeated { .. }) => {
                RecordedHeader::DuplicateSingleton
            }
        };
        occurrences.record(span);
        recorded
    }

    const fn get(&self, slot: PrologueSlot) -> Occurrences {
        self.0[slot as usize]
    }

    const fn is_absent(&self, slot: PrologueSlot) -> bool {
        matches!(self.get(slot), Occurrences::Absent)
    }

    fn report_cardinality(self, end_offset: usize, errors: &impl ErrorSink) {
        for slot in PrologueSlot::SINGLE {
            if let Occurrences::Repeated {
                count,
                first_repeat: span,
            } = self.get(slot)
            {
                let name = slot.kind().label();
                let err = ParseError::new(
                ErrorCode::DuplicateHeader,
                DiagnosticLocation::from(span),
                ErrorContext::new(name, crate::Span::new(0, name.len()), name),
                format!(
                    "Duplicate @{name} header: found {count} occurrences, but only one is allowed"
                ),
            )
            .with_suggestion(format!(
                "Remove the extra @{name} headers so only one remains"
            ));
                errors.report(err);
            }
        }

        // Missing-header errors point at the end of the file.
        let eof_offset = end_offset;

        for required in PrologueSlot::REQUIRED_PREAMBLE {
            if self.is_absent(required) {
                let label = required.kind().label();
                errors.report(
                    ParseError::new(
                        ErrorCode::MissingRequiredHeader,
                        DiagnosticLocation::at_offset(eof_offset),
                        ErrorContext::new("", crate::Span::new(0, 0), ""),
                        format!("Missing required @{label} header in file preamble"),
                    )
                    .with_suggestion(format!(
                        "Add an @{label} line to the file header section (before any utterances)"
                    )),
                );
            }
        }

        // E503: @UTF8 must be present (spec requires it as the first line).
        if self.is_absent(PrologueSlot::Utf8) {
            errors.report(
                ParseError::new(
                    ErrorCode::MissingUTF8Header,
                    DiagnosticLocation::at_offset(eof_offset),
                    ErrorContext::new("", crate::Span::new(0, 0), ""),
                    "Missing @UTF8 header: every CHAT file must declare its encoding",
                )
                .with_suggestion("Add @UTF8 as the very first line of the file"),
            );
        }

        if self.is_absent(PrologueSlot::End) {
            errors.report(
                ParseError::new(
                    ErrorCode::MissingEndHeader,
                    DiagnosticLocation::at_offset(eof_offset),
                    ErrorContext::new("", crate::Span::new(0, 0), ""),
                    "Missing @End header at end of file",
                )
                .with_suggestion("Add @End as the last line of the file"),
            );
        }
    }
}

/// Returns a gem label as `&str`, or `""` for unlabeled gems.
fn label_or_empty(label: Option<&str>) -> &str {
    // DEFAULT: Unlabeled gems are represented by an empty label string.
    label.unwrap_or_default()
}

/// Internal function: validate headers collection with `ErrorSink`
///
/// A missing header is reported at the supplied end offset. Source-aware
/// callers have actual EOF; a detached model supplies its last known boundary.
pub(crate) fn check_headers<'source>(
    headers: &ObservedHeaders<'source>,
    errors: &impl ErrorSink,
    end_offset: usize,
    participants: ParticipantHeaders<'source>,
    mut on_id: impl FnMut(&IdReference<'source>),
) {
    let mut header_counts = PrologueSlots::default();
    let mut speakers = HeaderSpeakers::default();
    let mut gems = HeaderGems::new();
    let mut cursor = PrologueCursor::BeforeParticipants(None);
    let mut order = HeaderOrderFindings::default();
    let mut prefix = OpeningPrefix::Begin;
    let mut boundary = BeginBoundary::Opening;

    for (region, header, span) in headers.regions() {
        let kind = header.kind();
        if matches!(
            header_counts.record(kind, span),
            RecordedHeader::CheckPlacement
        ) {
            boundary = boundary.observe(kind, span, &mut order.placement);
            match region {
                HeaderRegion::Preamble => {
                    prefix = prefix.observe(kind, span);
                    cursor = cursor.observe(kind, span, &mut order);
                }
                HeaderRegion::Body => order.placement.extend(body_finding(kind, span)),
            }
        }

        if let Header::Participants { entries } = header {
            speakers.declare(entries, span);
        }
        gems.observe(header, span);
    }

    let prefix_finding = if PrologueSlot::REQUIRED_PREAMBLE
        .into_iter()
        .all(|slot| !header_counts.is_absent(slot))
    {
        prefix.into_finding()
    } else {
        None
    };
    header_counts.report_cardinality(end_offset, errors);
    if let Some(finding) = prefix_finding {
        errors.report(finding);
    }
    order.report(errors);

    let join_findings = participants.observe_ids(|reference| {
        speakers.observe(&reference);
        on_id(&reference);
    });
    speakers.report(errors);
    gems.report(errors);
    errors.report_vec(join_findings);
}

/// The kind of an `@Options` line.
///
/// Ordering rules are about which header LINE sits where, so they match on
/// [`Header::kind`]: a header written with nothing after its colon
/// (`Header::EmptyContent`, already refused by E553) has its header's kind
/// and still occupies its header's position, and an unadmitted declaration
/// has its declaration's kind. Treating either as some other header would
/// add a spurious ordering error to the one real defect.
const OPTIONS: HeaderKind = HeaderKind::Plain(PlainKind::Structured(StructuredKind::Options));
const PARTICIPANTS: HeaderKind = HeaderKind::Fixed(FixedKind::Participants);
const ID: HeaderKind = HeaderKind::Fixed(FixedKind::Id);

/// Position of the next header relative to the authored @Participants line.
/// Recovered declarations still occupy their authored position.
enum PrologueCursor {
    BeforeParticipants(Option<HeaderKind>),
    AfterParticipants(HeaderKind),
}

impl PrologueCursor {
    fn observe(
        self,
        kind: HeaderKind,
        span: crate::Location,
        findings: &mut HeaderOrderFindings,
    ) -> Self {
        let predecessor = match self {
            Self::BeforeParticipants(previous) => previous,
            Self::AfterParticipants(previous) => Some(previous),
        };
        if let HeaderKind::Qualified(qualified) = kind
            && !matches!(predecessor, Some(ID | HeaderKind::Qualified(_)))
        {
            let keyword = qualified.keyword();
            let keyword = keyword.as_str();
            findings.constant.push(
                ParseError::new(
                    ErrorCode::ConstantHeaderOutOfOrder,
                    DiagnosticLocation::from(span),
                    ErrorContext::new(keyword, crate::Span::new(0, keyword.len()), keyword),
                    format!(
                        "{keyword} must immediately follow the @ID block, before any changeable header"
                    ),
                )
                .with_suggestion(
                    "Move this header to directly after the @ID headers, before any @Comment, @Date, or other changeable header",
                ),
            );
        }

        match self {
            Self::BeforeParticipants(_) if kind == PARTICIPANTS => Self::AfterParticipants(kind),
            Self::BeforeParticipants(_) => Self::BeforeParticipants(Some(kind)),
            Self::AfterParticipants(previous) => {
                if kind == ID && !matches!(previous, PARTICIPANTS | OPTIONS | ID) {
                    findings.ids.push(
                        ParseError::new(
                            ErrorCode::IdHeaderOutOfOrder,
                            DiagnosticLocation::from(span),
                            ErrorContext::new("@ID", crate::Span::new(0, "@ID".len()), "@ID"),
                            "@ID must immediately follow @Participants / @Options (or another @ID), with no changeable header in between",
                        )
                        .with_suggestion(
                            "Move this @ID up to directly follow @Participants / @Options, before any @Comment or other changeable header",
                        ),
                    );
                }
                if kind == OPTIONS && previous != PARTICIPANTS {
                    findings.options.push(
                        ParseError::new(
                            ErrorCode::OptionsHeaderOutOfOrder,
                            DiagnosticLocation::from(span),
                            ErrorContext::new(
                                "@Options",
                                crate::Span::new(0, "@Options".len()),
                                "@Options",
                            ),
                            "@Options must immediately follow @Participants, before the @ID block or any other header",
                        )
                        .with_suggestion(
                            "Move this @Options up to directly follow @Participants, before any @ID or @Comment header",
                        ),
                    );
                }
                Self::AfterParticipants(kind)
            }
        }
    }
}

/// Retain findings in rule order for raw and admitted validation surfaces.
/// An in-order prologue allocates no finding buffers.
#[derive(Default)]
struct HeaderOrderFindings {
    placement: Vec<ParseError>,
    constant: Vec<ParseError>,
    ids: Vec<ParseError>,
    options: Vec<ParseError>,
}

impl HeaderOrderFindings {
    fn report(self, errors: &impl ErrorSink) {
        for error in self
            .placement
            .into_iter()
            .chain(self.constant)
            .chain(self.ids)
            .chain(self.options)
        {
            errors.report(error);
        }
    }
}

/// Structural findings from declarations and the completed ID relationships.
/// Only an unmatched written code needs a separate duplicate set.
#[derive(Default)]
struct HeaderSpeakers<'source> {
    unmatched_ids: HashSet<&'source str>,
    repeated_declarations: Vec<ParseError>,
    repeated_ids: Vec<ParseError>,
    undeclared_ids: Vec<ParseError>,
}

impl<'source> HeaderSpeakers<'source> {
    fn observe(&mut self, reference: &IdReference<'source>) {
        let speaker = reference.speaker();
        let (code, occurrence) = match speaker {
            IdSpeaker::Blank => return,
            IdSpeaker::Declared { entry, occurrence } => (entry.speaker_code.as_str(), occurrence),
            IdSpeaker::Undeclared(code) | IdSpeaker::Indeterminate(code) => {
                let code = code.as_str();
                let occurrence = if self.unmatched_ids.insert(code) {
                    IdOccurrence::First
                } else {
                    IdOccurrence::Repeated
                };
                (code, occurrence)
            }
        };
        let location = reference.location();
        if matches!(occurrence, IdOccurrence::Repeated) {
            self.repeated_ids.push(
                speaker_finding(
                    ErrorCode::DuplicateSpeakerDeclaration,
                    location,
                    code,
                    format!("Speaker '{code}' has more than one @ID header"),
                )
                .with_suggestion("Declare each speaker with exactly one @ID header"),
            );
        }
        if matches!(speaker, IdSpeaker::Undeclared(_)) {
            self.undeclared_ids.push(
                speaker_finding(
                    ErrorCode::SpeakerNotDefined,
                    location,
                    code,
                    format!(
                        "Speaker '{code}' referenced in @ID header but not declared in @Participants"
                    ),
                )
                .with_suggestion(format!(
                    "Add '{code}' to the @Participants line, or remove this @ID header"
                )),
            );
        }
    }

    fn declare(&mut self, entries: &ParticipantEntries, location: Location) {
        let mut seen = HashSet::new();
        for entry in entries {
            let code = entry.speaker_code.as_str();
            if !seen.insert(code) {
                self.repeated_declarations.push(
                    speaker_finding(
                        ErrorCode::DuplicateSpeakerDeclaration,
                        location,
                        code,
                        format!("Speaker '{code}' is declared more than once in @Participants"),
                    )
                    .with_suggestion("Declare each participant exactly once in @Participants"),
                );
            }
        }
    }

    fn report(self, errors: &impl ErrorSink) {
        for finding in self
            .repeated_declarations
            .into_iter()
            .chain(self.repeated_ids)
            .chain(self.undeclared_ids)
        {
            errors.report(finding);
        }
    }
}

fn speaker_finding(
    error: ErrorCode,
    location: Location,
    code: &str,
    message: String,
) -> ParseError {
    ParseError::new(
        error,
        DiagnosticLocation::from(location),
        ErrorContext::new(code, Span::new(0, code.len()), code),
        message,
    )
}

/// Retain the gem events from the structural pass. Consuming the state
/// finalizes all surviving scopes and determines the end-of-file findings.
struct HeaderGems<'source> {
    state: GemState<'source>,
    findings: Vec<ParseError>,
}

impl<'source> HeaderGems<'source> {
    fn new() -> Self {
        Self {
            state: GemState::new(),
            findings: Vec::new(),
        }
    }

    fn observe(&mut self, header: &'source Header, location: Location) {
        let Some(event) = self.state.observe(header, location) else {
            return;
        };
        match event {
            GemEvent::Closed(_) => {}
            GemEvent::Opened(opening) => {
                if let Some(prior) = opening.prior_same_label() {
                    let label = opening.label().map(crate::GemLabel::as_str);
                    let message = match label {
                        Some(label) => format!("Another @Bg with label '{label}' is still open"),
                        None => "Another unlabelled @Bg is still open".to_owned(),
                    };
                    self.findings.push(
                        ParseError::at_location(
                            ErrorCode::NestedBeginGem,
                            opening.location(),
                            message,
                        )
                        .with_label_at(prior, "Previous opening of the same gem")
                        .with_suggestion(
                            "Close the current gem before opening one with the same label",
                        ),
                    );
                }
                if let Some([first, second]) = opening.overlap() {
                    self.findings.push(
                        ParseError::at_location(
                            ErrorCode::TooManyOpenGems,
                            opening.location(),
                            "This @Bg opens another gem while at least two gem ranges are still open",
                        )
                        .with_label_at(first, "A gem range still open here")
                        .with_label_at(second, "Another gem range still open here")
                        .with_suggestion("Review the marked gem boundaries and leave at most two ranges open at once"),
                    );
                }
            }
            GemEvent::LazyInsideScope { label, location } => {
                let label_str = label_or_empty(label.map(crate::GemLabel::as_str));
                let err = ParseError::new(
                    ErrorCode::LazyGemInsideScope,
                    DiagnosticLocation::from(location),
                    ErrorContext::new("", crate::Span::new(0, 0), ""),
                    if label_str.is_empty() {
                        "@G (lazy gem) cannot appear inside @Bg/@Eg scope".to_string()
                    } else {
                        format!("@G:{label_str} (lazy gem) cannot appear inside @Bg/@Eg scope")
                    },
                )
                .with_suggestion(
                    "Move @G outside of @Bg/@Eg scope, or use @Bg/@Eg markers instead".to_string(),
                );
                self.findings.push(err);
            }
            GemEvent::UnmatchedEnd {
                label,
                location,
                reason,
            } => {
                let label_str = label_or_empty(label.map(crate::GemLabel::as_str));
                match reason {
                    GemEndFailure::NoOpenScope => {}
                    GemEndFailure::LabelMismatch => {
                        let err = ParseError::new(
                            ErrorCode::GemLabelMismatch,
                            DiagnosticLocation::from(location),
                            ErrorContext::new("", crate::Span::new(0, 0), ""),
                            if label_str.is_empty() {
                                "Gem label mismatch between @Bg/@Eg markers".to_string()
                            } else {
                                format!(
                                    "Gem label mismatch: @Eg:{label_str} does not match active @Bg scope"
                                )
                            },
                        );
                        self.findings.push(err);
                    }
                }
                let err = ParseError::new(
                    ErrorCode::UnmatchedEndGem,
                    DiagnosticLocation::from(location),
                    ErrorContext::new("", crate::Span::new(0, 0), ""),
                    if label_str.is_empty() {
                        "Unmatched @Eg (no matching @Bg)".to_string()
                    } else {
                        format!("Unmatched @Eg:{label_str} (no matching @Bg:{label_str})")
                    },
                )
                .with_suggestion(if label_str.is_empty() {
                    "Add a matching @Bg before this @Eg".to_string()
                } else {
                    format!("Add a matching @Bg:{label_str} before this @Eg:{label_str}")
                });
                self.findings.push(err);
            }
        }
    }

    fn report(self, errors: &impl ErrorSink) {
        errors.report_all(self.findings);

        for scope in self.state.finish() {
            let count = scope.count();
            let label_str = label_or_empty(scope.label());
            errors.report(
            ParseError::new(
                ErrorCode::UnmatchedBeginGem,
                DiagnosticLocation::from(scope.first()),
                ErrorContext::new("", crate::Span::new(0, 0), ""),
                if label_str.is_empty() {
                    format!("Unmatched @Bg: {count} @Bg without matching @Eg")
                } else {
                    format!(
                        "Unmatched @Bg:{label_str}: {count} @Bg:{label_str} without matching @Eg:{label_str}"
                    )
                },
            )
            .with_suggestion(if label_str.is_empty() {
                format!("Add {count} matching @Eg marker(s)")
            } else {
                format!("Add {count} matching @Eg:{label_str} marker(s)")
            }),
        );
        }
    }
}
