//! Error rendering functions using miette
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use miette::{GraphicalReportHandler, GraphicalTheme, Report};
use talkbank_model::SourceDiagnostic;

/// Both display forms of one projected diagnostic. The ANSI form is
/// present by construction for consumers that convert it to HTML.
pub struct RenderedDiagnostic {
    /// Original evidence and its checked presentation or explicit refusal.
    pub error: SourceDiagnostic,
    /// Display text using the installed miette handler.
    pub text: String,
    /// Forced-ANSI text.
    pub ansi: String,
}

/// Stream console reports from one source index. Each completed projection
/// moves into miette, which owns it until its text has been formatted.
pub fn render_text_diagnostics(
    findings: impl Iterator<Item = SourceDiagnostic>,
) -> impl Iterator<Item = String> {
    findings.map(render_text)
}

/// Produce the two display forms from the same source projection. The
/// consumer receives the checked evidence needed for navigation.
pub fn render_text_and_ansi_diagnostics(
    findings: impl Iterator<Item = SourceDiagnostic>,
) -> impl Iterator<Item = RenderedDiagnostic> {
    findings.map(|error| RenderedDiagnostic {
        text: render_text(error.clone()),
        ansi: render_error_with_miette(&error),
        error,
    })
}

fn render_text(error: SourceDiagnostic) -> String {
    format!("{:?}", Report::new(error))
}

/// Render an already checked diagnostic. Reusing it is safe and idempotent.
/// A failed graphical render discards its partial output before returning the
/// diagnostic's plain message.
pub fn render_error_with_miette(error: &SourceDiagnostic) -> String {
    let mut output = String::new();
    let handler = GraphicalReportHandler::new_themed(GraphicalTheme::unicode())
        .with_links(false)
        .with_footer(String::new());

    match handler.render_report(&mut output, error) {
        Ok(()) => output,
        Err(_) => error.to_string(),
    }
}
