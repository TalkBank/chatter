//! [`Validate`] implementations for [`Word`] and [`WordContents`].

use crate::model::CaOptionEffect;
use crate::validation::{Validate, ValidationContext};
use crate::{ErrorCode, ErrorSink, ParseError};

use super::content::WordContent;
use super::word_contents::WordContents;
use super::word_type::Word;

impl crate::validation::Validate for WordContents {
    /// Ensures words contain at least one content element and validates each element.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        validate_word_leaves(self.as_slice(), context, errors);
    }
}

fn validate_word_leaves(
    content: &[WordContent],
    context: &ValidationContext,
    errors: &impl ErrorSink,
) {
    if content.is_empty() {
        let location = context.field_diagnostic_location();
        errors.report(
            crate::ParseError::new(
                crate::ErrorCode::EmptyWordContent,
                location,
                None,
                "Word content cannot be empty",
            )
            .with_suggestion("Add at least one word content element"),
        );
        return;
    }

    for item in content {
        item.validate(context, errors);
    }
}

impl crate::validation::Validate for Word {
    /// Validates structural, language, and mode-specific invariants for one parsed word token.
    fn validate(&self, context: &ValidationContext, errors: &impl ErrorSink) {
        use crate::validation::word::language::GoverningMarker;
        use crate::validation::word::language::LanguageResolutionOutcome;
        use crate::validation::word::{language, prefix_marker, structure};

        // E243: Check for illegal characters (whitespace, bullets, control chars)
        // This must run FIRST to catch parser bugs
        structure::check_word_characters(self, errors);

        // Recovery remains invalid after AST JSON readback, which has no
        // parser diagnostic stream. Presence decides; location only points.
        if let Some(diagnostic) = self
            .form_type()
            .and_then(|form| form.recovery_diagnostic(self.location))
        {
            errors.report(diagnostic);
        }

        if let Some(conflict) = self.spelling_conflict() {
            errors.report(ParseError::at_location(
                ErrorCode::InvalidWordFormat,
                self.location,
                conflict.message(),
            ));
        }

        // E232-E233 use the same slot admission as `parts()`.
        structure::check_word_joins(self, errors);

        // E244-E247, E250: Check prosodic marker placement and semantics,
        // and in the same walk E243 for a misplaced slash or hyphen.
        // Its measurement of spoken material is also the whole-word
        // pronunciation the checks below read.
        let pronunciation = structure::ProsodicWord::of(self).check(errors);

        // E762: the prefix marker `#` may not stand alone or open a word.
        // Language-independent, so it runs outside the language block below:
        // requiring a resolved language would let a file with no @Languages
        // header carry these shapes silently.
        prefix_marker::check_prefix_marker_position(self, errors);

        // Validate word content elements via WordContents (text/shortenings)
        validate_word_leaves(
            self.content(),
            &context
                .clone()
                .with_field_location(self.location)
                .with_field_text(self.raw_text())
                .with_field_label("word"),
            errors,
        );

        // E209: Check if word has no spoken content
        let cleaned = self.cleaned_text();
        // Cleaned text includes shortenings, so marker spelling alone cannot
        // establish spoken content. Bare untranscribed markers are Text leaves.
        if matches!(pronunciation, structure::SpokenExtent::Absent) {
            errors.report(
                ParseError::at_location(
                    ErrorCode::EmptySpokenContent,
                    self.location,
                    "Word has no spoken content",
                )
                .with_suggestion(
                    "Words must have phonetic content or be marked as untranscribed (xxx, yyy, www)",
                ),
            );
        }

        // E220/E763: Language-specific word validation (numeric digits, and
        // the prefix marker). Both gate on the WORD's resolved language, not
        // on the file header, so they share one resolution.
        let tier_language = context
            .tier_language
            .as_ref()
            .or(context.shared().default_language());

        // An enclosing `<...> [@s]` span governs a word that carries no marker of
        // its own. Resolving against the TIER language here while the
        // utterance's metadata resolved against the SPAN would gate E220/E763 on
        // a language the word is not in: a Hindi span inside an English tier
        // would have its words digit-checked as English. `GoverningMarker` is
        // the single precedence decision both paths use, so they cannot drift.
        //
        // The gate is the RESOLUTION, not the header. It used to be
        // `if tier_language.is_some()`, which decided a different question:
        // whether the FILE declares a language. That is one cell of a
        // two-fact product, and the missing cell is real: an explicit
        // `<...> [@s:eng]` names the word's language with no `@Languages`
        // header present, so the language is known and nothing checked it.
        // `Unresolved` is the honest "we do not know". E763 already skipped
        // itself on it; E220 did NOT, and treated an empty candidate set as
        // "no language permits digits", which this change made reachable and
        // `test_e220_no_language_context` caught within the hour. Both skip
        // now, which is what the E763 spec always claimed of the pair.
        {
            let LanguageResolutionOutcome {
                resolution,
                diagnostics,
            } = GoverningMarker::of(self, context.enclosing_code_switch.as_ref())
                .resolve_for_validation(tier_language, context.shared().language_declaration());
            errors.report_all(diagnostics);

            language::check_word_digits_multi(self, &resolution, errors);
            prefix_marker::check_prefix_marker_language(self, &resolution, errors);
        }

        // CA omission handling
        if matches!(
            self.category(),
            Some(crate::model::WordCategory::CAOmission)
        ) {
            if !context
                .shared()
                .conversation_mode()
                .has_effect(CaOptionEffect::ParentheticalIsCaOmission)
            {
                errors.report(
                    ParseError::at_location(
                        ErrorCode::InvalidWordFormat,
                        self.location,
                        "CA omission '(word)' used outside CA mode",
                    )
                    .with_suggestion("Write the omitted word as 0word, the standard CHAT omission"),
                );
            }

            let has_invalid_lexical = self.content().iter().any(|item| {
                matches!(
                    item,
                    WordContent::Shortening(_) | WordContent::CompoundMarker(_)
                )
            });
            if matches!(pronunciation, structure::SpokenExtent::Absent) || has_invalid_lexical {
                errors.report(
                    ParseError::at_location(
                        ErrorCode::InvalidWordFormat,
                        self.location,
                        "CA omission must include spoken text and must not contain shortenings",
                    )
                    .with_suggestion(
                        "Represent CA omission as text content (word) with optional non-lexical markers, not shortening or compound markers",
                    ),
                );
            }
        }

        if context
            .shared()
            .conversation_mode()
            .has_effect(CaOptionEffect::ParentheticalIsCaOmission)
        {
            // The normalizer's own shape rule decides what a standalone
            // shortening is (`(ja)`, and `⌊(ja)` with a marker beside it),
            // whatever the category, so this check and the edit agree.
            let is_standalone_shortening =
                super::ca::omission::CaOmission::inspect(self.content(), None).is_some();
            if is_standalone_shortening {
                errors.report(
                    ParseError::at_location(
                        ErrorCode::InvalidWordFormat,
                        self.location,
                        "Standalone shortening should be represented as CA omission in CA mode",
                    )
                    .with_suggestion(
                        "Use CA omission semantics: category=ca_omission with plain text content",
                    ),
                );
            }
        }

        // E241: Check for illegal untranscribed types. Runs in CA mode too
        // (gate removed 2026-07-29): CA legalizes the `(word)` omission form,
        // not arbitrary untranscribed markers; the skip had no CHECK
        // counterpart and protected zero occurrences on kept CA data.
        if let Some(intended) = structure::illegal_untranscribed_marker(self) {
            let suggested = intended.canonical();
            errors.report(
                ParseError::at_location(
                    ErrorCode::IllegalUntranscribed,
                    self.location,
                    format!(
                        "\"{cleaned}\" is not legal; did you mean to use \"{suggested}\"?"
                    ),
                )
                .with_suggestion(format!(
                    "Use \"{suggested}\" instead. Modern CHAT format requires lowercase triple letters for untranscribed words."
                )),
            );
        }
    }
}
