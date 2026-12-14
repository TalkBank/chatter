//! Word bodies, annotation categories and their source representations.

use serde::Serialize;
use talkbank_model::content::word::WrittenWordText;
use talkbank_model::model::RetraceKind;
use talkbank_model::model::{CADelimiterType, CAElementType, WordStressMarkerType};

/// Lexer payload admitted once, retaining the token (its index digit as the
/// payload, the whole `[<1]` as the lexeme) and its valid index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScopedOverlapIndex<'a> {
    source: crate::token::Extracted<'a>,
    index: Option<talkbank_model::model::OverlapMarkerIndex>,
}

impl<'a> ScopedOverlapIndex<'a> {
    pub(crate) fn from_lexer(source: crate::token::Extracted<'a>) -> Option<Self> {
        let index = match source.text().as_bytes() {
            [] => None,
            [digit] => Some(talkbank_model::model::OverlapMarkerIndex::from_ascii_digit(
                *digit,
            )?),
            _ => return None,
        };
        Some(Self { source, index })
    }

    /// The marker as written, for placement.
    #[must_use]
    pub const fn lexeme(&self) -> &'a str {
        self.source.lexeme()
    }

    pub(crate) const fn index(&self) -> Option<talkbank_model::model::OverlapMarkerIndex> {
        self.index
    }
}

/// grammar.js: `standalone_word` = seq(optional(prefix|zero), `word_body`, `optional(form_marker)`,
///   `optional(word_lang_suffix)`, `optional(pos_tag)`)
///
/// A replacement and annotations are separate items of `contents` in
/// grammar.js; re2c keeps its own chain over them.
///
/// Mirrors the model Word structure: category prefix, body content, suffix markers.
#[derive(Debug, Clone, Serialize)]
pub struct WordWithAnnotations<'a> {
    /// Category prefix: Zero (0), `PrefixFiller` (&-), `PrefixNonword` (&~), `PrefixFragment` (&+).
    pub(crate) category: Option<talkbank_model::model::PrefixCategory>,
    /// Word body content, mirrors model `WordContent`.
    pub(crate) body: Vec<WordBodyItem<'a>>,
    /// One form or language suffix, admitted by the shared model before lowering.
    #[serde(flatten, serialize_with = "serialize_word_suffix")]
    pub(crate) suffix: Option<talkbank_model::WordSuffix>,
    /// POS tag: tag-extracted content (e.g., "n", "adj"). None if absent.
    pub(crate) pos_tag: Option<talkbank_model::WordPosTag>,
    /// At most one replacement, admitted before the base-annotation run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) replacement: Option<ReplacementParsed<'a>>,
    /// Scoped annotations remaining on this word after marker-chain folding.
    pub(crate) annotations: Vec<ScopedAnnotationParsed<'a>>,
    /// The complete rich token's original bytes, admitted against the parser
    /// source before body and suffix parsing. Lexical words are never assembled
    /// from standalone marker tokens. The borrowed slice retains the word's
    /// position independently of its structured body.
    #[serde(rename = "raw_text", serialize_with = "serialize_word_source")]
    pub(crate) source: crate::source_text::SourceSlice<'a>,
}

fn serialize_word_source<S: serde::Serializer>(
    source: &crate::source_text::SourceSlice<'_>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(source.text())
}

// Preserve the low-level debugging JSON's field names without retaining two
// independently writable semantic fields. This is output-only projection.
fn serialize_word_suffix<S: serde::Serializer>(
    suffix: &Option<talkbank_model::WordSuffix>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeStruct;
    let mut state = serializer.serialize_struct("WordSuffix", 2)?;
    state.serialize_field(
        "form_marker",
        &suffix
            .as_ref()
            .and_then(talkbank_model::WordSuffix::form_type),
    )?;
    state.serialize_field(
        "lang",
        &suffix
            .as_ref()
            .and_then(talkbank_model::WordSuffix::language_marker),
    )?;
    state.end()
}

impl<'a> WordWithAnnotations<'a> {
    /// Original word bytes and their admitted position in the full parser source.
    #[must_use]
    pub const fn source(&self) -> crate::source_text::SourceSlice<'a> {
        self.source
    }

    /// Original word spelling, including its prefix and suffixes.
    #[must_use]
    #[cfg(test)]
    pub const fn raw_text(&self) -> &'a str {
        self.source.text()
    }

    /// Admitted word category, absent for ordinary lexical words.
    #[must_use]
    #[cfg(test)]
    pub fn category(&self) -> Option<talkbank_model::model::WordCategory> {
        self.category.map(talkbank_model::model::WordCategory::from)
    }

    /// Parsed body items in their authored order.
    #[must_use]
    #[cfg(test)]
    pub fn body(&self) -> &[WordBodyItem<'a>] {
        &self.body
    }

    /// Form admitted by the shared registry.
    #[cfg(test)]
    pub fn form_marker(&self) -> Option<&talkbank_model::model::FormType> {
        self.suffix
            .as_ref()
            .and_then(talkbank_model::WordSuffix::form_type)
    }

    /// The word's optional replacement, admitted before scoped annotations.
    #[must_use]
    pub const fn replacement(&self) -> Option<&ReplacementParsed<'a>> {
        self.replacement.as_ref()
    }

    /// Trailing annotations admitted by the grammar.
    #[must_use]
    #[cfg(test)]
    pub fn annotations(&self) -> &[ScopedAnnotationParsed<'a>] {
        &self.annotations
    }
}

/// A retrace marker retaining its admitted source and coordinates.
///
/// Equality and serialization preserve the original marker-text contract;
/// location evidence is available separately through [`Self::span`].
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(transparent)]
pub struct RetraceMarker<'a>(
    #[serde(serialize_with = "serialize_word_source")] crate::source_text::SourceSlice<'a>,
);

impl<'a> RetraceMarker<'a> {
    pub(crate) const fn new(source: crate::source_text::SourceSlice<'a>) -> Self {
        Self(source)
    }

    /// The complete marker exactly as written.
    #[must_use]
    pub const fn lexeme(self) -> &'a str {
        self.0.text()
    }

    /// Coordinates in the source retained at admission.
    #[must_use]
    pub const fn span(self) -> talkbank_model::Span {
        self.0.span()
    }
}

impl PartialEq for RetraceMarker<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.lexeme() == other.lexeme()
    }
}

/// A bracketed construct, classified once by the token-to-AST producer.
#[derive(Debug, Clone, Serialize)]
pub enum ParsedAnnotation<'a> {
    /// A shared scoped annotation plus its original source lexeme.
    Scoped(ScopedAnnotationParsed<'a>),
    /// Retrace markers change the preceding content structure. The marker is
    /// kept as written (`[/]`, `[//]`, ...), for placement.
    Retrace(RetraceKind, RetraceMarker<'a>),
    /// A replacement changes the word's structure.
    Replacement(ReplacementParsed<'a>),
    /// An utterance language code: payload `eng`, lexeme `[- eng]`.
    Langcode(crate::token::Extracted<'a>),
    /// An utterance postcode, with its lexeme.
    Postcode(crate::token::PostcodeToken<'a>),
}

/// A replacement admitted by the word grammar, nonempty by construction. Its
/// complete source lexeme is retained at admission, including delimiters and
/// whitespace; later consumers never reconstruct its spelling.
#[derive(Debug, Clone, Serialize)]
pub struct ReplacementParsed<'a> {
    first: Box<WordWithAnnotations<'a>>,
    rest: Vec<WordWithAnnotations<'a>>,
    #[serde(serialize_with = "serialize_word_source")]
    lexeme: crate::source_text::SourceSlice<'a>,
}

/// Delimiters must belong to the parser source in authored order.
#[derive(Debug)]
pub(crate) struct RefusedReplacementSource;

impl<'a> ReplacementParsed<'a> {
    pub(crate) fn new(
        source: crate::source_text::SourceText<'a>,
        begin: &'a str,
        first: WordWithAnnotations<'a>,
        rest: Vec<WordWithAnnotations<'a>>,
        end: &'a str,
    ) -> Result<Self, RefusedReplacementSource> {
        let enclosure =
            super::Enclosure::new(source, begin, end).map_err(|_| RefusedReplacementSource)?;
        Ok(Self {
            first: Box::new(first),
            rest,
            lexeme: enclosure.source(),
        })
    }

    /// The complete extent retained at admission.
    #[must_use]
    pub const fn span(&self) -> talkbank_model::Span {
        self.lexeme.span()
    }

    /// The construct's extent in `source`, from `[:` through `]`; `None` when
    /// its retained lexeme is not a slice of `source`.
    #[must_use]
    pub fn span_in(
        &self,
        source: crate::source_text::SourceText<'_>,
    ) -> Option<talkbank_model::Span> {
        source.span_of(self.lexeme.text())
    }

    /// The required first word, admitted by the replacement grammar.
    #[must_use]
    pub fn first(&self) -> &WordWithAnnotations<'a> {
        &self.first
    }

    /// Additional intended words, in authored order.
    #[must_use]
    pub fn rest(&self) -> &[WordWithAnnotations<'a>] {
        &self.rest
    }

    /// Exact source bytes retained when the replacement was admitted.
    #[must_use]
    pub const fn lexeme(&self) -> &'a str {
        self.lexeme.text()
    }
}

/// A shared semantic annotation with its original lexeme for parser placement.
/// The native parser owns source evidence, not a second annotation vocabulary.
#[derive(Debug, Clone, Serialize)]
pub struct ScopedAnnotationParsed<'a> {
    annotation: talkbank_model::ContentAnnotation,
    #[serde(serialize_with = "serialize_word_source")]
    lexeme: crate::source_text::SourceSlice<'a>,
}

impl<'a> ParsedAnnotation<'a> {
    /// The annotation as written, preserving delimiters and whitespace.
    #[must_use]
    pub fn chat_text(&self) -> String {
        match self {
            Self::Scoped(scoped) => scoped.lexeme().to_owned(),
            Self::Retrace(_, marker) => marker.lexeme().to_owned(),
            Self::Replacement(replacement) => replacement.lexeme().to_owned(),
            Self::Langcode(code) => code.lexeme().to_owned(),
            Self::Postcode(postcode) => postcode.lexeme().to_owned(),
        }
    }

    /// The annotation as written in `source`, delimiters included; `None`
    /// when its slices are not from `source`. This borrows the same exact
    /// bytes that [`Self::chat_text`] returns as an owned string.
    #[must_use]
    #[cfg(test)]
    pub fn source_text(&self, source: crate::source_text::SourceText<'a>) -> Option<&'a str> {
        match source.slice(self.span_in(source)?.to_range()) {
            Ok(slice) => Some(slice.text()),
            Err(_) => None,
        }
    }

    /// Where the annotation is in `source`: its lexeme, or for a replacement
    /// the extent from `[:` through `]`. `None` when the slices are not from
    /// `source`.
    #[must_use]
    pub fn span_in(
        &self,
        source: crate::source_text::SourceText<'_>,
    ) -> Option<talkbank_model::Span> {
        match self {
            Self::Scoped(scoped) => source.span_of(scoped.lexeme()),
            Self::Retrace(_, marker) => source.span_of(marker.lexeme()),
            Self::Replacement(replacement) => replacement.span_in(source),
            Self::Langcode(code) => source.span_of(code.lexeme()),
            Self::Postcode(postcode) => source.span_of(postcode.lexeme()),
        }
    }

    /// Shared scoped annotations, distinct from structural parser constructs.
    #[must_use]
    #[cfg(test)]
    pub const fn scoped(&self) -> Option<&ScopedAnnotationParsed<'a>> {
        match self {
            Self::Scoped(scoped) => Some(scoped),
            Self::Retrace(..) | Self::Replacement(_) | Self::Langcode(_) | Self::Postcode(_) => {
                None
            }
        }
    }
}

impl<'a> ScopedAnnotationParsed<'a> {
    pub(crate) fn admit(
        annotation: talkbank_model::ContentAnnotation,
        lexeme: crate::source_text::SourceSlice<'a>,
    ) -> Option<Self> {
        if matches!(annotation, talkbank_model::ContentAnnotation::Unknown(_)) {
            return None;
        }
        Some(Self { annotation, lexeme })
    }

    /// Shared semantic payload, already constructed by token admission.
    #[must_use]
    pub const fn annotation(&self) -> &talkbank_model::ContentAnnotation {
        &self.annotation
    }

    /// The marker as written, including its delimiters.
    #[must_use]
    pub const fn lexeme(&self) -> &'a str {
        self.lexeme.text()
    }

    /// Coordinates retained when the annotation was admitted by the parser.
    #[must_use]
    pub const fn span(&self) -> talkbank_model::Span {
        self.lexeme.span()
    }
}

impl<'a> ParsedAnnotation<'a> {}

/// A shortening as the word-body scanner read it, before placement: each
/// parenthesis and linkage join as the slice it was read from, so the
/// converter can locate it, and the body nonempty by construction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShorteningParsed<'a> {
    pub(crate) open: &'a str,
    pub(crate) body: talkbank_model::model::NonEmptyVec<ShorteningBodyItem<'a>>,
    pub(crate) close: &'a str,
}

/// One item of a shortening's body: text, or a `_` as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ShorteningBodyItem<'a> {
    /// Word text between joins.
    Text(WrittenWordText),
    /// A linkage join, the same item as a `_` outside a shortening.
    Linkage(&'a str),
}

/// A single item inside a word body. Mirrors model `WordContent`.
///
/// Every marker carries its lexeme, the slice of the word it was read from,
/// so the converter can place it with `convert::locate`; the word itself is
/// placed from its `raw_text`, a slice of the same source on both parse paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum WordBodyItem<'a> {
    /// Plain text segment (e.g., "hello", "want")
    Text(WrittenWordText),
    /// A shortening (`(be)` in `(be)cause`): its parentheses as written and
    /// its nonempty body of text and linkage joins (`(a_b)c`).
    Shortening(ShorteningParsed<'a>),
    /// Syllable lengthening (:, ::, `:::)`: the run of colons as written.
    Lengthening(LengtheningRun<'a>),
    /// Compound marker (+), as written.
    CompoundMarker(&'a str),
    /// Stress marker (primary ˈ or secondary ˌ), as written.
    Stress(WordStressMarkerType, &'a str),
    /// Overlap point (⌈, ⌉, ⌊, ⌋ with optional index)
    OverlapPoint(super::WordOverlapPoint<'a>),
    /// Syllable pause (^), as written.
    SyllablePause(&'a str),
    /// Clitic boundary (~), as written.
    CliticBoundary(&'a str),
    /// Linkage marker (_), as written: joins the parts of one word.
    LinkageMarker(&'a str),
    /// CA element (single symbol like ↑, ↓, ≠, etc.), as written.
    CaElement(CAElementType, &'a str),
    /// CA delimiter (paired like °softer°, ∆faster∆, etc.), as written.
    CaDelimiter(CADelimiterType, &'a str),
    /// Word-internal underline begin (`␂␁`), as in `j␂␁a`.
    ///
    /// Underline markers glue to letters inside a word in CA transcripts, and
    /// the word-body scanner used to consume and DISCARD them with a
    /// "skip for now" comment. That silently unbalanced the underline check:
    /// a word-internal begin vanished while a word-initial end survived as a
    /// content-level marker, so `chatter validate --parser re2c` reported 768
    /// spurious E357 "unmatched underline end" across CA corpora that
    /// tree-sitter reads as clean.
    UnderlineBegin(&'a str),
    /// Word-internal underline end (`␂␂`). See [`WordBodyItem::UnderlineBegin`].
    UnderlineEnd(&'a str),
}

/// A nonempty run of lengthening colons, as written in the word.
///
/// The one owner of the proof the model's `WordLengthening` needs (a count of
/// at least one): the character scanner takes an admitted prefix, while the
/// subtoken builder requires whole-token admission through [`Self::new`].
/// The count is proven once, at admission, and stored, so
/// reading it has no fallible arm; it is the run's byte length (one byte per
/// colon), so it cannot drift from the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LengtheningRun<'a> {
    text: &'a str,
    count: std::num::NonZeroUsize,
}

impl<'a> LengtheningRun<'a> {
    /// `None` unless `run` is one or more colons and nothing else.
    #[must_use]
    #[cfg(test)]
    pub fn new(run: &'a str) -> Option<Self> {
        let (run, remainder) = Self::take_prefix(run)?;
        remainder.is_empty().then_some(run)
    }

    /// Admit the maximal leading colon run and retain the untouched remainder.
    /// `None` means the source does not start with a colon, including empty input.
    /// The source slice and nonzero count come from the same scan; consumers
    /// never reconstruct a run or turn failed admission into ordinary text.
    pub(crate) fn take_prefix(source: &'a str) -> Option<(Self, &'a str)> {
        let count =
            std::num::NonZeroUsize::new(source.bytes().take_while(|&byte| byte == b':').count())?;
        // Every consumed byte is ASCII ':', so this is a UTF-8 boundary in
        // the same source, including when the remainder starts with Unicode.
        let (text, remainder) = source.split_at(count.get());
        Some((Self { text, count }, remainder))
    }

    /// The colons as written, for placement.
    #[must_use]
    pub const fn text(self) -> &'a str {
        self.text
    }

    /// How many colons.
    #[must_use]
    pub const fn count(self) -> std::num::NonZeroUsize {
        self.count
    }
}

/// The AST serializes the run as written; the count is derived from it.
impl Serialize for LengtheningRun<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.text)
    }
}

#[cfg(test)]
mod lengthening_run_tests {
    use super::LengtheningRun;

    /// Guards: Lengthening admission refuses empty or mixed text and retains a positive colon
    ///   count.
    /// Kind: boundary
    /// Not a type: `LengtheningRun` and `ReplacementParsed` retain admitted lexical shape and source
    ///   ownership through read-only projection. Empty letters whitespace and one or three literal
    ///   colons exercise the raw text edge.
    /// State: none
    /// Concurrency: none
    #[test]
    fn only_a_nonempty_run_of_colons_admits() -> Result<(), Box<dyn std::error::Error>> {
        for rejected in ["", "a:", ": ", "::a", " "] {
            assert!(LengtheningRun::new(rejected).is_none(), "{rejected:?}");
        }
        let run = LengtheningRun::new(":::").ok_or("expected three colons to admit")?;
        assert_eq!(run.count().get(), 3);
        assert_eq!(run.text(), ":::");
        assert_eq!(
            LengtheningRun::new(":")
                .ok_or("expected one colon to admit")?
                .count()
                .get(),
            1
        );
        Ok(())
    }

    /// Guards: Lengthening prefix admission borrows exactly the leading colon run and remainder.
    /// Kind: boundary
    /// Not a type: `LengtheningRun` and `ReplacementParsed` retain admitted lexical shape and source
    ///   ownership through read-only projection. Accented text emoji spaces and trailing colons
    ///   exercise UTF-8 consumption and pointer provenance.
    /// State: none
    /// Concurrency: none
    #[test]
    fn prefix_admission_retains_the_unconsumed_source() -> Result<(), Box<dyn std::error::Error>> {
        for source in ["", "a:", "😀::"] {
            assert!(LengtheningRun::take_prefix(source).is_none());
        }
        for (source, expected_run, expected_remainder) in [
            (":", ":", ""),
            (":::é", ":::", "é"),
            ("::😀a", "::", "😀a"),
            (": a:", ":", " a:"),
        ] {
            let (run, remainder) =
                LengtheningRun::take_prefix(source).ok_or("expected leading colons")?;
            assert_eq!(run.text(), expected_run);
            assert_eq!(run.count().get(), expected_run.len());
            assert_eq!(remainder, expected_remainder);
            assert_eq!(run.text().as_ptr(), source.as_ptr());
            assert_eq!(remainder.as_ptr(), source[expected_run.len()..].as_ptr());
            assert_eq!(LengtheningRun::new(source).is_some(), remainder.is_empty());
        }
        Ok(())
    }
}

#[cfg(test)]
mod replacement_source_tests {
    use super::*;
    use crate::source_text::SourceText;

    /// Guards: Replacement admission retains exact spacing and refuses foreign or reversed source
    ///   delimiters.
    /// Kind: contract
    /// Not a type: `LengtheningRun` and `ReplacementParsed` retain admitted lexical shape and source
    ///   ownership through read-only projection. Native reference replacement bytes and
    ///   equal-content foreign allocations exercise identity admission JSON shape and explicit
    ///   unlocated recovery.
    /// State: none
    /// Concurrency: none
    #[test]
    fn replacement_admission_retains_bytes_and_refuses_foreign_or_reversed_delimiters()
    -> Result<(), Box<dyn std::error::Error>> {
        let reference = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/annotation/errors-and-replacements.cha"
        ));
        // Whitespace variation of the reference's existing multiword replacement.
        // Interior runs vary; the last word meets `]` directly here (padding
        // before `]` is accepted and trimmed, ruling of 2026-11-18).
        let source = reference.replace("[: a+er b]", "[:  a+er  b]");
        let line = source
            .split_inclusive('\n')
            .find(|line| line.contains("[:  a+er"))
            .ok_or("expected a line holding the multiword replacement")?;
        let parsed = crate::parser::parse_main_tier_with_source(line)
            .ok_or("expected the main tier line to parse with source")?;
        let replacement = parsed
            .main_tier
            .tier()
            .tier_body
            .contents
            .iter()
            .find_map(|item| {
                let crate::ast::ContentItem::Word(word) = item else {
                    return None;
                };
                word.replacement()
            })
            .ok_or("expected a word carrying a replacement")?;
        let annotation = ParsedAnnotation::Replacement(replacement.clone());
        let expected = "[:  a+er  b]";
        assert_eq!(annotation.chat_text(), expected);
        assert_eq!(annotation.source_text(parsed.source()), Some(expected));
        assert_eq!(replacement.lexeme(), expected);
        assert_eq!(
            replacement.span_in(parsed.source()),
            Some(replacement.span())
        );
        let encoded = serde_json::to_value(replacement)?;
        assert_eq!(encoded["lexeme"], expected);
        assert_eq!(
            encoded.as_object().ok_or("expected a JSON object")?.len(),
            3
        );

        let foreign = line.to_owned();
        assert_eq!(annotation.source_text(SourceText::new(&foreign)), None);
        let orphan = crate::ast::ContentItem::OrphanAnnotation(annotation.clone());
        let talkbank_model::UtteranceContent::OrphanAnnotation(raw) =
            crate::convert::content_item_to_model(
                &orphan,
                SourceText::new(&foreign),
                &talkbank_model::NullErrorSink,
            )
        else {
            return Err("orphan must remain explicit recovery content".into());
        };
        assert_eq!(raw.source(), expected);
        assert!(raw.location().span().is_none());

        let lexeme = replacement.lexeme();
        let begin = &lexeme[..2];
        let end = &lexeme[lexeme.len() - 1..];
        for (source, begin, end) in [
            (SourceText::new(&foreign), begin, end),
            (parsed.source(), end, begin),
        ] {
            assert!(
                ReplacementParsed::new(
                    source,
                    begin,
                    replacement.first().clone(),
                    replacement.rest().to_vec(),
                    end,
                )
                .is_err()
            );
        }
        Ok(())
    }
}
