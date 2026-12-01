//! Normalize command - convert CHAT to canonical format.
//!
//! This command parses and fully validates a transcript (alignment included)
//! using `talkbank-transform`, then writes its canonical CHAT form. Only a
//! valid transcript is written: an invalid one gets its diagnostics and no
//! output. It is used by tooling that needs normalized output for downstream
//! processing.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use std::path::PathBuf;
use tracing::{Level, debug, info, span, warn};

use super::publication;

/// Normalize a CHAT file to the canonical format defined by the CHAT File Format and Header sections.
///
/// The command parses the transcript, validates it fully (its edit is the
/// identity, so validation is of the transcript as written), and emits a
/// canonical form where lines, headers, and formatting match the manual.
/// A file that does not validate is reported with its diagnostics and
/// nothing is written.
pub fn normalize_chat(
    input: &PathBuf,
    output: Option<&PathBuf>,
) -> crate::exit_codes::CommandResult {
    let _span = span!(Level::INFO, "normalize_chat", input = %input.display()).entered();
    info!("Normalizing CHAT file to canonical format");

    // Read CHAT file
    let content = {
        let _span = span!(Level::DEBUG, "read_file").entered();
        match publication::SourceSnapshot::read(input) {
            Ok(c) => {
                debug!("Read {} bytes from file", c.text().len());
                c
            }
            Err(e) => {
                warn!("Failed to read file: {}", e);
                eprintln!("Error reading file {:?}: {}", input, e);
                return Err(crate::exit_codes::ReportedFailure::Input.into());
            }
        }
    };

    // Parse, validate fully and normalize; only a valid transcript comes back.
    let canonical_chat = {
        let _span = span!(Level::DEBUG, "pipeline").entered();
        match content.normalize(output.map(PathBuf::as_path)) {
            Ok(chat_str) => {
                debug!("Pipeline successful, {} bytes", chat_str.text().len());
                info!("✓ Validation passed");
                eprintln!("✓ Validation passed");
                chat_str
            }
            Err(e) => {
                crate::output::report_pipeline_failure(input, content.text(), &e);
                return Err(crate::exit_codes::ReportedFailure::Input.into());
            }
        }
    };

    // The completed normalization retains its source snapshot and rewrite proof
    // through either output rendering or consuming filesystem publication.
    if let Some(output_path) = output {
        let _span = span!(Level::DEBUG, "write_output").entered();
        let published = match canonical_chat.publish(output_path) {
            Ok(published) => published,
            Err(e) => {
                warn!("Failed to publish output: {}", e);
                eprintln!("Error writing CHAT to {:?}: {}", output_path, e);
                return Err(crate::exit_codes::ReportedFailure::Input.into());
            }
        };
        info!(
            "Normalized {} to {}",
            input.display(),
            published.path().display()
        );
        eprintln!(
            "✓ Normalized {} to {}",
            input.display(),
            published.path().display()
        );
    } else {
        out!("{}", canonical_chat.text());
    }
    Ok(())
}
