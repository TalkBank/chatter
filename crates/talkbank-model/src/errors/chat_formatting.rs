//! CHAT text normalization for diagnostic rendering.
//!
//! This module converts raw CHAT lines into display-friendly text while keeping
//! offset mappings so diagnostics can still point to the right source region.
//!
//! Normalization rules:
//! - Tabs expand to spaces at 8-column tab stops, counted from the start of
//!   each line, in characters.
//! - Media bullet delimiters (`\u{0015}`) render as `•`.
//! - Underline control-marker pairs are removed from plain output.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Special_Markers>

/// Columns between tab stops in displayed CHAT.
const TAB_STOP: usize = 8;

/// Stateful processor that yields display events from CHAT control text.
///
/// This iterator handles:
/// - Tab expansion to 8-column boundaries of the current line
/// - Bullet delimiter rendering (\u0015 -> '•')
/// - Underline marker tracking (\u0002\u0001 begin, \u0002\u0002 end)
///
/// Consumers can use this to build styled output (TUI) or plain text (miette).
pub struct ChatTextProcessor<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    char_pos: usize,    // Byte offset in original text
    display_pos: usize, // Byte offset in display output
    // Display column within the current line, in characters, for tab stops.
    // It restarts at every LF or CR: a tab stop belongs to its line, and the
    // window a snippet shows can span several lines (2026-12-10: every line
    // after the first was misaligned while this counted the whole window's
    // bytes).
    column: usize,
    is_underlined: bool, // Current underline state
}

/// A display event produced by [`ChatTextProcessor`] when processing CHAT text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayEvent {
    /// Regular character to display
    Char(char),
    /// Spaces from tab expansion (count)
    TabSpaces(usize),
    /// Bullet character
    Bullet,
    /// Start underlined region
    UnderlineBegin,
    /// End underlined region
    UnderlineEnd,
}

impl<'a> ChatTextProcessor<'a> {
    /// Create a new processor for the given CHAT text.
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        Self {
            chars: text.chars().peekable(),
            char_pos: 0,
            display_pos: 0,
            column: 0,
            is_underlined: false,
        }
    }

    /// Current byte offset in original text.
    #[must_use]
    pub const fn char_pos(&self) -> usize {
        self.char_pos
    }

    /// Current byte offset in display output.
    #[must_use]
    pub const fn display_pos(&self) -> usize {
        self.display_pos
    }

    /// Whether we're currently in an underlined region
    #[must_use]
    pub const fn is_underlined(&self) -> bool {
        self.is_underlined
    }

    /// Process the next CHAT character and return one normalized display event.
    ///
    /// Offsets exposed by [`Self::char_pos`] and [`Self::display_pos`] are
    /// advanced in UTF-8 bytes.
    pub fn next_event(&mut self) -> Option<DisplayEvent> {
        let ch = self.chars.next()?;
        let ch_len = ch.len_utf8();

        // Handle underline markers
        if ch == '\u{0002}'
            && let Some(&next_ch) = self.chars.peek()
        {
            if next_ch == '\u{0001}' {
                // UNDERLINE_BEGIN
                self.chars.next(); // consume \u{0001}
                self.char_pos += ch_len + next_ch.len_utf8();
                self.is_underlined = true;
                return Some(DisplayEvent::UnderlineBegin);
            } else if next_ch == '\u{0002}' {
                // UNDERLINE_END
                self.chars.next(); // consume second \u{0002}
                self.char_pos += ch_len + next_ch.len_utf8();
                self.is_underlined = false;
                return Some(DisplayEvent::UnderlineEnd);
            }
        }

        // Handle special characters
        let event = match ch {
            '\t' => {
                let spaces_to_add = TAB_STOP - (self.column % TAB_STOP);
                self.display_pos += spaces_to_add;
                self.column += spaces_to_add;
                DisplayEvent::TabSpaces(spaces_to_add)
            }
            '\u{0015}' => {
                self.display_pos += '•'.len_utf8();
                self.column += 1;
                DisplayEvent::Bullet
            }
            '\n' | '\r' => {
                self.display_pos += ch_len;
                self.column = 0;
                DisplayEvent::Char(ch)
            }
            _ => {
                self.display_pos += ch_len;
                self.column += 1;
                DisplayEvent::Char(ch)
            }
        };

        self.char_pos += ch_len;
        Some(event)
    }
}

/// Result of processing CHAT text for plain display.
///
/// Contains normalized display text and a mapping from original UTF-8 byte
/// offsets to display UTF-8 byte offsets.
pub struct PlainDisplayResult {
    /// Formatted text with tabs expanded, bullets rendered, markers removed
    text: String,
    /// Sorted post-origin `(original_byte_offset, display_byte_offset)` breakpoints.
    /// The origin is always `(0, 0)` by construction, not a stored sentinel;
    /// an empty table is the identity mapping.
    /// Use [`Self::map_offset`] to look up a display position.
    offset_map: Vec<(usize, usize)>,
}

/// Ordered UTF-8 endpoints produced by, and borrowed from, one display owner.
/// Only this module can construct the range; the lifetime keeps it from
/// outliving or being applied to a different display text.
pub(super) struct ProjectedDisplayRange<'a> {
    start: usize,
    end: usize,
    owner: std::marker::PhantomData<&'a str>,
}

impl ProjectedDisplayRange<'_> {
    pub(super) const fn start(&self) -> usize {
        self.start
    }

    pub(super) const fn end(&self) -> usize {
        self.end
    }

    /// Preserve an insertion point at the already admitted start boundary.
    pub(super) const fn collapsed(mut self) -> Self {
        self.end = self.start;
        self
    }
}

impl PlainDisplayResult {
    /// Keep raw display text and its identity offset map under the same owner.
    pub(crate) fn unformatted(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            offset_map: Vec::new(),
        }
    }

    /// Display text whose byte coordinates are owned by this mapping.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Consume the mapping when transferring its display text to a diagnostic.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }

    /// Map one original byte offset to the corresponding display byte offset.
    ///
    /// Uses binary search on the breakpoint table built during processing.
    #[must_use]
    pub fn map_offset(&self, original: usize) -> usize {
        match self
            .offset_map
            .binary_search_by_key(&original, |&(orig, _)| orig)
        {
            Ok(i) => self.offset_map[i].1,
            Err(0) => original,
            Err(i) => {
                // Interpolate linearly between breakpoints.
                let (prev_orig, prev_disp) = self.offset_map[i - 1];
                prev_disp + (original - prev_orig)
            }
        }
    }

    /// Map a span to valid UTF-8 boundaries within the owned display text.
    /// A collapsed span highlights the next complete character when available;
    /// empty text and end-of-text locations remain zero-width insertion points.
    #[must_use]
    pub fn map_span(&self, start: usize, end: usize) -> (usize, usize) {
        let projected = self.project_range(start, end);
        (projected.start, projected.end)
    }

    /// Retain the range invariant for internal diagnostic construction.
    pub(super) fn project_range(&self, start: usize, end: usize) -> ProjectedDisplayRange<'_> {
        // The final event records source EOF. With no events, this is an
        // identity map and the owned display supplies the same extent.
        // Bound source coordinates before interpolation, not after arithmetic
        // on an arbitrary caller-supplied usize.
        let source_end = self
            .offset_map
            .last()
            .map_or(self.text.len(), |&(original, _)| original);
        let start = start.min(source_end);
        let end = end.min(source_end);
        let ds = self
            .text
            .floor_char_boundary(self.map_offset(start).min(self.text.len()));
        let de = self
            .text
            .ceil_char_boundary(self.map_offset(end).min(self.text.len()));
        let de = if de <= ds {
            self.text[ds..]
                .chars()
                .next()
                .map_or(ds, |ch| ds + ch.len_utf8())
        } else {
            de
        };
        ProjectedDisplayRange {
            start: ds,
            end: de,
            owner: std::marker::PhantomData,
        }
    }
}

/// Process CHAT text into normalized display text and a reusable byte-offset map.
///
/// Single pass: builds output text and records offset breakpoints.
#[must_use]
pub fn process_for_plain_display_mapped(text: &str) -> PlainDisplayResult {
    let mut processor = ChatTextProcessor::new(text);
    let mut display = String::with_capacity(text.len() * 2);
    let mut offset_map: Vec<(usize, usize)> = Vec::new();

    while let Some(event) = processor.next_event() {
        let char_pos = processor.char_pos();
        let display_pos = processor.display_pos();

        match event {
            DisplayEvent::Char(ch) => display.push(ch),
            DisplayEvent::TabSpaces(n) => {
                for _ in 0..n {
                    display.push(' ');
                }
            }
            DisplayEvent::Bullet => display.push('•'),
            DisplayEvent::UnderlineBegin | DisplayEvent::UnderlineEnd => {
                // Don't add anything to plain text, but record the position
                // shift (original bytes consumed, display position unchanged)
            }
        }

        // Record breakpoint whenever char_pos and display_pos diverge from
        // a simple 1:1 mapping (tabs, markers, bullets change the ratio)
        offset_map.push((char_pos, display_pos));
    }

    // Every event consumes at least one source byte, so these post-origin
    // positions are strictly increasing without a deduplication pass.

    PlainDisplayResult {
        text: display,
        offset_map,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests processor tabs.
    /// Guards: Tab expansion advances display columns to the next eight-column stop.
    /// Kind: wire
    /// Not a type: The borrowed processor owns its cursor and underline state and emits closed
    ///   display events. Actual a-tab-b bytes must produce seven spaces after the first character.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_processor_tabs() {
        let mut proc = ChatTextProcessor::new("a\tb");

        assert_eq!(proc.next_event(), Some(DisplayEvent::Char('a')));
        assert_eq!(proc.display_pos(), 1);

        assert_eq!(proc.next_event(), Some(DisplayEvent::TabSpaces(7))); // 8 - 1 = 7
        assert_eq!(proc.display_pos(), 8);

        assert_eq!(proc.next_event(), Some(DisplayEvent::Char('b')));
        assert_eq!(proc.display_pos(), 9);
    }

    /// Guards: A tab stop belongs to its own line. In a snippet window that
    ///   spans lines, `*CHI:<tab>` on the second line expands to the same
    ///   three spaces it gets on the first, so E705's main tier and dependent
    ///   tier stay aligned (before 2026-12-10 the stop counted the whole
    ///   window's bytes and every later line drifted).
    /// Kind: wire
    /// Not a type: The column is private processor state reset by the line
    ///   terminators the processor reads; the claim is the expansion rule on
    ///   actual LF, CRLF and CR bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn tab_stops_restart_at_every_line_terminator() {
        for text in [
            "*CHI:\ta\n%mor:\tb",
            "*CHI:\ta\r\n%mor:\tb",
            "*CHI:\ta\r%mor:\tb",
        ] {
            let tabs: Vec<_> = std::iter::from_fn({
                let mut proc = ChatTextProcessor::new(text);
                move || proc.next_event()
            })
            .filter(|event| matches!(event, DisplayEvent::TabSpaces(_)))
            .collect();
            assert_eq!(
                tabs,
                [DisplayEvent::TabSpaces(3), DisplayEvent::TabSpaces(3)],
                "{text:?}"
            );
        }
    }

    /// Tests processor bullet.
    /// Guards: The NAK byte becomes a structural bullet display event.
    /// Kind: wire
    /// Not a type: The borrowed processor owns its cursor and underline state and emits closed
    ///   display events. Actual a-NAK-b bytes must preserve surrounding characters and classify the
    ///   delimiter separately.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_processor_bullet() {
        let mut proc = ChatTextProcessor::new("a\u{0015}b");

        assert_eq!(proc.next_event(), Some(DisplayEvent::Char('a')));
        assert_eq!(proc.next_event(), Some(DisplayEvent::Bullet));
        assert_eq!(proc.next_event(), Some(DisplayEvent::Char('b')));
    }

    /// Tests processor underline.
    /// Guards: Underline control pairs update state around the enclosed character.
    /// Kind: wire
    /// Not a type: The borrowed processor owns its cursor and underline state and emits closed
    ///   display events. The exact two-byte begin and end sequences must bracket only b in the
    ///   event stream.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_processor_underline() {
        let mut proc = ChatTextProcessor::new("a\u{0002}\u{0001}b\u{0002}\u{0002}c");

        assert_eq!(proc.next_event(), Some(DisplayEvent::Char('a')));
        assert!(!proc.is_underlined());

        assert_eq!(proc.next_event(), Some(DisplayEvent::UnderlineBegin));
        assert!(proc.is_underlined());

        assert_eq!(proc.next_event(), Some(DisplayEvent::Char('b')));
        assert!(proc.is_underlined());

        assert_eq!(proc.next_event(), Some(DisplayEvent::UnderlineEnd));
        assert!(!proc.is_underlined());

        assert_eq!(proc.next_event(), Some(DisplayEvent::Char('c')));
        assert!(!proc.is_underlined());
    }
}
