//! Which mark governs a word's language: the ONE precedence decision.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Language_Switching>
//! - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single>

use std::borrow::Borrow;

use super::{LanguageResolutionOutcome, LanguageResolutionScope, ShortcutObservation};
use crate::model::{CodeSwitchSpan, Separator, Word};
use crate::{LanguageCode, LanguageSource, UtteranceLanguage, WordLanguageMarker};

/// Which mark governs a word's language, decided ONCE.
///
/// The precedence (a word's own marker, else an enclosing span, else the
/// utterance) used to be written twice inside metadata computation alone: once
/// to pick the marker that resolves the CODE, and again to pick the
/// `LanguageSource` that records the PROVENANCE. Two implementations of one
/// rule, twenty lines apart, computed from the same two inputs, with nothing
/// tying them together. Changing one order silently produced a record whose
/// code came from the span while its source said the word: a wrong value in the
/// exact field whose only job is to say where the value came from.
///
/// It lives HERE, rather than beside either caller, because there are now two:
/// metadata computation and word VALIDATION. Validation had no notion of an
/// enclosing span at all, so `E220`/`E763` gated on the tier's language while
/// the metadata for the same word recorded the span's. That is the same
/// disagreement one level up, and keeping the rule in one place is what makes
/// it unconstructible rather than merely unlikely.
///
/// Deciding once and deriving both answers is the point; do not add a second
/// route that computes either half independently.
pub(crate) struct GoverningMarker<'a> {
    mark: Mark<&'a WordLanguageMarker, &'a CodeSwitchSpan>,
    enclosing: Option<&'a CodeSwitchSpan>,
}

impl<'a> GoverningMarker<'a> {
    /// The one precedence decision.
    ///
    /// Takes the enclosing span directly rather than a `LanguageScope`, which
    /// is the walk's threading device: word validation holds an `Option` and
    /// the walk holds the enum, and mapping between them at each call site gave
    /// "absent means the utterance governs" two owners.
    pub(crate) fn of(word: &'a Word, enclosing: Option<&'a CodeSwitchSpan>) -> Self {
        let mark = match (word.language_marker(), enclosing) {
            (Some(own), _) => Mark::Own(own, word.location),
            (None, Some(span)) => Mark::Span(span, word.location),
            (None, None) => Mark::Utterance,
        };
        Self { mark, enclosing }
    }

    /// Resolve the admitted word position under this governing mark.
    ///
    /// THE ONLY ROUTE to a word's language, and that is the point rather than a
    /// convenience. While a `resolve_word_language(word, ..)` existed beside
    /// it, a caller could ask the question without saying what scope it was
    /// asking under, and two did. One of them, `debug fix-s`, then CORRUPTED
    /// data: given `<how@s:fra to@s:fra> [@s:eng]` it resolved both words
    /// unscoped to `fra`, wrote `[- fra]`, stripped the `@s:fra` suffixes, and
    /// left the words inside a `[@s:eng]` span that now governed them. A
    /// transform advertised as a normalization changed every word it touched
    /// from French to English, and nothing objected, because the question it
    /// asked had no place to put the span.
    ///
    /// Taking the marker from `self` rather than as a parameter is what closes
    /// that: a caller supplies neither an independent marker nor a second
    /// word/location. The admitted marked position owns both payload and anchor.
    /// Resolve while preserving unavailable declaration evidence. Explicit
    /// markers remain independently checkable; rejected declarations cannot
    /// justify shortcut-language diagnostics.
    pub(crate) fn resolve_in_scope(
        &self,
        scope: &LanguageResolutionScope<'_>,
    ) -> LanguageResolutionOutcome {
        self.mark.resolve_in_scope(scope)
    }

    /// The governing shortcut, even when its language cannot be resolved.
    pub(crate) fn shortcut(&self) -> Option<ShortcutScope> {
        self.mark.shortcut()
    }

    /// Resolve for validation and report an explicit repetition when the
    /// same scope would supply that language without the word marker.
    pub(crate) fn resolve_for_validation(
        &self,
        tier_language: Option<&LanguageCode>,
        declaration: Result<
            crate::model::DeclaredLanguagesRef<'_>,
            crate::model::LanguageDeclarationError,
        >,
    ) -> LanguageResolutionOutcome {
        let scope = LanguageResolutionScope::new(tier_language, declaration);
        let mut outcome = self.resolve_in_scope(&scope);
        if !outcome.diagnostics.is_empty() {
            return outcome;
        }
        let Mark::Own(WordLanguageMarker::Explicit(code), location) = self.mark else {
            return outcome;
        };
        let inherited = match self.enclosing {
            Some(CodeSwitchSpan::Explicit(code)) => Some(code),
            Some(CodeSwitchSpan::Shortcut) => match scope.shortcut() {
                ShortcutObservation::Alternate(code) => Some(code),
                ShortcutObservation::NoDeclaration
                | ShortcutObservation::UnusableDeclaration
                | ShortcutObservation::NoTierLanguage
                | ShortcutObservation::Tertiary(_)
                | ShortcutObservation::NoAlternate => None,
            },
            None => tier_language,
        };
        if inherited == Some(code) {
            outcome.diagnostics.push(
                crate::ParseError::at_location(
                    crate::ErrorCode::RedundantExplicitWordLanguage,
                    location,
                    format!(
                        "Explicit word marker @s:{} repeats the active language",
                        code.as_str()
                    ),
                )
                .with_suggestion("Remove the redundant word-level language marker"),
            );
        }
        outcome
    }

    /// Where the resolved language came from.
    ///
    /// The span variants are deliberately distinct from the word ones: the
    /// resolved CODE is identical either way and the provenance is not, so a
    /// consumer asking "did the transcriber mark this word, or the span around
    /// it?" can tell.
    pub(crate) const fn source(
        &self,
        resolution: &crate::validation::LanguageResolution,
        utterance_language: &UtteranceLanguage,
    ) -> LanguageSource {
        // An unresolved language has no provenance to report: naming a source
        // for a value that does not exist is the fabrication this field exists
        // to prevent. This half used to live at the one call site, so the next
        // producer of a `LanguageSource` would have re-written it.
        if matches!(
            resolution,
            crate::validation::LanguageResolution::Unresolved
        ) {
            return LanguageSource::Unresolved;
        }
        match &self.mark {
            Mark::Own(WordLanguageMarker::Shortcut, _) => LanguageSource::WordShortcut,
            Mark::Own(
                WordLanguageMarker::Explicit(_)
                | WordLanguageMarker::Multiple(_)
                | WordLanguageMarker::Ambiguous(_),
                _,
            ) => LanguageSource::WordExplicit,
            Mark::Span(CodeSwitchSpan::Shortcut, _) => LanguageSource::SpanShortcut,
            Mark::Span(CodeSwitchSpan::Explicit(_), _) => LanguageSource::SpanExplicit,
            Mark::Utterance => utterance_language.source(),
        }
    }
}

/// Which mark governs a word's language, OWNED, carrying the span it was born
/// with.
///
/// This is the public face of the precedence rule; `GoverningMarker` is the
/// borrowed form used inside this crate's hot validation path, and is
/// deliberately NOT public.
///
/// # Why the span rides along
///
/// The resolver needs a span to place diagnostics. An earlier design took it as
/// a PARAMETER, and a caller then had to hand-pair a mark with the right span:
/// `words[0].mark.resolve(words[1].span, ..)` type-checked and anchored every
/// diagnostic at the wrong offset, with nothing but a reviewer to notice. The
/// span is captured in [`GoverningMark::of`] from the same `word` that decided
/// the mark, so the pairing is not maintained by convention; there is no
/// parameter left to get wrong.
///
/// # Why it is opaque
///
/// BOTH constructors take the enclosing span: [`GoverningMark::of`] for a word
/// and [`GoverningMark::of_separator`] for a separator. There is therefore no
/// way to obtain a value of this type, and so no way to resolve a language,
/// without having answered the scope question. An earlier version of this
/// paragraph said "the only constructor is `of`" while a second public
/// constructor sat sixty lines below it, which is the check this very paragraph
/// tells the reader to run. A
/// previous doc claimed `GoverningMarker` was already "the ONLY route"; it was
/// not, because its variants were public and any crate could build one
/// directly. A proof type is only as strong as its weakest constructor, and a
/// public variant is a constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoverningMark {
    mark: Mark<WordLanguageMarker, CodeSwitchSpan>,
}

/// The shared state shape for borrowed and owned governing marks.
/// Private: consumers cannot independently pair a marker and diagnostic location.
///
/// THE SPAN LIVES ON THE MARKED VARIANTS, not beside them. A span exists to
/// anchor a diagnostic, only a marker can raise one, and `Utterance` means
/// there is no marker, so a span there could never be read. It used to sit in a
/// sibling field, which forced a `utterance_governed` constructor to supply
/// `Span::DUMMY` for a word that has no position; `Span::DUMMY` is `{0, 0}`, a
/// perfectly legal position at byte 0, so a synthetic word's diagnostic would
/// have anchored at the start of the file indistinguishably from a real one.
/// Nothing caught that because nothing could: the only reason it never fired is
/// that the no-marker path happens to emit no diagnostics, a fact no type
/// recorded. Now the sentinel has nowhere to go.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mark<OwnMarker, SpanMarker> {
    Own(OwnMarker, crate::Location),
    Span(SpanMarker, crate::Location),
    /// No marker, and therefore no span: nothing here can place a diagnostic.
    Utterance,
}

impl<OwnMarker: Borrow<WordLanguageMarker>, SpanMarker: Borrow<CodeSwitchSpan>>
    Mark<OwnMarker, SpanMarker>
{
    fn shortcut(&self) -> Option<ShortcutScope> {
        match self {
            Self::Own(own, _) => match own.borrow() {
                WordLanguageMarker::Shortcut => Some(ShortcutScope::Word),
                WordLanguageMarker::Explicit(_)
                | WordLanguageMarker::Multiple(_)
                | WordLanguageMarker::Ambiguous(_) => None,
            },
            Self::Span(span, _) => match span.borrow() {
                CodeSwitchSpan::Shortcut => Some(ShortcutScope::Span),
                CodeSwitchSpan::Explicit(_) => None,
            },
            Self::Utterance => None,
        }
    }

    /// Resolve the admitted marked position directly, without reclassifying it.
    /// The producing marker stays borrowed in either scope.
    fn resolve_in_scope(&self, scope: &LanguageResolutionScope<'_>) -> LanguageResolutionOutcome {
        match self {
            Self::Own(own, location) => scope.word_marker(own.borrow(), *location),
            Self::Span(span, location) => scope.span_marker(span.borrow(), *location),
            Self::Utterance => scope.unmarked(),
        }
    }
}

/// Which KIND of mark governs, with no payload.
///
/// For consumers that must branch on the kind (Batchalign restores a word's
/// surface text only when the WORD itself carried markers) without being able
/// to construct a governing mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoverningMarkKind {
    /// The word carries its own `@s` / `@s:code`.
    Own,
    /// An enclosing `<...> [@s]` span governs it.
    Span,
    /// Neither; the utterance governs.
    Utterance,
}

/// Where a bare `@s` (a shortcut with no code) that governs a word sits.
///
/// A bare shortcut means "the other of the first two declared languages",
/// so what such a word resolves to depends on the `@Languages` order; a
/// consumer comparing orders needs to find exactly these words, whichever
/// language they resolve to and whether or not they resolve at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutScope {
    /// The word's own `word@s`.
    Word,
    /// An enclosing `<...> [@s]` span (the word has no mark of its own).
    Span,
}

impl GoverningMark {
    /// Whether a bare `@s` governs this word, and where it sits; `None` for
    /// an explicit code, several codes, or no mark (the utterance governs).
    #[must_use]
    pub fn shortcut(&self) -> Option<ShortcutScope> {
        self.mark.shortcut()
    }

    /// The one precedence decision, capturing the word's span.
    #[must_use]
    pub fn of(word: &Word, enclosing: Option<&CodeSwitchSpan>) -> Self {
        let mark = match GoverningMarker::of(word, enclosing).mark {
            Mark::Own(own, location) => Mark::Own(own.clone(), location),
            Mark::Span(span, location) => Mark::Span(span.clone(), location),
            Mark::Utterance => Mark::Utterance,
        };
        Self { mark }
    }

    /// The mark for a SEPARATOR, which carries no `@s` by construction.
    ///
    /// Takes the separator itself, not a bare span, and that is the whole
    /// design. The first version of this took `(span: Span, enclosing: ..)` and
    /// never consulted any word's `lang`, so
    /// `without_own_marker(word.span, None)` on a word carrying `@s:fra`
    /// returned `Utterance`. That is not a misplaced diagnostic; it is a WRONG
    /// LANGUAGE, and it is the same corruption `debug fix-s` produced and that
    /// this type exists to prevent. A public constructor that can fabricate the
    /// very defect the type is named for is the weakest possible constructor.
    ///
    /// `Separator` has no `lang` field, so "carries no own marker" is now a
    /// property of the ARGUMENT TYPE rather than a promise in this paragraph. A
    /// `Word` cannot be passed here at all.
    #[must_use]
    pub fn of_separator(separator: &Separator, enclosing: Option<&CodeSwitchSpan>) -> Self {
        let mark = match enclosing {
            Some(enclosing) => Mark::Span(enclosing.clone(), separator.location()),
            None => Mark::Utterance,
        };
        Self { mark }
    }

    /// Which kind of mark this is.
    #[must_use]
    pub const fn kind(&self) -> GoverningMarkKind {
        match &self.mark {
            Mark::Own(..) => GoverningMarkKind::Own,
            Mark::Span(..) => GoverningMarkKind::Span,
            Mark::Utterance => GoverningMarkKind::Utterance,
        }
    }

    /// Resolve the language, at the span this mark was born with.
    #[must_use]
    pub fn resolve(
        &self,
        tier_language: Option<&LanguageCode>,
        declared_languages: &[LanguageCode],
    ) -> LanguageResolutionOutcome {
        self.resolve_with_declaration(
            tier_language,
            crate::model::DeclaredLanguagesRef::new(declared_languages),
        )
    }

    /// Resolve using the admitted declaration or its explicit unavailability.
    #[must_use]
    pub fn resolve_with_declaration(
        &self,
        tier_language: Option<&LanguageCode>,
        declared_languages: Result<
            crate::model::DeclaredLanguagesRef<'_>,
            crate::model::LanguageDeclarationError,
        >,
    ) -> LanguageResolutionOutcome {
        self.mark.resolve_in_scope(&LanguageResolutionScope::new(
            tier_language,
            declared_languages,
        ))
    }
}
