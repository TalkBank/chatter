//! Ordinary native rejection of the retained root parse-error source evidence.
use talkbank_model::{ErrorFreeChatFile, ParseRefusal};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::test_error::TestError;

/// Guards: Retained malformed source evidence produces ordinary parser rejection
/// Kind: contract
/// Not a type: ChatCorpus admits the complete nonempty readable source population.
///   ErrorFreeChatFile consumes the actual ParseProduct; matching ParseRefusal::ParseErrors
///   excludes the internal-fault and unreported-recovery phases without flattening them into
///   ordinary failure. The nineteen actual root corpus byte strings must refuse admission and
///   retain a real error-severity finding; historical filenames supply attribution only.
/// State: Read-only retained root parse-error files and local native parser. The real malformed
///   bytes and diagnostic producer are the contract.
/// Concurrency: Corpus admission owns immutable bytes; each parse retains its own refusal and
///   findings. No shared writer or temporary state exists.
#[test]
fn parse_errors_fail_parsing() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let corpus = ChatCorpus::read(
        &talkbank_repo::RepoRoot::discover()?.join("tests/error_corpus/parse_errors"),
    )?;
    for fixture in corpus.fixtures() {
        let refusal = ErrorFreeChatFile::admit(parser.parse_chat_file(fixture.source()))
            .expect_err("authored malformed source must refuse parser admission");
        let ParseRefusal::ParseErrors(observed) = refusal else {
            panic!(
                "{}: source rejection must retain ordinary findings: {refusal:?}",
                fixture.path().display()
            );
        };
        assert!(
            observed.diagnostics().iter().any(|error| error.is_error()),
            "{}: {observed:?}",
            fixture.path().display()
        );
    }
    eprintln!(
        "retained root rejection sources: {}",
        corpus.fixtures().len()
    );
    Ok(())
}
