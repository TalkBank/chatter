//! One immutable, source-bound golden proof for the private publication contracts.

use std::sync::OnceLock;
use talkbank_model::{RuleSelection, model::TranscriptName};
use talkbank_parser::TreeSitterParser;
use talkbank_transform::pseudonymize::{NameMap, PseudonymizationInput, PseudonymizedDocument};

const SOURCE: &str =
    include_str!("../../../../../corpus/reference/word-features/pseudonymizer-source.cha");
pub(super) const EXPECTED: &str =
    include_str!("../../../../../corpus/reference/word-features/pseudonymizer-expected.cha");

pub(super) fn golden() -> &'static PseudonymizedDocument<'static> {
    static NAMES: OnceLock<NameMap> = OnceLock::new();
    static INPUT: OnceLock<PseudonymizationInput<'static, 'static>> = OnceLock::new();
    static OUTPUT: OnceLock<PseudonymizedDocument<'static>> = OnceLock::new();
    OUTPUT.get_or_init(|| {
        let parser = TreeSitterParser::new().expect("golden parser");
        let names = NAMES.get_or_init(|| {
            NameMap::from_toml(
                concat!(
                    "version = 1\n[[transcripts]]\nkey = 'sample'\n",
                    "[[transcripts.names]]\noriginal = 'Rose'\nreplacement = 'PersonA'\n",
                ),
                &parser,
            )
            .expect("authored name map")
        });
        let input = INPUT.get_or_init(|| {
            names
                .for_transcript("sample")
                .expect("authored transcript map")
                .admit_document(
                    SOURCE,
                    TranscriptName::Anonymous,
                    RuleSelection::new(),
                    &parser,
                )
                .expect("admitted golden source")
        });
        input
            .prepare_output(&parser)
            .expect("admitted stable golden output")
    })
}
