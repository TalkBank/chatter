//! Integration coverage for the shared lexical checks.

#[cfg(test)]
mod tests {
    use crate::TreeSitterParser;
    use talkbank_model::{ErrorCollector, ParseError};

    fn control_characters(input: &str) -> std::vec::IntoIter<ParseError> {
        let errors = ErrorCollector::new();
        talkbank_model::validation::report_control_characters(input, &errors);
        errors.into_vec().into_iter()
    }

    fn document(lines: &str) -> String {
        format!(
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
             @ID:\teng|corpus|CHI|||||Target_Child|||\n{lines}\n@End\n"
        )
    }

    fn codes_of(input: &str) -> Vec<(String, usize)> {
        let parser = TreeSitterParser::new().expect("parser");
        let errors = ErrorCollector::new();
        let _file = parser.parse_chat_file_streaming(input, &errors);
        errors
            .into_vec()
            .into_iter()
            .map(|e| {
                (
                    e.code.as_str().to_owned(),
                    e.location.span().expect("located diagnostic").start(),
                )
            })
            .collect()
    }

    /// The delimiters CHAT itself uses are not control characters for this
    /// rule: a bullet, CRLF, and the CA underline pairs yield nothing.
    /// Guards: CHAT bullets CRLF and paired underline controls avoid illegal-control findings.
    /// Kind: contract
    /// Not a type: Lexical control-byte admission precedes contextual lowering while preserving
    ///   CHAT-owned control sequences. Actual structured NAK CRLF and underline bytes must be
    ///   permitted both by the lexical check and full native parser.
    /// State: [tree-sitter-owned-memory]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn chat_delimiters_and_bullets_are_permitted() {
        let input =
            document("*CHI:\twe \u{2}\u{1}need\u{2}\u{2} to . \u{15}0_1000\u{15}\r\n%com:\tfine");
        assert_eq!(control_characters(&input).count(), 0);
        let codes = codes_of(&input);
        assert!(!codes.iter().any(|(code, _)| code == "E315"), "{codes:?}");
    }

    /// A control character is reported once, at its own offset, wherever it
    /// sits: a `%com` line and a header value parse as free text and used to
    /// pass silently.
    /// Guards: Forbidden free-text control bytes report their exact document offsets.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. The raw U0001 and DEL bytes must produce
    ///   matching lexical and streaming E315 locations.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_control_character_in_free_text_is_reported_at_its_offset() {
        let input = document("*CHI:\thello .\n%com:\tnote\u{1}here");
        let offset = input.find('\u{1}').expect("present");
        let found: Vec<_> = control_characters(&input).collect();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0]
                .location
                .span()
                .expect("located diagnostic")
                .start(),
            offset
        );
        assert_eq!(
            found[0].location.span().expect("located diagnostic").end(),
            offset + 1
        );
        let e315: Vec<usize> = codes_of(&input)
            .into_iter()
            .filter(|(c, _)| c == "E315")
            .map(|(_, at)| at)
            .collect();
        assert_eq!(e315, [offset]);

        let header = document("@Comment:\tnote\u{7f}here\n*CHI:\thello .");
        let at = header.find('\u{7f}').expect("present");
        assert_eq!(
            codes_of(&header)
                .into_iter()
                .filter(|(c, _)| c == "E315")
                .map(|(_, a)| a)
                .collect::<Vec<_>>(),
            [at]
        );
    }

    /// An attribute lead byte with any other code (CLAN italics) is not an
    /// underline marker: both characters are reported, each at its offset,
    /// and a lone lead byte is reported too.
    /// Guards: Disallowed attribute pairs diagnose each raw control occurrence.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. U0002 with U0003 or U0004 and a lone U0002
    ///   have distinct externally supplied byte positions.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_non_underline_attribute_pair_is_reported_character_by_character() {
        let input = document("*CHI:\t\u{2}\u{3}hey\u{2}\u{4} you .");
        let offsets: Vec<usize> = control_characters(&input)
            .map(|error| error.location.span().expect("located diagnostic").start())
            .collect();
        let lead = input.find('\u{2}').expect("present");
        assert_eq!(offsets, [lead, lead + 1, lead + 5, lead + 6]);
        let lone = document("*CHI:\they\u{2} you .");
        assert_eq!(control_characters(&lone).count(), 1);
    }

    /// Inside a word the character also breaks the parse; E315 is still
    /// reported exactly once, by this rule, not by an ERROR-node classifier.
    /// Guards: An interior word control yields one lexical finding.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. Native recovery of the literal U0001
    ///   inside a word must not duplicate streaming diagnostics.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_control_character_inside_a_word_is_reported_once() {
        let input = document("*CHI:\tword\u{1}test .");
        let e315 = codes_of(&input).iter().filter(|(c, _)| c == "E315").count();
        assert_eq!(e315, 1);
    }
}
