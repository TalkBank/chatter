//! `chatter experimental transform redact`, protected-corpus redaction.

use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use talkbank_transform::redact::{SanitizationPolicy, SanitizedDocument, SourceSanitizationError};
use talkbank_transform::report_destination::{ReportDestinationError, StagedReportDestination};

use super::*;

/// Sanitize a single CHAT file and write the result to `output_path` (or
/// stdout when `None`).
///
/// Implements `chatter experimental transform redact`. Runs the strict sanitization
/// policy from `talkbank-transform::redact`. See the book's sanitizer guide
/// for the retained metadata and manual privacy-review boundary.
///
/// Source-bound sanitization checks the unedited model for dropped/reordered
/// source content before redacting it. A sanitized copy is written only from
/// a valid source, and only when the redacted result validates too: parse and
/// validation errors are reported and refuse the file before any destination
/// is opened, as do internal faults, source loss and unsupported lexical
/// recovery.
pub fn run_sanitize(input: &Path, output_path: Option<&Path>) -> crate::exit_codes::CommandResult {
    let source = RedactionSource::read(input)
        .map_err(|e| die(&format!("cannot read {}: {e}", input.display())))?;
    let parser = super::parser()?;
    let errors = talkbank_model::ErrorCollector::new();
    let policy = talkbank_transform::redact::SanitizationPolicy::strict();
    let result = source.sanitize(
        &parser,
        // Validated under the name of the file actually written.
        talkbank_model::model::TranscriptName::for_path(output_path.unwrap_or(input)),
        &policy,
        &errors,
    );
    let diagnostics = errors.into_vec();
    if !diagnostics.is_empty() {
        // Warnings alone let sanitization go on; any error refuses the file
        // below, so the diagnostics are labelled by what they did.
        let label = match &result {
            Ok(_) => "WARNING",
            Err(_) => "ERROR",
        };
        eprintln!(
            "{label}: {} parse diagnostic(s) for {}: {}",
            diagnostics.len(),
            input.display(),
            talkbank_model::ParseErrors::from(diagnostics)
        );
    }
    let sanitized =
        result.map_err(|e| die(&format!("sanitize failed for {}: {e}", input.display())))?;

    match output_path {
        Some(path) => DistinctOutput::open(sanitized, path)
            .and_then(DistinctOutput::write)
            .map_err(|e| die(&format!("cannot write {}: {e}", path.display())))?,
        None => out!("{}", sanitized.document.to_chat_string()),
    }
    Ok(())
}

/// Actual readable input and retained identity, using the handler's original
/// read admission. Replacement snapshots separately require regular files.
struct FileOrigin<'input> {
    input: &'input Path,
    handle: same_file::Handle,
}

struct RedactionSource<'text, Origin> {
    origin: Origin,
    text: Cow<'text, str>,
}

impl<'input> RedactionSource<'static, FileOrigin<'input>> {
    fn read(input: &'input Path) -> io::Result<Self> {
        let mut handle = File::open(input).and_then(same_file::Handle::from_file)?;
        let mut text = String::new();
        handle.as_file_mut().read_to_string(&mut text)?;
        Ok(Self {
            origin: FileOrigin { input, handle },
            text: Cow::Owned(text),
        })
    }
}

impl<Origin> RedactionSource<'_, Origin> {
    fn sanitize(
        self,
        parser: &talkbank_parser::TreeSitterParser,
        name: talkbank_model::model::TranscriptName<'_>,
        policy: &SanitizationPolicy,
        errors: &impl talkbank_model::ErrorSink,
    ) -> Result<PreparedRedaction<Origin>, SourceSanitizationError> {
        let document = talkbank_transform::parse_source_with_parser(parser, &self.text)
            .sanitize(name, policy, errors)?;
        Ok(PreparedRedaction {
            origin: self.origin,
            document,
        })
    }
}

/// The source identity and its completed sanitization remain inseparable.
/// The original source text buffer is released at the consuming admission edge.
struct PreparedRedaction<Origin> {
    origin: Origin,
    document: SanitizedDocument,
}

/// Destination admission requires the actual completed source-bound operation.
struct DistinctOutput<'input> {
    destination: StagedReportDestination,
    prepared: PreparedRedaction<FileOrigin<'input>>,
}

#[derive(Debug, thiserror::Error)]
enum OutputError {
    #[error(
        "refusing to write the sanitized copy over its own input; sanitization is lossy, so name a different -o path"
    )]
    SourceAlias,
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl<'input> DistinctOutput<'input> {
    fn open(
        prepared: PreparedRedaction<FileOrigin<'input>>,
        path: &Path,
    ) -> Result<Self, OutputError> {
        let destination = StagedReportDestination::admit_opened(
            path,
            prepared.origin.input,
            &prepared.origin.handle,
        )
        .map_err(|error| match error {
            ReportDestinationError::SourceAlias(_) => OutputError::SourceAlias,
            ReportDestinationError::Io(error)
            | ReportDestinationError::SourceIdentity { source: error, .. } => {
                OutputError::Io(error)
            }
        })?;
        Ok(Self {
            destination,
            prepared,
        })
    }

    fn write(self) -> Result<(), OutputError> {
        let text = self.prepared.document.to_chat_string();
        let mut writer = self.destination.into_writer()?;
        writer.write_all(text.as_bytes())?;
        writer.finish()?.publish()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In-memory source provenance has no file handle and cannot construct the
    /// native publication adapter, even if sanitization succeeds.
    struct SpecOrigin(&'static str);

    /// Guards: Authored recovery sources refuse sanitization before publication admission.
    /// Kind: contract
    /// Not a type: Generic source admission retains its exact origin and actually sanitizes the
    ///   supplied bytes before constructing PreparedRedaction. Only FileOrigin can enter the
    ///   native destination adapter. SpecOrigin supplies source provenance without filesystem
    ///   resources. Actual MOR duplication, orphan/interposed tiers, mixed-header recovery and GRA
    ///   recovery bytes must select ParseErrors and emit ordinary parser errors through the real
    ///   in-memory grammar. These producer choices survive the static phase/capability graph.
    /// State: Borrowed committed error fixtures and three explicitly source-anchored mutations use
    ///   one real in-memory Tree-sitter parser. The typed spec origin carries each case name.
    ///   Native file decoding, process status, logging and destination preservation have their
    ///   separate focused CLI contract. This matrix needs no files or child processes.
    /// Concurrency: The parser, source values and per-case diagnostic collectors are local.
    ///   No global patches, resource limits or environment changes are used.
    #[test]
    fn recovery_source_matrix_uses_in_memory_origin() {
        let authored = include_str!("../../../../../spec/rules/E601/malformed-mor.cha");
        let (before_mor, after_mor) = authored
            .split_once("%mor:\t|||")
            .expect("authored malformed MOR marker");
        let independent = format!("{before_mor}%mor:\t|||\n%mor:\t|||{after_mor}");
        let separated = format!("{before_mor}@Comment:\tintervening\n%mor:\t|||{after_mor}");
        let (before_main, after_main) = authored
            .split_once("*CHI:\thello .\n")
            .expect("authored main tier");
        let orphan = format!("{before_main}{after_main}");
        let parser = talkbank_parser::TreeSitterParser::new().expect("native parser");
        for (name, text) in [
            ("duplicated MOR", independent.as_str()),
            ("orphan MOR", orphan.as_str()),
            ("interposed header", separated.as_str()),
            ("authored E601", authored),
            (
                "authored E506",
                include_str!("../../../../../spec/rules/E506/doubled-comma-in-participants.cha"),
            ),
            (
                "authored empty POS",
                include_str!("../../../../../spec/rules/E702/first-item-without-pos.cha"),
            ),
            (
                "authored E708",
                include_str!("../../../../../spec/rules/E708/gra-item-without-index.cha"),
            ),
        ] {
            let source = RedactionSource {
                origin: SpecOrigin(name),
                text: Cow::Borrowed(text),
            };
            let name = source.origin.0;
            let errors = talkbank_model::ErrorCollector::new();
            let result = source.sanitize(
                &parser,
                talkbank_model::model::TranscriptName::Anonymous,
                &SanitizationPolicy::strict(),
                &errors,
            );
            assert!(
                matches!(result, Err(SourceSanitizationError::ParseErrors)),
                "{name}"
            );
            assert!(
                errors.has_errors(),
                "{name}: actual producer error emission"
            );
        }
    }
}
