//! Label-scoped gem transitions shared by validation and source navigation.

use indexmap::{IndexMap, map::Entry};

use super::{GemLabel, Header};
use crate::Location;

/// Why an end marker has no matching open begin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemEndFailure {
    /// No label has an open scope.
    NoOpenScope,
    /// Other labels remain open, but this label does not.
    LabelMismatch,
}

/// A same-label begin/end pair, produced only by the gem transition owner.
/// Pairing does not certify that the surrounding header sequence is valid.
#[derive(Debug)]
pub struct GemPair<'a> {
    label: Option<&'a GemLabel>,
    begin: Location,
    end: Location,
}

impl<'a> GemPair<'a> {
    /// The authored label, or an unlabeled scope.
    #[must_use]
    pub const fn label(&self) -> Option<&'a GemLabel> {
        self.label
    }
    /// Location of the matched begin, including explicit absence of geometry.
    #[must_use]
    pub const fn begin(&self) -> Location {
        self.begin
    }
    /// Location of the matching end.
    #[must_use]
    pub const fn end(&self) -> Location {
        self.end
    }
}

/// A gem opening and the live ranges it encountered before insertion.
#[derive(Debug)]
pub struct GemBegin<'a> {
    label: Option<&'a GemLabel>,
    location: Location,
    prior_same_label: Option<Location>,
    overlap: Option<[Location; 2]>,
}

impl<'a> GemBegin<'a> {
    /// Authored label, if present.
    #[must_use]
    pub const fn label(&self) -> Option<&'a GemLabel> {
        self.label
    }

    /// Location of this opening.
    #[must_use]
    pub const fn location(&self) -> Location {
        self.location
    }

    /// Previous still-open begin of the same label, including a bare begin.
    #[must_use]
    pub const fn prior_same_label(&self) -> Option<Location> {
        self.prior_same_label
    }

    /// Two still-open ranges that make this opening exceed the limit.
    #[must_use]
    pub const fn overlap(&self) -> Option<[Location; 2]> {
        self.overlap
    }
}

/// One observed gem transition. Nongem headers produce no event.
#[derive(Debug)]
pub enum GemEvent<'a> {
    /// A begin opened, retaining witnesses for any violated limits.
    Opened(GemBegin<'a>),
    /// The most recent begin for this label closed.
    Closed(GemPair<'a>),
    /// An end did not match any open begin of the same label.
    UnmatchedEnd {
        /// Label sought by the end marker.
        label: Option<&'a GemLabel>,
        /// Location of the unmatched end.
        location: Location,
        /// Whether another label remains active.
        reason: GemEndFailure,
    },
    /// A lazy marker occurred while a paired scope was open.
    LazyInsideScope {
        /// Authored label of the lazy marker.
        label: Option<&'a GemLabel>,
        /// Location of the lazy marker.
        location: Location,
    },
}

/// One or more outstanding begins. A final close removes this state.
struct OpenGemScope {
    first: Location,
    repeated: Vec<Location>,
}

impl OpenGemScope {
    fn locations(&self) -> impl Iterator<Item = Location> + '_ {
        std::iter::once(self.first).chain(self.repeated.iter().copied())
    }
}

/// Outstanding begins after the consuming end-of-input transition.
pub struct UnclosedGem<'a> {
    label: Option<&'a str>,
    scope: OpenGemScope,
}

impl<'a> UnclosedGem<'a> {
    /// The authored label, or an unlabeled scope.
    #[must_use]
    pub const fn label(&self) -> Option<&'a str> {
        self.label
    }
    /// The earliest still-open begin for this label.
    #[must_use]
    pub const fn first(&self) -> Location {
        self.scope.first
    }
    /// Number of still-open begins; always at least one.
    #[must_use]
    pub fn count(&self) -> usize {
        1 + self.scope.repeated.len()
    }
}

/// Incremental label-scoped gem pairing. Different labels may overlap;
/// repeated begins for one label close in reverse opening order.
#[derive(Default)]
pub struct GemState<'a> {
    open: IndexMap<Option<&'a str>, OpenGemScope>,
}

impl<'a> GemState<'a> {
    /// Start with no open scopes.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe an authored header. Unlocated markers still participate in
    /// pairing and diagnostic decisions; location only controls presentation.
    pub fn observe(&mut self, header: &'a Header, location: Location) -> Option<GemEvent<'a>> {
        match header {
            Header::BeginGem { label } => {
                let label = label.as_ref();
                let key = label.map(crate::GemLabel::as_str);
                // Two live locations prove the limit. A dense map bounds the
                // work to those two observations even after many removals.
                let overlap = {
                    let mut active = self.open.values().flat_map(OpenGemScope::locations);
                    active.next().zip(active.next()).map(|(a, b)| [a, b])
                };
                let prior_same_label = match self.open.entry(key) {
                    Entry::Vacant(entry) => {
                        entry.insert(OpenGemScope {
                            first: location,
                            repeated: Vec::new(),
                        });
                        None
                    }
                    Entry::Occupied(mut entry) => {
                        let scope = entry.get_mut();
                        let prior = scope.repeated.last().copied().unwrap_or(scope.first);
                        scope.repeated.push(location);
                        Some(prior)
                    }
                };
                Some(GemEvent::Opened(GemBegin {
                    label,
                    location,
                    prior_same_label,
                    overlap,
                }))
            }
            Header::EndGem { label } => {
                let key = label.as_ref().map(crate::GemLabel::as_str);
                let no_open_scope = self.open.is_empty();
                match self.open.entry(key) {
                    Entry::Occupied(mut entry) => {
                        let begin = match entry.get_mut().repeated.pop() {
                            Some(location) => location,
                            None => entry.swap_remove().first,
                        };
                        Some(GemEvent::Closed(GemPair {
                            label: label.as_ref(),
                            begin,
                            end: location,
                        }))
                    }
                    Entry::Vacant(_) => Some(GemEvent::UnmatchedEnd {
                        label: label.as_ref(),
                        location,
                        reason: if no_open_scope {
                            GemEndFailure::NoOpenScope
                        } else {
                            GemEndFailure::LabelMismatch
                        },
                    }),
                }
            }
            Header::LazyGem { label } if !self.open.is_empty() => Some(GemEvent::LazyInsideScope {
                label: label.as_ref(),
                location,
            }),
            Header::Utf8
            | Header::Begin
            | Header::End
            | Header::Languages { .. }
            | Header::UnparsedLanguages(_)
            | Header::UnparsedParticipants(_)
            | Header::UnparsedID(_)
            | Header::Participants { .. }
            | Header::ID(_)
            | Header::EmptyContent(_)
            | Header::Date { .. }
            | Header::Comment { .. }
            | Header::Pid { .. }
            | Header::Media(_)
            | Header::Situation { .. }
            | Header::Types(_)
            | Header::LazyGem { .. }
            | Header::Font { .. }
            | Header::Window { .. }
            | Header::ColorWords { .. }
            | Header::Number { .. }
            | Header::RecordingQuality { .. }
            | Header::Transcription { .. }
            | Header::NewEpisode
            | Header::TapeLocation { .. }
            | Header::TimeDuration { .. }
            | Header::TimeStart { .. }
            | Header::Location { .. }
            | Header::RoomLayout { .. }
            | Header::Birth { .. }
            | Header::Birthplace { .. }
            | Header::L1Of { .. }
            | Header::Blank
            | Header::Transcriber { .. }
            | Header::Warning { .. }
            | Header::Unknown { .. }
            | Header::Activities { .. }
            | Header::Bck { .. }
            | Header::Options { .. }
            | Header::Page { .. }
            | Header::Videos { .. }
            | Header::T { .. } => None,
        }
    }

    /// Finish observation, consuming the live state and exposing only nonempty
    /// outstanding scopes. No zero-count entry survives the final close.
    pub fn finish(self) -> impl Iterator<Item = UnclosedGem<'a>> {
        self.open
            .into_iter()
            .map(|(label, scope)| UnclosedGem { label, scope })
    }
}
