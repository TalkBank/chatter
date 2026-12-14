//! CHAT text formatting for TUI messages.
//!
//! Bridges [`ChatTextProcessor`] from `talkbank-model` into `ratatui` styled
//! spans for a diagnostic's message, which may quote CHAT with tabs, bullets
//! (`\x15` shown as `•`) and underline markers. Source snippets do not come
//! through here: they are already the model's display projection
//! (`DiagnosticContext::lines`), drawn as they are.

use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use talkbank_model::chat_formatting::{ChatTextProcessor, DisplayEvent};

/// Process CHAT formatted text for display (error messages, etc.).
///
/// Handles tabs, bullets, and underline markers, returning styled spans.
pub fn process_text_for_display(text: &str) -> Vec<Span<'static>> {
    let mut processor = ChatTextProcessor::new(text);
    let mut spans = Vec::new();
    let mut current_text = String::new();

    // A marker event arrives after the processor has already changed its
    // underline state, so the text gathered before it has the style the
    // marker ends: plain before a begin marker, underlined before an end one.
    let mut flush = |text: &mut String, underlined: bool| {
        if !text.is_empty() {
            let content = std::mem::take(text);
            spans.push(if underlined {
                Span::styled(content, Style::default().add_modifier(Modifier::UNDERLINED))
            } else {
                Span::raw(content)
            });
        }
    };

    while let Some(event) = processor.next_event() {
        match event {
            DisplayEvent::Char(ch) => current_text.push(ch),
            DisplayEvent::TabSpaces(n) => current_text.extend(std::iter::repeat_n(' ', n)),
            DisplayEvent::Bullet => current_text.push('•'),
            DisplayEvent::UnderlineBegin => flush(&mut current_text, false),
            DisplayEvent::UnderlineEnd => flush(&mut current_text, true),
        }
    }

    // The text after the last marker has the processor's current state.
    flush(&mut current_text, processor.is_underlined());

    // Return at least one span
    if spans.is_empty() {
        vec![Span::raw(String::new())]
    } else {
        spans
    }
}
