//! A complete single-utterance document retains its own semantic headers.

use std::borrow::Cow;

use super::{INVOCATIONS, clean, deck::Api, parse_pair, source_findings};

#[derive(Clone, Copy, Debug)]
enum DocumentOptions {
    Ca,
    Absent,
    EarlierCa,
}

/// Guards: Document CA options retain their contextual utterance meaning
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. The authored CA omissions need either caller
///   context or an effective CA header. A later non-CA header can withdraw the default
///   fragment interpretation even when the earlier header already caused normalization.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn utterance_admission_preserves_document_ca_options() -> Result<(), String> {
    let document = include_str!(
        "../../../../../../corpus/reference/tiers/complete-utterance-with-nested-ca-omission.cha"
    );
    let primary = talkbank_parser::TreeSitterParser::new().map_err(|e| e.to_string())?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    for options in [
        DocumentOptions::Ca,
        DocumentOptions::Absent,
        DocumentOptions::EarlierCa,
    ] {
        let input = match options {
            DocumentOptions::Ca => Cow::Borrowed(document),
            DocumentOptions::Absent => Cow::Owned(document.replace("@Options:\tCA\n", "")),
            DocumentOptions::EarlierCa => Cow::Owned(
                document.replace("@Options:\tCA\n", "@Options:\tCA\n@Options:\tNoAlign\n"),
            ),
        };
        for ending in ["\n", "\r\n", "\r"] {
            let input = input.replace('\n', ending);
            for invocation in INVOCATIONS {
                for sample in parse_pair((&primary, &native), Api::Utterance, invocation, &input) {
                    let label = format!("document {options:?}, {ending:?}, {invocation:?}");
                    source_findings(&label, &sample, &mut failures);
                    if matches!(options, DocumentOptions::Ca) || invocation.ca() {
                        clean(&label, &sample, &mut failures);
                    } else if sample.parsed() != [false, false]
                        || sample
                            .reports
                            .iter()
                            .any(|report| report.diagnostics().next().is_none())
                    {
                        failures.push(format!("{label}: absent CA must reject shorthand"));
                    }
                }
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
