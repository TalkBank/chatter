//! Structural roundtrip property tests for words.
//!
//! Generated structured word spellings must admit and preserve their source
//! through the native parser and writer. Selected properties also check exact
//! lexical metadata and a second parse/write fixed point.

use super::*;
use talkbank_model::model::content::word::UndeclaredFormMarker;
use talkbank_model::model::{FormMarkerPayload, FormType, WordCategory};

/// Strategy for lowercase alphabetic text (valid word body).
fn word_text() -> impl Strategy<Value = String> {
    "[a-z]{1,8}"
}

/// Closed prefix spellings carry their matching category expectation.
#[derive(Clone, Copy, Debug)]
enum CategoryPrefix {
    Filler,
    Nonword,
    Fragment,
    Omission,
}

impl CategoryPrefix {
    fn spelling(self) -> &'static str {
        match self {
            Self::Filler => "&-",
            Self::Nonword => "&~",
            Self::Fragment => "&+",
            Self::Omission => "0",
        }
    }
    fn category(self) -> WordCategory {
        match self {
            Self::Filler => WordCategory::Filler,
            Self::Nonword => WordCategory::Nonword,
            Self::Fragment => WordCategory::PhonologicalFragment,
            Self::Omission => WordCategory::Omission,
        }
    }
}

impl std::fmt::Display for CategoryPrefix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.spelling())
    }
}

fn category_prefix() -> impl Strategy<Value = CategoryPrefix> {
    prop::sample::select(vec![
        CategoryPrefix::Omission,
        CategoryPrefix::Filler,
        CategoryPrefix::Nonword,
        CategoryPrefix::Fragment,
    ])
}

/// Preserve the original seventeen spellings, including the undeclared `a`.
/// Registry admission carries either the real marker or its refusal proof.
fn form_type_suffix() -> impl Strategy<Value = Result<FormType, UndeclaredFormMarker>> {
    prop::sample::select(vec![
        "a", "b", "c", "d", "f", "fp", "g", "i", "k", "l", "n", "o", "p", "q", "t", "u", "x",
    ])
    .prop_map(|payload| FormType::from_payload(FormMarkerPayload::after_at(payload)))
}

enum FormWordBody {
    Plain(String),
    Categorized {
        prefix: CategoryPrefix,
        text: String,
    },
}

impl FormWordBody {
    fn into_source(self) -> (String, Option<WordCategory>) {
        match self {
            Self::Plain(text) => (text, None),
            Self::Categorized { prefix, text } => {
                (format!("{prefix}{text}"), Some(prefix.category()))
            }
        }
    }
}

fn check_form_word(
    parser: &Parser,
    body: FormWordBody,
    form: Result<FormType, UndeclaredFormMarker>,
) -> Result<(), TestCaseError> {
    let (body, category) = body.into_source();
    match form {
        Ok(form) => {
            let input = format!("{body}@{}", form.to_chat_marker());
            let observed = parser.observe_word(&input)?;
            prop_assert_eq!(observed.model().to_chat(), observed.source());
            prop_assert_eq!(observed.model().form_type(), Some(&form));
            prop_assert_eq!(observed.model().category(), category.as_ref());
        }
        Err(refused) => {
            let input = format!("{body}@{}", refused.payload());
            let errors = parser.parse_word(&input).err().ok_or_else(|| {
                TestCaseError::fail(format!("undeclared form admitted {input:?}"))
            })?;
            prop_assert_eq!(
                errors
                    .errors
                    .iter()
                    .map(|error| error.code)
                    .collect::<Vec<_>>(),
                [talkbank_model::ErrorCode::InvalidFormType]
            );
        }
    }
    Ok(())
}

/// Strategy for a language marker suffix.
fn lang_suffix() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("@s".to_string()),
        Just("@s:eng".to_string()),
        Just("@s:fra".to_string()),
        Just("@s:spa".to_string()),
        Just("@s:eng+fra".to_string()),
    ]
}

proptest! {
    #![proptest_config(slow_test_config())]

    /// Plain word roundtrips through both parsers.
    /// Guards: Generated plain words retain exact native writer roundtrips.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. One-to-eight-letter
    ///   lowercase bodies must admit and reserialize to the original complete word source.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn plain_word_roundtrip(text in word_text()) {
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&text)?;
        let word = observed_word.model();
        let output = word.to_chat();
        prop_assert_eq!(
            &output, &text,
            "[{}] roundtrip: '{}' -> '{}'",
            parser.name(), text, output
        );
    }

    /// Category + text roundtrips.
    /// Guards: Generated categorized words retain source spelling and category presence.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Four authored
    ///   category-prefix families over generated lowercase bodies must admit and roundtrip without
    ///   dropping their category.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn category_word_roundtrip(
        prefix in category_prefix(),
        text in word_text()
    ) {
        let input = format!("{}{}", prefix, text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        let output = word.to_chat();
        prop_assert_eq!(
            &output, &input,
            "[{}] roundtrip: '{}' -> '{}'",
            parser.name(), input, output
        );
        // Verify category was detected
        prop_assert!(
            word.category().is_some(),
            "[{}] category missing for '{}'",
            parser.name(), input
        );
    }

    /// Text + form type roundtrips.
    /// Guards: Generated form words preserve declared or refused marker outcomes.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Seventeen selected raw
    ///   form suffixes over generated lowercase bodies must admit and roundtrip with the form
    ///   marker intact.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn form_type_word_roundtrip(
        text in word_text(),
        form in form_type_suffix()
    ) {
        let [parser] = parser_suite_for_proptest()?;
        check_form_word(&parser, FormWordBody::Plain(text), form)?;
    }

    /// Text + language marker roundtrips.
    /// Guards: Generated language-marker words retain source spelling and language presence.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Five selected bare
    ///   single-language and combined-language suffixes must admit and reserialize with a retained
    ///   language marker.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn lang_marker_word_roundtrip(
        text in word_text(),
        lang in lang_suffix()
    ) {
        let input = format!("{}{}", text, lang);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        let output = word.to_chat();
        prop_assert_eq!(
            &output, &input,
            "[{}] roundtrip: '{}' -> '{}'",
            parser.name(), input, output
        );
        prop_assert!(
            word.language_marker().is_some(),
            "[{}] lang missing for '{}'",
            parser.name(), input
        );
    }

    /// Shortening roundtrips: text(shortened)text.
    /// Guards: Generated structured shortenings preserve raw and expanded forms.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty prefix
    ///   shortening and suffix components must admit and retain parentheses in output while cleaned
    ///   text concatenates all components.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn shortening_word_roundtrip(
        before in "[a-z]{1,4}",
        shortened in "[a-z]{1,4}",
        after in "[a-z]{1,4}"
    ) {
        let input = format!("{}({}){}",  before, shortened, after);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        let output = word.to_chat();
        prop_assert_eq!(
            &output, &input,
            "[{}] roundtrip: '{}' -> '{}'",
            parser.name(), input, output
        );
        // cleaned_text should include the shortened part
        let expected_cleaned = format!("{}{}{}", before, shortened, after);
        prop_assert_eq!(
            word.cleaned_text(), expected_cleaned.as_str(),
            "[{}] cleaned_text for '{}': got '{}'",
            parser.name(), input, word.cleaned_text()
        );
    }

    /// Compound word roundtrips.
    /// Guards: Generated plus compounds retain their whole source spelling.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Two nonempty
    ///   one-to-six-letter components joined by a plus must admit and roundtrip byte-identically.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn compound_word_roundtrip(
        first in "[a-z]{1,6}",
        second in "[a-z]{1,6}"
    ) {
        let input = format!("{}+{}", first, second);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        let output = word.to_chat();
        prop_assert_eq!(
            &output, &input,
            "[{}] roundtrip: '{}' -> '{}'",
            parser.name(), input, output
        );
    }

    /// Lengthening roundtrips.
    /// Guards: Generated lengthening words retain raw spelling and cleaned projection.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Two nonempty components
    ///   separated by colon must admit and roundtrip while cleaned text excludes the colon.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn lengthening_word_roundtrip(
        before in "[a-z]{1,4}",
        after in "[a-z]{1,4}"
    ) {
        let input = format!("{}:{}", before, after);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        let output = word.to_chat();
        prop_assert_eq!(
            &output, &input,
            "[{}] roundtrip: '{}' -> '{}'",
            parser.name(), input, output
        );
        // cleaned_text should NOT contain the colon
        prop_assert!(
            !word.cleaned_text().contains(':'),
            "[{}] cleaned_text contains ':' for '{}'",
            parser.name(), input
        );
    }

    /// Category + form type + language combined roundtrip.
    /// Guards: Generated category and form combinations retain both lexical dimensions.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. The Cartesian
    ///   category-prefix and form-suffix source grammar must admit and roundtrip with both metadata
    ///   dimensions present.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn full_combination_roundtrip(
        prefix in category_prefix(),
        text in word_text(),
        form in form_type_suffix()
    ) {
        let [parser] = parser_suite_for_proptest()?;
        check_form_word(&parser, FormWordBody::Categorized { prefix, text }, form)?;
    }

    /// Double roundtrip: parse → serialize → parse → serialize should be stable.
    /// Guards: Generated native word serialization reaches a parse-write fixed point.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Plain filler B-form and
    ///   combined source encodings must admit at both parses and preserve identical first and
    ///   second writer output.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn double_roundtrip_stable(
        text in word_text(),
        use_form in prop::bool::ANY,
        use_category in prop::bool::ANY
    ) {
        let mut input = text;
        if use_category {
            input = format!("&-{}", input);
        }
        if use_form {
            input = format!("{}@b", input);
        }
        let [parser] = parser_suite_for_proptest()?;
        let observed_word1 = parser.observe_word(&input)?;
        let word1 = observed_word1.model();
        let chat1 = word1.to_chat();
        let observed_word2 = parser.observe_word(&chat1)?;
        let word2 = observed_word2.model();
        let chat2 = word2.to_chat();
        prop_assert_eq!(
            &chat1, &chat2,
            "[{}] double roundtrip unstable: '{}' -> '{}' -> '{}'",
            parser.name(), input, chat1, chat2
        );
    }

}
