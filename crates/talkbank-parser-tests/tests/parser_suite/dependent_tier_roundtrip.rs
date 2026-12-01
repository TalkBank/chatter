//! Dependent-tier fragment parity tests against the reference corpus.
//!
//! These tests ensure fragment entrypoints for dependent tiers match the same
//! parser's whole-file AST on real tiers drawn from the sacred reference corpus.

use super::observation::CleanFragment;
use talkbank_model::ChatParser;
use talkbank_model::ErrorCollector;
use talkbank_model::ParseOutcome;
use talkbank_model::model::{DependentTier, SemanticEq, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::test_error::TestError;

mod tier_source {
    use super::*;

    type TypedParser = fn(&TreeSitterParser, &str, &ErrorCollector) -> ParseOutcome<DependentTier>;

    /// The expected native tier and its serialized whole/body views share one owner.
    pub(super) struct TierSource<'tier> {
        expected: &'tier DependentTier,
        line: String,
        content_start: usize,
    }

    impl<'tier> TierSource<'tier> {
        pub(super) fn admit(expected: &'tier DependentTier) -> Result<Self, TestError> {
            let line = expected.to_chat_string();
            let (prefix, _) = line.split_once('\t').ok_or_else(|| {
                TestError::Failure(format!("dependent serializer omitted separator: {line:?}"))
            })?;
            let content_start = prefix.len() + 1;
            Ok(Self {
                expected,
                line,
                content_start,
            })
        }

        pub(super) fn check(&self, parser: &TreeSitterParser) -> Result<(), TestError> {
            let generic = CleanFragment::observe(&self.line, |source, errors| {
                parser.parse_dependent_tier(source, 0, errors)
            })?;
            assert!(self.expected.semantic_eq(generic.value()), "{}", self.line);
            if let Some(parse) = typed_parser(self.expected) {
                let body = &self.line[self.content_start..];
                let typed =
                    CleanFragment::observe(body, |source, errors| parse(parser, source, errors))?;
                assert!(self.expected.semantic_eq(typed.value()), "{}", self.line);
            }
            Ok(())
        }
    }

    fn typed_parser(tier: &DependentTier) -> Option<TypedParser> {
        Some(match tier {
            DependentTier::Mor(_) => |parser, content, errors| {
                parser
                    .parse_mor_tier(content, 0, errors)
                    .map(DependentTier::Mor)
            },
            DependentTier::Gra(_) => |parser, content, errors| {
                parser
                    .parse_gra_tier(content, 0, errors)
                    .map(DependentTier::Gra)
            },
            DependentTier::Pho(_) => |parser, content, errors| {
                parser
                    .parse_pho_tier(content, 0, errors)
                    .map(DependentTier::Pho)
            },
            DependentTier::Mod(_) => return None,
            DependentTier::Sin(_) => |parser, content, errors| {
                parser
                    .parse_sin_tier(content, 0, errors)
                    .map(DependentTier::Sin)
            },
            DependentTier::Act(_) => |parser, content, errors| {
                parser
                    .parse_act_tier(content, 0, errors)
                    .map(DependentTier::Act)
            },
            DependentTier::Cod(_) => |parser, content, errors| {
                parser
                    .parse_cod_tier(content, 0, errors)
                    .map(DependentTier::Cod)
            },
            DependentTier::Add(_) => |parser, content, errors| {
                parser
                    .parse_add_tier(content, 0, errors)
                    .map(DependentTier::Add)
            },
            DependentTier::Com(_) => |parser, content, errors| {
                parser
                    .parse_com_tier(content, 0, errors)
                    .map(DependentTier::Com)
            },
            DependentTier::Exp(_) => |parser, content, errors| {
                parser
                    .parse_exp_tier(content, 0, errors)
                    .map(DependentTier::Exp)
            },
            DependentTier::Gpx(_) => |parser, content, errors| {
                parser
                    .parse_gpx_tier(content, 0, errors)
                    .map(DependentTier::Gpx)
            },
            DependentTier::Int(_) => |parser, content, errors| {
                parser
                    .parse_int_tier(content, 0, errors)
                    .map(DependentTier::Int)
            },
            DependentTier::Sit(_) => |parser, content, errors| {
                parser
                    .parse_sit_tier(content, 0, errors)
                    .map(DependentTier::Sit)
            },
            DependentTier::Spa(_) => |parser, content, errors| {
                parser
                    .parse_spa_tier(content, 0, errors)
                    .map(DependentTier::Spa)
            },
            DependentTier::Wor(_) => |parser, content, errors| {
                parser
                    .parse_wor_tier(content, 0, errors)
                    .map(DependentTier::Wor)
            },
            DependentTier::Alt(_)
            | DependentTier::Coh(_)
            | DependentTier::Def(_)
            | DependentTier::Eng(_)
            | DependentTier::Err(_)
            | DependentTier::Fac(_)
            | DependentTier::Flo(_)
            | DependentTier::Gls(_)
            | DependentTier::Ort(_)
            | DependentTier::Par(_)
            | DependentTier::Tim(_)
            | DependentTier::Modsyl(_)
            | DependentTier::Phosyl(_)
            | DependentTier::Phoaln(_)
            | DependentTier::UnparsedPho(_)
            | DependentTier::UnparsedMod(_)
            | DependentTier::UnparsedSin(_)
            | DependentTier::UnparsedWor(_)
            | DependentTier::UnparsedModsyl(_)
            | DependentTier::UnparsedPhosyl(_)
            | DependentTier::UnparsedPhoaln(_)
            | DependentTier::Phoint(_)
            | DependentTier::UnreadableText(_)
            | DependentTier::UnparsedPhoint(_)
            | DependentTier::UserDefined(_)
            | DependentTier::UnparsedMor(_)
            | DependentTier::UnparsedGra(_)
            | DependentTier::Unsupported(_) => return None,
        })
    }
}

/// Guards: Dependent source tiers preserve structure through generic and typed parsers
/// Kind: contract
/// Not a type: ChatFixture retains its exact source and a shared CleanTreeSitterFixture, which
///   privately admits zero native findings. Consumers borrow headers and tiers from that owner;
///   CleanFragment admits each distinct fragment operation with its own complete findings.
///   TierSource binds the selected native tier, its serialized whole line and admitted body offset;
///   generic and typed parsing derive their input from this single owner. All actual reference
///   dependent-tier representations must agree with their source-issued expected models across the
///   distinct public entry points.
/// State: Complete immutable reference snapshot and native parser. No temporary files or simulated
///   ASTs are used; the actual native tier supplies its expected semantics.
/// Concurrency: OnceLock shares read-only full-file admission; tier-source and fragment owners
///   remain local to each test.
#[test]
fn reference_dependent_tiers_roundtrip_for_every_parser() -> Result<(), TestError> {
    let corpus = ChatCorpus::reference()?;
    let parser = TreeSitterParser::new()?;

    let mut tier_count = 0;
    for fixture in corpus.fixtures() {
        let path = fixture.path();
        let parsed_file = fixture
            .parsed_tree_sitter(&parser)
            .expect("admitted reference");
        for tier in parsed_file
            .utterances()
            .flat_map(|turn| &turn.dependent_tiers)
            .map(|entry| &entry.tier)
        {
            tier_count += 1;
            tier_source::TierSource::admit(tier)?
                .check(&parser)
                .map_err(|error| TestError::Failure(format!("{}: {error}", path.display())))?;
        }
    }

    eprintln!("borrowed reference dependent tiers: {tier_count}");
    Ok(())
}
