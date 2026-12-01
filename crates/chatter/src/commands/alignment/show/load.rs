//! Load, parse, and pre-validate input for alignment visualization.
//!
//! Reads the file, parses via [`TreeSitterParser`], and runs
//! [`validate_with_alignment`](talkbank_model::ChatFile::validate_with_alignment)
//! to populate the `AlignmentSet` on each utterance. The resulting
//! [`AlignmentContext`] bundles the parsed `ChatFile`, source text, and any
//! validation errors so the renderer can display aligned tiers alongside
//! diagnostics.

use std::fs;
use std::path::PathBuf;

use talkbank_model::LenientChatFile;
use talkbank_model::{ErrorCollector, ParseError};
use talkbank_parser::TreeSitterParser;

/// Parsed transcript, original text, and validation diagnostics for rendering.
pub(super) struct AlignmentContext {
    pub content: String,
    /// The parse's model, read-only: it may hold recovered content.
    pub chat_file: LenientChatFile,
    pub validation_errors: Vec<ParseError>,
}

/// Read, parse, and validate a transcript before showing tier alignments.
///
/// This function mirrors the CLI’s validation path (including `%mor/%gra/%pho` alignment) so the rendered
/// output is grounded in the structured CHAT rules described in the manual. It writes the original text,
/// the parsed `ChatFile`, and any validation errors into an `AlignmentContext` so the caller can highlight
/// misalignments exactly where the main-tier content differs from the dependent tiers.
///
/// A parse that produced diagnostics but still built a model (a healthy
/// region alongside a malformed one) is not an error here: the parse
/// diagnostics are folded into `validation_errors` alongside the
/// alignment-validation errors, and the caller still gets a
/// read-only model to render, healthy utterances included. Only a document
/// that could not build a model at all
/// ([`talkbank_parser::ParseProduct::Unbuildable`]) is a hard `Err`.
pub(super) fn load_alignment_context(input: &PathBuf) -> Result<AlignmentContext, String> {
    let stored = talkbank_transform::paths::StoredTranscript::resolve(input).map_err(|error| {
        format!(
            "Cannot resolve transcript name {}: {error}",
            input.display()
        )
    })?;
    // Read file
    let content =
        fs::read_to_string(input).map_err(|e| format!("Error reading file {:?}: {}", input, e))?;

    // Parse file
    let parser = TreeSitterParser::new().map_err(|e| format!("Error creating parser: {}", e))?;

    let (mut chat_file, mut validation_errors) = match parser.parse_chat_file(&content) {
        talkbank_parser::ParseProduct::Built { file, diagnostics } => (file, diagnostics),
        talkbank_parser::ParseProduct::Unbuildable { diagnostics } => {
            return Err(format!(
                "Error parsing file {:?}: {}",
                input,
                talkbank_model::ParseErrors::from(diagnostics)
            ));
        }
    };

    // Compute alignments for all utterances and report validation issues,
    // appended after the parse diagnostics collected above.
    let errors = ErrorCollector::new();
    // The stored basename, not an argument spelling or a whole path, supplies
    // the media-name comparison. Resolution failure was refused at ingress.
    chat_file.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        stored.name(),
    );
    validation_errors.extend(errors.into_vec());

    Ok(AlignmentContext {
        content,
        chat_file,
        validation_errors,
    })
}
