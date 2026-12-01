//! Public offset boundary policy, independent of parser implementation.
#![allow(clippy::unwrap_used)]
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector, Span};

#[derive(Clone, Copy, Debug)]
enum MorphosyntaxFragment {
    MorTier,
    MorWord,
    GraTier,
    GraRelation,
}

impl MorphosyntaxFragment {
    fn reference_input(self) -> &'static str {
        let reference = include_str!("../../../corpus/reference/tiers/pho.cha");
        let prefix = match self {
            Self::MorTier | Self::MorWord => "%mor:\t",
            Self::GraTier | Self::GraRelation => "%gra:\t",
        };
        let body = reference
            .lines()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap();
        match self {
            Self::MorTier | Self::GraTier => body,
            Self::MorWord | Self::GraRelation => body.split_whitespace().next().unwrap(),
        }
    }

    fn parse(
        self,
        input: &str,
        offset: usize,
        errors: &ErrorCollector,
    ) -> talkbank_model::ParseOutcome<()> {
        let parser = crate::Re2cParser::new();
        match self {
            Self::MorTier => parser.parse_mor_tier(input, offset, errors).map(|_| ()),
            Self::MorWord => parser.parse_mor_word(input, offset, errors).map(|_| ()),
            Self::GraTier => parser.parse_gra_tier(input, offset, errors).map(|_| ()),
            Self::GraRelation => parser.parse_gra_relation(input, offset, errors).map(|_| ()),
        }
    }
}

/// Guards: Forbidden controls produce one correctly rebased diagnostic per raw character.
/// Kind: boundary
/// Not a type: `FragmentSource` admits byte length/origin before parsing, and `SourceSlice` retains
///   local geometry. Closed fragment/leaf kinds select the actual API; diagnostics still originate
///   from raw source bytes. Four fragment APIs, NUL/BEL/DEL and three origins independently specify
///   exact E315 location and multiplicity and mandatory positive controls.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn morphosyntax_fragment_controls_have_one_located_diagnostic_per_character() {
    let mut violations = Vec::new();
    for kind in [
        MorphosyntaxFragment::MorTier,
        MorphosyntaxFragment::MorWord,
        MorphosyntaxFragment::GraTier,
        MorphosyntaxFragment::GraRelation,
    ] {
        let input = kind.reference_input();
        let clean = ErrorCollector::new();
        assert!(kind.parse(input, 31, &clean).is_parsed(), "{kind:?}");
        assert!(clean.is_empty());
        for control in ['\0', '\u{7}', '\u{7f}'] {
            for offset in [0, 31, u32::MAX as usize + 1] {
                let malformed = format!("{input}{control}");
                let errors = ErrorCollector::new();
                let outcome = kind.parse(&malformed, offset, &errors);
                let diagnostics = errors.into_vec();
                let expected = Span::new(offset + input.len(), offset + malformed.len());
                if !outcome.is_rejected()
                    || diagnostics.len() != 1
                    || diagnostics[0].code != ErrorCode::InvalidControlCharacter
                    || diagnostics[0].location.span() != Some(expected)
                {
                    violations.push(format!(
                        "{kind:?}, offset {offset}, U+{:04X}: {diagnostics:?}",
                        control as u32
                    ));
                }
            }
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

/// Guards: Invalid inline bullets retain their caller-relative origin.
/// Kind: boundary
/// Not a type: `FragmentSource` admits byte length/origin before parsing, and `SourceSlice` retains
///   local geometry. Closed fragment/leaf kinds select the actual API; diagnostics still originate
///   from raw source bytes. The E360 comment specimen and three origins must emit one E360 at the
///   exact bullet extent in both backends.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn inline_zero_bullet_diagnostics_keep_fragment_origins() -> Result<(), Box<dyn std::error::Error>>
{
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/rules/E360/an-inline-dependent-tier-bullet-rejects-the-all-zero-pair.cha"
    ));
    let input = fixture
        .lines()
        .find_map(|line| line.strip_prefix("%com:\t"))
        .unwrap();
    let start = input.find('\u{15}').unwrap();
    fn check(
        parser: &impl ChatParser,
        input: &str,
        start: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        for offset in [0, 31, u32::MAX as usize - input.len()] {
            let errors = ErrorCollector::new();
            let _ = parser.parse_com_tier(input, offset, &errors);
            let diagnostics = errors.into_vec();
            let bullets: Vec<_> = diagnostics
                .iter()
                .filter(|error| error.code == ErrorCode::InvalidMediaBullet)
                .collect();
            assert_eq!(
                bullets.len(),
                1,
                "{}: {diagnostics:?}",
                parser.parser_name()
            );
            assert_eq!(
                bullets[0]
                    .location
                    .span()
                    .ok_or("expected a located diagnostic")?,
                Span::new(offset + start, offset + input.len())
            );
        }
        Ok(())
    }
    check(
        &talkbank_parser::TreeSitterParser::new().unwrap(),
        input,
        start,
    )?;
    check(&crate::Re2cParser::new(), input, start)?;
    Ok(())
}

/// Guards: Word fragments preserve full unsigned caller coordinates.
/// Kind: boundary
/// Not a type: `FragmentSource` admits byte length/origin before parsing, and `SourceSlice` retains
///   local geometry. Closed fragment/leaf kinds select the actual API; diagnostics still originate
///   from raw source bytes. The café bytes must retain exact geometry at zero, above signed-i32 and
///   near unsigned-u32 origins in both backends.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn fragment_ranges_support_the_full_unsigned_coordinate_space() {
    fn check(parser: &impl ChatParser) {
        let input = "café";
        for offset in [0, i32::MAX as usize + 1, u32::MAX as usize - input.len()] {
            let errors = ErrorCollector::new();
            let word = parser
                .parse_word(input, offset, &errors)
                .into_option()
                .unwrap();
            assert_eq!(
                word.location,
                talkbank_model::Location::Located(Span::new(offset, offset + input.len())),
                "{}",
                parser.parser_name()
            );
            assert!(errors.is_empty());
        }
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&crate::Re2cParser::new());
}

/// Guards: Overflowing fragment origins are refused before grammar dispatch.
/// Kind: boundary
/// Not a type: `FragmentSource` admits byte length/origin before parsing, and `SourceSlice` retains
///   local geometry. Closed fragment/leaf kinds select the actual API; diagnostics still originate
///   from raw source bytes. Two near-usize-max origins across word/header/comment APIs must yield
///   exactly three `ParseFailed` diagnostics.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn fragment_ranges_reject_overflow_before_parsing() {
    fn check(parser: &impl ChatParser) {
        // Document offsets are `usize`; only a range whose end overflows is refused.
        for offset in [usize::MAX - 1, usize::MAX] {
            let errors = ErrorCollector::new();
            assert!(parser.parse_word("hello", offset, &errors).is_rejected());
            assert!(
                parser
                    .parse_header("@Comment:\tx", offset, &errors)
                    .is_rejected()
            );
            assert!(parser.parse_com_tier("x\n", offset, &errors).is_rejected());
            assert_eq!(
                errors
                    .into_vec()
                    .iter()
                    .filter(|e| e.code == ErrorCode::ParseFailed)
                    .count(),
                3
            );
        }
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&crate::Re2cParser::new());
}

/// Guards: Fragment wrappers cannot count implementation framing as document bytes.
/// Kind: boundary
/// Not a type: `FragmentSource` admits byte length/origin before parsing, and `SourceSlice` retains
///   local geometry. Closed fragment/leaf kinds select the actual API; diagnostics still originate
///   from raw source bytes. Near-u32-max MOR/PHO/GRA/text inputs must remain admissible through
///   both backends despite internal wrapper material.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn fragment_ranges_keep_synthetic_material_outside_document_coordinates() {
    fn check(parser: &impl ChatParser) {
        enum LeafKind {
            Mor,
            Pho,
        }
        for (input, kind) in [("n|café", LeafKind::Mor), ("hɛlo", LeafKind::Pho)] {
            let errors = ErrorCollector::new();
            let offset = u32::MAX as usize - input.len();
            let parsed = match kind {
                LeafKind::Mor => parser.parse_mor_word(input, offset, &errors).is_parsed(),
                LeafKind::Pho => parser.parse_pho_word(input, offset, &errors).is_parsed(),
            };
            assert!(parsed, "{}: {:?}", parser.parser_name(), errors.into_vec());
        }
        let input = "1|2|SUBJ";
        let errors = ErrorCollector::new();
        assert!(
            parser
                .parse_gra_relation(input, u32::MAX as usize - input.len(), &errors)
                .is_parsed(),
            "{}: {:?}",
            parser.parser_name(),
            errors.into_vec()
        );
        // Past the former 32-bit coordinate limit, a fragment is still located.
        let errors = ErrorCollector::new();
        assert!(
            parser
                .parse_com_tier("x\n", u32::MAX as usize - 1, &errors)
                .is_parsed(),
            "{}: {:?}",
            parser.parser_name(),
            errors.into_vec()
        );
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&crate::Re2cParser::new());
}

/// Guards: Rebased document errors retain snippet-relative context geometry.
/// Kind: boundary
/// Not a type: `FragmentSource` admits byte length/origin before parsing, and `SourceSlice` retains
///   local geometry. Closed fragment/leaf kinds select the actual API; diagnostics still originate
///   from raw source bytes. The two-header malformed fragment specifies absolute outer extent while
///   its original café context stays local.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn fragment_ranges_rebase_diagnostics_without_moving_their_snippet()
-> Result<(), Box<dyn std::error::Error>> {
    fn check(parser: &impl ChatParser) -> Result<(), Box<dyn std::error::Error>> {
        let input = "@Languages:\teng\n@Comment:\tcafé";
        let offset = u32::MAX as usize - input.len();
        let errors = ErrorCollector::new();
        assert!(parser.parse_header(input, offset, &errors).is_rejected());
        let errors = errors.into_vec();
        let error = errors
            .iter()
            .find(|e| e.code == ErrorCode::TierValidationError)
            .unwrap();
        assert_eq!(
            error
                .location
                .span()
                .ok_or("expected a located diagnostic")?,
            Span::new(offset, offset + input.len())
        );
        let context = error.context.as_ref().unwrap();
        assert_eq!(context.source_text, input);
        assert!(context.span.end() <= input.len());
        Ok(())
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap())?;
    check(&crate::Re2cParser::new())?;
    Ok(())
}

/// SURVIVES: behaviour at a seam, and one both backends must agree on.
///
/// The test above pins this for `parse_header`, whose diagnostic arrives from a
/// path that already wrapped the sink. `parse_gra_relation` was covered by
/// `1|2|SUBJ`, which emits nothing, so it could not see a span at all. When the
/// `%gra` lowering became fallible on 2026-09-08 the re2c side passed the
/// caller's RAW sink into it and reported E710 at `2..22` where the canonical
/// backend reported it at the caller's offset. `rebase` moves the MODEL; a
/// diagnostic already handed to a sink is past moving.
/// Guards: An overflowing GRA head reports within the caller's actual fragment.
/// Kind: boundary
/// Not a type: `FragmentSource` admits byte length/origin before parsing, and `SourceSlice` retains
///   local geometry. Closed fragment/leaf kinds select the actual API; diagnostics still originate
///   from raw source bytes. The unrepresentable decimal head at origin 1000 must emit E710 inside
///   the original input extent.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn a_gra_relation_diagnostic_is_reported_at_the_caller_s_offset()
-> Result<(), Box<dyn std::error::Error>> {
    fn check(parser: &impl ChatParser) -> Result<(), Box<dyn std::error::Error>> {
        // A head no `usize` can hold: the grammar accepts the digit run, so
        // both backends reach the model check and report E710.
        let input = "2|99999999999999999999|PUNCT";
        let offset = 1000usize;
        let errors = ErrorCollector::new();
        assert!(
            parser
                .parse_gra_relation(input, offset, &errors)
                .is_rejected(),
            "{}: an unrepresentable head must be rejected",
            parser.parser_name()
        );
        let errors = errors.into_vec();
        let error = errors
            .iter()
            .find(|e| e.code == ErrorCode::UnexpectedGrammarNode)
            .ok_or_else(|| format!("{}: expected E710, got {errors:?}", parser.parser_name()))?;
        let span = error
            .location
            .span()
            .ok_or("expected a located diagnostic")?;
        assert!(
            span.start() >= offset,
            "{}: reported at {:?}, which is inside the FRAGMENT rather than at \
             the caller's offset {offset}",
            parser.parser_name(),
            span
        );
        assert!(
            span.end() <= offset + input.len(),
            "{}: reported past the end of the fragment: {:?}",
            parser.parser_name(),
            span
        );
        Ok(())
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap())?;
    check(&crate::Re2cParser::new())?;
    Ok(())
}
