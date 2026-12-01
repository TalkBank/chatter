//! Native word-timing entry point and structured-tier boundary tests.

use talkbank_model::ErrorSink;
use talkbank_model::model::*;

/// Parse `%wor` tier content and convert to a model `WorTier`.
///
/// The finding of the error when the tier does not parse, after reporting
/// why: a lexer failure is reported by the lexer's admission, a grammar
/// refusal here as the shared model's unreadable-body error for `%wor`
/// (the same report a whole file's `%wor` body gets), so the caller only
/// rejects and never reports a second diagnostic. It once substituted an
/// empty `WorTier` on failure, and later returned `None` with the grammar's
/// errors dropped. Crate-private: the public route is `Re2cParser` through
/// `ChatParser::parse_wor_tier`.
///
/// Delegates to `wor_tier_parser`, the same parser the file-level path uses.
pub(crate) fn wor_tier_from_input(
    input: &str,
    errors: &impl ErrorSink,
) -> Result<WorTier, talkbank_model::RecoveryFinding> {
    use chumsky::Parser as _;
    use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;

    // Records whether anything reported was an error, so a refusal can
    // carry its finding or report the tool failure of a silent one.
    let recorder = talkbank_model::TierFindings::new(errors);
    let lexed =
        crate::parser::LexedSource::admit(input, crate::lexer::COND_MAIN_CONTENT, &recorder)
            .into_option()
            .ok_or_else(|| {
                recorder.refusal(
                    talkbank_model::Span::new(0, input.len()),
                    "a %wor fragment was not lexed, with no error reported",
                )
            })?;
    crate::parser::file::report_unrepresentable_bullet_times(&lexed, &recorder);
    let source = lexed.source_text();
    match crate::parser::dependent_tiers::wor_tier_parser(source, source.whole())
        .parse(lexed.tokens())
        .into_result()
    {
        Ok(tier) => Ok(tier),
        Err(_) => Err(match lexed.whole_region() {
            Some(body) => body.report_unreadable_body(
                &StandardDependentTierKind::Wor.unreadable_body_message(),
                &recorder,
            ),
            None => recorder.refusal(
                talkbank_model::Span::new(0, input.len()),
                "an empty %wor fragment was refused with no error reported",
            ),
        }),
    }
}

#[cfg(test)]
mod gra_lowering_tests {
    use talkbank_model::{ErrorCode, ErrorCollector, ParseOutcome};

    /// Numeric failures retain their field-specific diagnoses and no partial graph.
    /// Guards: Invalid GRA numbers reject the complete tier with their precise diagnostic code.
    /// Kind: boundary
    /// Not a type: GRA parsing returns a closed complete-tier or rejected outcome, so downstream
    ///   code cannot consume a partially admitted relation graph. Raw zero index and oversized
    ///   index or head bytes exercise numeric admission before graph construction.
    /// State: none
    /// Concurrency: none
    #[test]
    fn numeric_rejection_never_returns_a_partial_graph() {
        for (body, code) in [
            (
                "1|0|ROOT 2|99999999999999999999|PUNCT\n",
                ErrorCode::UnexpectedGrammarNode,
            ),
            ("0|0|ROOT\n", ErrorCode::InvalidGrammarIndex),
            (
                "99999999999999999999|0|ROOT\n",
                ErrorCode::MalformedGrammarRelation,
            ),
        ] {
            let errors = ErrorCollector::new();
            assert!(matches!(
                crate::parser::parse_gra_tier_with_errors(body, &errors),
                ParseOutcome::Rejected
            ));
            assert_eq!(
                errors
                    .into_vec()
                    .iter()
                    .map(|error| error.code)
                    .collect::<Vec<_>>(),
                vec![code]
            );
        }
    }

    /// Guards: Successful GRA admission retains every authored relation without diagnostics.
    /// Kind: boundary
    /// Not a type: GRA parsing returns a closed complete-tier or rejected outcome, so downstream
    ///   code cannot consume a partially admitted relation graph. The SUBJ ROOT OBJ triples
    ///   exercise actual native parser completeness after numeric admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_well_formed_tier_preserves_all_relations() -> Result<(), Box<dyn std::error::Error>> {
        let errors = ErrorCollector::new();
        let tier =
            crate::parser::parse_gra_tier_with_errors("1|2|SUBJ 2|0|ROOT 3|2|OBJ\n", &errors)
                .into_option()
                .ok_or("expected a complete GRA tier")?;
        assert!(errors.is_empty());
        assert_eq!(tier.relations().len(), 3);
        Ok(())
    }
}
