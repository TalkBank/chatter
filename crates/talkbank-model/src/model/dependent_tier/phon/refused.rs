//! Lowering of Phon companion tier lines, shared by both parser backends, and
//! the typed refusal a rejected line carries into validation.
//!
//! # Why the refusal travels with the tier
//!
//! The Phon specification orders its rules: source presence, then a pause
//! inside a phonetic group, then grammar, then the rest, and exactly one of
//! the first three stops a companion tier. A parser cannot honour that order,
//! because presence and group pauses are facts about OTHER tiers of the
//! utterance. So a parser reports nothing about a companion body the Phon
//! grammar refuses. It calls [`PhonTierKind::lower`], which keeps the reason
//! inside the recovery variant, and the validation edge that already owns
//! presence and group pauses reports the grammar rule after them, by number.
//!
//! # The lowering is total
//!
//! [`PhonTierKind::lower`] returns exactly one tier for every line. The two
//! backends attach what it returns and decide nothing else, so they cannot
//! disagree about whether a line is kept, as which variant, or with which
//! diagnostic.
//!
//! # One function of the retained line
//!
//! The refusal is derived from the retained source line alone. Both backends
//! therefore produce the same model value for the same line, and JSON
//! readback, which keeps only the line, re-derives the same refusal instead
//! of defaulting it.
//!
//! # The line belongs to its tier
//!
//! A retained line is an [`UnparsedTier`], which is one labelled tier line
//! by its own constructor. It is first read as [`JudgedLine`], and that
//! reading checks that the line's own label is the label of the tier it is
//! retained for. A `%com` line cannot be held as an unparsed `%modsyl` tier,
//! from a parser or from JSON: [`PhonLabelMismatch`] is the only other
//! result. The
//! relation `K` (not the grammar, which `%modsyl` and `%phosyl` share) is
//! the type parameter, so a `%modsyl` line is not a `%phosyl` refusal either.
//!
//! A parser that offers a line under the wrong kind has a defect. The
//! lowering reports it as an internal error and keeps the line as unparsed
//! text under the label the line itself carries, so the line still
//! roundtrips.

use std::fmt;
use std::marker::PhantomData;

use serde::{Deserialize, Serialize};

use crate::generated::phon_tier_labels::PhonTierKind;
use crate::model::dependent_tier::unparsed::{capitalized, retained_line_schema};
use crate::model::dependent_tier::{
    DependentTier, ObservedTierLine, UnparsedTier, UnreadableTextTier,
};
use crate::model::{NonEmptyVec, SemanticEq};
use crate::{ErrorCode, ErrorSink, Location, ParseError, Span, SpanShift};

use super::companion::PhonCompanionTier;
use super::identity::PhonRelation;
use super::{
    PhoalnParseError, PhointGroup, PhointParseError, PhonBody, PhonTierBody, SylContentError,
    SylWordText, WordAlignment, parse_phoaln_content, parse_phoint_content, parse_syl_content,
};

mod sealed {
    /// The three section grammars are a closed set owned by this module.
    pub trait Sealed {}
}

/// One section grammar of the Phon specification: what a body parses into
/// and how a refusal is described.
///
/// Sealed: [`SylGrammar`], [`PhoalnGrammar`] and [`PhointGrammar`] are the
/// only implementations, one per section. The rule number a refusal breaks
/// is not stated here: it belongs to the tier kind
/// ([`PhonTierKind::grammar_rule`]).
pub trait PhonBodyGrammar: sealed::Sealed {
    /// One parsed element of the body (a word or a group).
    type Item;
    /// Why the section grammar refused a body.
    type Error: fmt::Display + fmt::Debug + Clone + PartialEq;
    /// Apply the section grammar to a body. The body is nonempty by its
    /// type, and so is what it parses into.
    fn parse(body: PhonBody<'_>) -> Result<NonEmptyVec<Self::Item>, Self::Error>;
}

/// Section 1 grammar (`syltier`), shared by `%modsyl` and `%phosyl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SylGrammar {}

/// Section 2 grammar (`alntier`), for `%phoaln`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoalnGrammar {}

/// Section 3 grammar (`inttier`), for `%phoint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhointGrammar {}

impl sealed::Sealed for SylGrammar {}
impl sealed::Sealed for PhoalnGrammar {}
impl sealed::Sealed for PhointGrammar {}

impl PhonBodyGrammar for SylGrammar {
    type Item = SylWordText;
    type Error = SylContentError;
    fn parse(body: PhonBody<'_>) -> Result<NonEmptyVec<SylWordText>, SylContentError> {
        parse_syl_content(body)
    }
}

impl PhonBodyGrammar for PhoalnGrammar {
    type Item = WordAlignment;
    type Error = PhoalnParseError;
    fn parse(body: PhonBody<'_>) -> Result<NonEmptyVec<WordAlignment>, PhoalnParseError> {
        parse_phoaln_content(body)
    }
}

impl PhonBodyGrammar for PhointGrammar {
    type Item = PhointGroup;
    type Error = PhointParseError;
    fn parse(body: PhonBody<'_>) -> Result<NonEmptyVec<PhointGroup>, PhointParseError> {
        parse_phoint_content(body)
    }
}

/// What the backend's own syntax layer established about a companion line,
/// before any Phon grammar is consulted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhonLineSyntax {
    /// The line is well-formed CHAT tier text: prefix, separator, text body.
    Clean,
    /// The backend recovered from damage inside this line and has reported it.
    Damaged,
}

/// Why a Phon companion line is retained as source instead of a parsed tier.
///
/// Three different situations, each with its own variant and its own
/// message, so a diagnostic never describes a line as something it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhonRefusal<E> {
    /// The backend that read the line recovered from damage inside it and
    /// reported that damage itself. The line's text, read on its own, gives
    /// the section grammar nothing to refuse: the body satisfies it, or the
    /// line has no body.
    ///
    /// This is also what a retained line with such text reads back as from
    /// JSON. A parser retains a line the grammar accepts only for damage it
    /// reported, and the wire keeps the line alone, so that is the one
    /// reading that makes serialize-then-deserialize the identity.
    ReportedDamage,
    /// The line has no `:<TAB>` after its label, so it has no body for the
    /// section grammar to read.
    NoSeparator,
    /// The line is CHAT tier text whose body the section grammar refuses.
    Grammar(E),
}

/// The grammar error type of the relation `K`.
type GrammarError<K> = <<K as PhonRelation>::Grammar as PhonBodyGrammar>::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a {} line was expected, but the retained line is not labelled {}", .0.prefix(), .0.prefix())]
struct IncorrectPhonLabel(PhonTierKind);

/// A retained line whose label is not the label of the tier it was offered
/// as. The line is handed back so the caller keeps it.
///
/// From JSON this is a refused document. From a parser it is a defect of
/// that parser, which [`PhonTierKind::lower`] reports and survives.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{kind}")]
pub struct PhonLabelMismatch {
    kind: IncorrectPhonLabel,
    line: UnparsedTier,
}

impl PhonLabelMismatch {
    /// The tier kind the line was offered as.
    #[must_use]
    pub const fn expected(&self) -> PhonTierKind {
        self.kind.0
    }

    /// The line, returned to the caller unchanged.
    #[must_use]
    pub fn into_line(self) -> UnparsedTier {
        self.line
    }
}

/// A Phon companion line that did not become a parsed tier, with the reason.
///
/// `K` is the relation the line belongs to. The fields are private and every
/// constructor goes through the private `JudgedLine`, reached through
/// [`PhonTierKind::lower`] and through deserialization. A caller cannot pair
/// a line with a refusal it did not earn, or hold a line under a tier whose
/// label the line does not carry.
///
/// On the wire this is exactly an [`UnparsedTier`]: the refusal is a function
/// of the retained line and is recomputed on readback, and a line with
/// another tier's label is refused.
#[derive(Deserialize)]
#[serde(try_from = "UnparsedTier", bound(deserialize = ""))]
pub struct RefusedPhonTier<K: PhonRelation> {
    raw: UnparsedTier,
    refusal: PhonRefusal<GrammarError<K>>,
    relation: PhantomData<fn() -> K>,
}

/// The syntax-clean reading of a line's body under one section grammar.
enum Judged<G: PhonBodyGrammar> {
    /// The body satisfies the section grammar, or is absent: an absent body
    /// is the tier that declares nothing ([`PhonTierBody::Empty`]), which
    /// the empty-content rules judge.
    Grammatical(PhonTierBody<G::Item>),
    /// The line has no `:<TAB>` after its label to take a body from.
    NoEnvelope,
    /// The body is present and the section grammar refuses it.
    Ungrammatical(G::Error),
}

impl<G: PhonBodyGrammar> Judged<G> {
    /// Why a line with this reading is retained when it is not to become a
    /// parsed tier. A grammar refusal or a missing separator is given in
    /// preference to the backend's damage, because each names a defect in
    /// the source text; reported damage alone is the reason only when the
    /// text gives no reason of its own.
    fn refusal(self) -> PhonRefusal<G::Error> {
        match self {
            Self::Grammatical(_) => PhonRefusal::ReportedDamage,
            Self::NoEnvelope => PhonRefusal::NoSeparator,
            Self::Ungrammatical(error) => PhonRefusal::Grammar(error),
        }
    }
}

/// An admitted line in either parser-borrowed or wire-owned storage.
trait PhonLineSource {
    fn label(&self) -> &str;
    fn body(&self) -> Option<&str>;
    fn location(&self) -> Location;
    fn into_owned(self) -> UnparsedTier;
}

impl PhonLineSource for ObservedTierLine<'_> {
    fn label(&self) -> &str {
        self.label().as_str()
    }
    fn body(&self) -> Option<&str> {
        self.body()
    }
    fn location(&self) -> Location {
        self.location()
    }
    fn into_owned(self) -> UnparsedTier {
        self.into_owned()
    }
}

impl PhonLineSource for UnparsedTier {
    fn label(&self) -> &str {
        self.label()
    }
    fn body(&self) -> Option<&str> {
        self.body()
    }
    fn location(&self) -> Location {
        self.location()
    }
    fn into_owned(self) -> UnparsedTier {
        self
    }
}

/// The admitted line owns its one section-grammar reading. Parser input
/// remains borrowed up to the branch that retains rejected source.
struct JudgedLine<K: PhonRelation, S> {
    raw: S,
    judged: Judged<K::Grammar>,
}

impl<K: PhonRelation, S: PhonLineSource> JudgedLine<K, S> {
    /// Check the relation once before applying its grammar.
    fn of(raw: S) -> Result<Self, S> {
        if raw.label() != K::KIND.key() {
            return Err(raw);
        }
        let judged = match raw.body() {
            None => Judged::NoEnvelope,
            Some(body) => match PhonBody::new(body) {
                // An absent body is the tier that declares nothing,
                // judged by the empty-content rules, never a grammar
                // refusal invented here. This is the one place that
                // state is made from a line.
                Err(_) => Judged::Grammatical(PhonTierBody::Empty),
                Ok(body) => match K::Grammar::parse(body) {
                    // The grammar's proof of nonemptiness is kept.
                    Ok(items) => Judged::Grammatical(PhonTierBody::Declared(items)),
                    Err(error) => Judged::Ungrammatical(error),
                },
            },
        };
        Ok(Self { raw, judged })
    }

    /// The parser route: the parsed tier of a clean, grammatical line, or
    /// the refusal of any other.
    fn lower(self, syntax: PhonLineSyntax) -> Result<K::Tier, RefusedPhonTier<K>> {
        match (self.judged, syntax) {
            (Judged::Grammatical(body), PhonLineSyntax::Clean) => {
                Ok(K::Tier::from_body(self.raw.location(), body))
            }
            (judged, PhonLineSyntax::Clean | PhonLineSyntax::Damaged) => Err(RefusedPhonTier {
                raw: self.raw.into_owned(),
                refusal: judged.refusal(),
                relation: PhantomData,
            }),
        }
    }

    /// The readback route. The recovery variant that holds the line already
    /// says it was refused, so there is no parsed result to produce: a line
    /// whose text gives no reason of its own can only have been retained
    /// for damage its parser reported ([`PhonRefusal::ReportedDamage`]).
    fn refused(self) -> RefusedPhonTier<K> {
        RefusedPhonTier {
            raw: self.raw.into_owned(),
            refusal: self.judged.refusal(),
            relation: PhantomData,
        }
    }
}

impl<K: PhonRelation> RefusedPhonTier<K> {
    /// Which tier this line is, read from the relation `K`.
    pub const fn kind(&self) -> PhonTierKind {
        K::KIND
    }

    /// The complete retained source line and its location.
    pub const fn raw(&self) -> &UnparsedTier {
        &self.raw
    }

    /// Location of the retained line, if known.
    pub const fn location(&self) -> crate::Location {
        self.raw.location()
    }

    /// Re-express the retained line's location without changing its contents.
    /// The refusal is a function of the text alone, so it is unaffected.
    #[must_use]
    pub fn map_location(mut self, project: impl FnOnce(Span) -> Span) -> Self {
        self.raw = self.raw.map_location(project);
        self
    }

    /// The recovery this refused line is: it withdraws the alignment trust
    /// of its own tier, whose health domain follows from the relation.
    pub(crate) const fn recovery(
        &self,
    ) -> crate::model::dependent_tier::unparsed::UnparsedRecovery<'_> {
        crate::model::dependent_tier::unparsed::UnparsedRecovery::PhonCompanion(
            K::KIND.health_tier(),
        )
    }

    /// Why the line is not a parsed tier.
    pub const fn refusal(&self) -> &PhonRefusal<GrammarError<K>> {
        &self.refusal
    }

    /// The grammar-rule diagnostic for this refusal, naming the tier and the
    /// rule number, both read from the relation.
    ///
    /// Only the validation edge that has already established source presence
    /// and the absence of a group pause may report it.
    pub(crate) fn grammar_diagnostic(&self) -> ParseError {
        let label = K::KIND.prefix();
        let rule = K::KIND.grammar_rule().citation();
        let message = match &self.refusal {
            PhonRefusal::Grammar(error) => {
                format!("malformed {label} content: {error} ({rule})")
            }
            PhonRefusal::NoSeparator => format!(
                "{label} has no ':<TAB>' after its label, so it has no content to match the Phon grammar ({rule})"
            ),
            PhonRefusal::ReportedDamage => format!(
                "{label} is retained as unparsed text because the parser reported damage on this line, so it is not read as a Phon tier ({rule})"
            ),
        };
        ParseError::at_location(
            ErrorCode::InvalidDependentTier,
            self.raw.location(),
            message,
        )
    }
}

impl<K: PhonRelation> TryFrom<UnparsedTier> for RefusedPhonTier<K> {
    type Error = PhonLabelMismatch;

    /// Readback of a retained recovery line: the same reading a parser's
    /// line gets, including the label check, then the refusal. That the
    /// text is one tier line is already proved by [`UnparsedTier`].
    fn try_from(raw: UnparsedTier) -> Result<Self, PhonLabelMismatch> {
        JudgedLine::of(raw)
            .map(JudgedLine::refused)
            .map_err(|line| PhonLabelMismatch {
                kind: IncorrectPhonLabel(K::KIND),
                line,
            })
    }
}

/// Written as the retained line and nothing else, from a borrow.
impl<K: PhonRelation> Serialize for RefusedPhonTier<K> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(serializer)
    }
}

// Manual impls: derives would demand the bounds of the uninhabited marker `K`.
impl<K: PhonRelation> Clone for RefusedPhonTier<K> {
    fn clone(&self) -> Self {
        Self {
            raw: self.raw.clone(),
            refusal: self.refusal.clone(),
            relation: PhantomData,
        }
    }
}

impl<K: PhonRelation> fmt::Debug for RefusedPhonTier<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RefusedPhonTier")
            .field("kind", &K::KIND)
            .field("raw", &self.raw)
            .field("refusal", &self.refusal)
            .finish()
    }
}

impl<K: PhonRelation> PartialEq for RefusedPhonTier<K> {
    fn eq(&self, other: &Self) -> bool {
        // The refusal is a function of the line, so comparing it adds nothing.
        self.raw == other.raw
    }
}

impl<K: PhonRelation> SemanticEq for RefusedPhonTier<K> {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.raw.semantic_eq(&other.raw)
    }
}

impl<K: PhonRelation> crate::model::SemanticDiff for RefusedPhonTier<K> {
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut crate::model::SemanticPath,
        report: &mut crate::model::SemanticDiffReport,
        ctx: &mut crate::model::SemanticDiffContext,
    ) {
        // The retained line is the whole semantic content.
        self.raw.semantic_diff_into(&other.raw, path, report, ctx);
    }
}

impl<K: PhonRelation> SpanShift for RefusedPhonTier<K> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        Ok(Self {
            raw: self.raw.try_map_spans(map)?,
            refusal: self.refusal,
            relation: PhantomData,
        })
    }
}

impl<K: PhonRelation> schemars::JsonSchema for RefusedPhonTier<K> {
    // The wire form is the retained line and nothing else. Each relation
    // has its own definition, because the schema can say what readback
    // enforces: the line carries this tier's label and is one tier line.
    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("Retained{}Line", capitalized(K::KIND.key())).into()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        format!("talkbank_model::RefusedPhonTier<{}>", K::KIND.key()).into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        // The shape every typed recovery payload has: the line, with the
        // label and one-line rule as its pattern. Why the line was not
        // parsed is recomputed from this text on read.
        retained_line_schema(K::KIND.key())
    }
}

impl<K: PhonRelation> super::super::WriteChat for RefusedPhonTier<K> {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.raw.write_chat(w)
    }
}

/// Lower one line as a tier of the relation `K`. The body of
/// [`PhonTierKind::lower`], which chooses `K` from the kind.
pub(super) fn lower_line<K: PhonRelation>(
    line: ObservedTierLine<'_>,
    syntax: PhonLineSyntax,
    errors: &(impl ErrorSink + ?Sized),
) -> DependentTier {
    match JudgedLine::<K, _>::of(line) {
        Ok(judged) => match judged.lower(syntax) {
            Ok(tier) => K::parsed_tier(tier),
            Err(refused) => K::refused_tier(refused),
        },
        // The caller chose the kind from a label its own syntax layer read,
        // and the line does not carry that label: a defect of the caller.
        // It is said once, here, and the line is marked unreadable under the
        // label it carries, keeping no text nothing may interpret.
        Err(line) => {
            errors.report(ParseError::at_location(
                ErrorCode::InternalError,
                line.location(),
                IncorrectPhonLabel(K::KIND).to_string(),
            ));
            DependentTier::UnreadableText(UnreadableTextTier::new(
                line.label().into_owned(),
                line.location(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(
        text: &str,
    ) -> Result<ObservedTierLine<'_>, crate::model::dependent_tier::UnparsedTierError> {
        ObservedTierLine::new(Location::Unlocated, text)
    }

    /// Lower a line that carries the kind's label: nothing is reported.
    fn lower(
        kind: PhonTierKind,
        text: &str,
        syntax: PhonLineSyntax,
    ) -> Result<DependentTier, Box<dyn std::error::Error>> {
        let errors = crate::ErrorCollector::new();
        let tier = kind.lower(line(text)?, syntax, &errors);
        assert!(errors.into_vec().is_empty(), "{text:?}");
        Ok(tier)
    }

    /// The refusal reason and the grammar diagnostic of a recovery variant.
    fn refusal_of(tier: &DependentTier) -> Result<(bool, String), Box<dyn std::error::Error>> {
        Ok(match tier {
            DependentTier::UnparsedModsyl(refused) => (
                matches!(refused.refusal(), PhonRefusal::Grammar(_)),
                refused.grammar_diagnostic().message,
            ),
            DependentTier::UnparsedPhosyl(refused) => (
                matches!(refused.refusal(), PhonRefusal::Grammar(_)),
                refused.grammar_diagnostic().message,
            ),
            DependentTier::UnparsedPhoaln(refused) => (
                matches!(refused.refusal(), PhonRefusal::Grammar(_)),
                refused.grammar_diagnostic().message,
            ),
            DependentTier::UnparsedPhoint(refused) => (
                matches!(refused.refusal(), PhonRefusal::Grammar(_)),
                refused.grammar_diagnostic().message,
            ),
            other @ (DependentTier::Mor(_)
            | DependentTier::UnparsedMor(_)
            | DependentTier::UnparsedGra(_)
            | DependentTier::UnparsedPho(_)
            | DependentTier::UnparsedMod(_)
            | DependentTier::UnparsedSin(_)
            | DependentTier::UnparsedWor(_)
            | DependentTier::UnreadableText(_)
            | DependentTier::Gra(_)
            | DependentTier::Pho(_)
            | DependentTier::Mod(_)
            | DependentTier::Sin(_)
            | DependentTier::Act(_)
            | DependentTier::Cod(_)
            | DependentTier::Add(_)
            | DependentTier::Com(_)
            | DependentTier::Exp(_)
            | DependentTier::Gpx(_)
            | DependentTier::Int(_)
            | DependentTier::Sit(_)
            | DependentTier::Spa(_)
            | DependentTier::Alt(_)
            | DependentTier::Coh(_)
            | DependentTier::Def(_)
            | DependentTier::Eng(_)
            | DependentTier::Err(_)
            | DependentTier::Fac(_)
            | DependentTier::Flo(_)
            | DependentTier::Modsyl(_)
            | DependentTier::Phosyl(_)
            | DependentTier::Phoaln(_)
            | DependentTier::Phoint(_)
            | DependentTier::Gls(_)
            | DependentTier::Ort(_)
            | DependentTier::Par(_)
            | DependentTier::Tim(_)
            | DependentTier::Wor(_)
            | DependentTier::UserDefined(_)
            | DependentTier::Unsupported(_)) => return Err(format!("lowered to {other:?}").into()),
        })
    }

    /// Guards: A clean phoaln line preserves both ordered segment pairs in its one word.
    /// Kind: boundary
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. Recognition of the external alignment bytes
    ///   and the order of their model and actual segments depend on the section grammar.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_clean_grammatical_line_becomes_the_parsed_tier() -> Result<(), Box<dyn std::error::Error>>
    {
        let tier = lower(
            PhonTierKind::Phoaln,
            "%phoaln:\tk\u{2194}k,a\u{2194}a\n",
            PhonLineSyntax::Clean,
        )?;
        let DependentTier::Phoaln(tier) = tier else {
            return Err("clean alignment should produce a parsed tier".into());
        };
        let [word] = tier.words.items() else {
            return Err("both pairs should form one word".into());
        };
        let pairs: Vec<_> = word
            .pairs
            .iter()
            .map(|pair| {
                (
                    pair.source().map(|segment| segment.as_str()),
                    pair.target().map(|segment| segment.as_str()),
                )
            })
            .collect();
        assert_eq!(pairs, [(Some("k"), Some("k")), (Some("a"), Some("a"))]);
        Ok(())
    }

    /// Guards: Each companion kind classifies an absent body as an explicitly empty declared tier.
    /// Kind: policy
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. The distinction between absence and malformed
    ///   grammar must be selected from outside line bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_absent_body_is_an_empty_declared_tier_in_every_section()
    -> Result<(), Box<dyn std::error::Error>> {
        for (kind, text) in [
            (PhonTierKind::Modsyl, "%modsyl:\t\n"),
            (PhonTierKind::Phosyl, "%phosyl:\t\n"),
            (PhonTierKind::Phoaln, "%phoaln:\t\n"),
            (PhonTierKind::Phoint, "%phoint:\t\n"),
        ] {
            let tier = lower(kind, text, PhonLineSyntax::Clean)?;
            assert!(tier.declares_nothing(), "{text:?}");
            assert!(tier.unparsed_recovery().is_none(), "{text:?}");
        }
        Ok(())
    }

    /// Guards: Malformed companion bodies retain grammar refusal and cite their own tier and
    ///   numbered rule.
    /// Kind: transcript
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. The private relation fixes identity but cannot
    ///   certify diagnostic wording and rule citation.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_refused_body_keeps_its_typed_reason_and_names_its_rule()
    -> Result<(), Box<dyn std::error::Error>> {
        let cases: [(PhonTierKind, &str, &str); 4] = [
            (
                PhonTierKind::Modsyl,
                "%modsyl:\tk:O  a:N\n",
                "Phon rule 1.1",
            ),
            (
                PhonTierKind::Phosyl,
                "%phosyl:\tk:O  a:N\n",
                "Phon rule 1.1",
            ),
            (
                PhonTierKind::Phoaln,
                "%phoaln:\tk\u{2194}k,a\u{2194}\n",
                "Phon rule 2.1",
            ),
            (PhonTierKind::Phoint, "%phoint:\tk\n", "Phon rule 3.1"),
        ];
        for (kind, text, rule) in cases {
            let tier = lower(kind, text, PhonLineSyntax::Clean)?;
            let (is_grammar, message) = refusal_of(&tier)?;
            assert!(is_grammar, "{text:?}");
            assert!(message.contains(rule), "{message}");
            // The diagnostic names the tier the refusal's type stands for.
            assert!(
                message.contains(&format!("malformed {} content", kind.prefix())),
                "{message}"
            );
        }
        Ok(())
    }

    /// Guards: Reported syntax damage retains a grammatical modsyl line with an honest damage
    ///   diagnostic.
    /// Kind: policy
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. The parser damage observation remains external
    ///   to the body grammar proof.
    /// State: none
    /// Concurrency: none
    #[test]
    fn syntax_damage_refuses_a_body_the_grammar_would_accept()
    -> Result<(), Box<dyn std::error::Error>> {
        let tier = lower(
            PhonTierKind::Modsyl,
            "%modsyl:\tk:Oa:N\n",
            PhonLineSyntax::Damaged,
        )?;
        let DependentTier::UnparsedModsyl(refused) = tier else {
            return Err("damaged line must stay unparsed".into());
        };
        assert_eq!(refused.refusal(), &PhonRefusal::ReportedDamage);
        let message = refused.grammar_diagnostic().message;
        assert!(message.contains("Phon rule 1.1"), "{message}");
        assert!(message.starts_with("%modsyl "), "{message}");
        // The text is grammatical, and the message does not say otherwise.
        assert!(message.contains("the parser reported damage"), "{message}");
        assert!(!message.contains("malformed"), "{message}");
        assert!(!message.contains("not well-formed"), "{message}");
        Ok(())
    }

    /// A grammar refusal names the defect in the text, so it is given in
    /// preference to the backend's damage report.
    /// Guards: An actual grammar defect takes precedence over a simultaneous backend damage report.
    /// Kind: policy
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. The refusal ordering over two observed causes
    ///   remains a semantic choice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_grammar_refusal_is_preferred_to_reported_damage() -> Result<(), Box<dyn std::error::Error>>
    {
        let tier = lower(
            PhonTierKind::Modsyl,
            "%modsyl:\tk:O  a:N\n",
            PhonLineSyntax::Damaged,
        )?;
        let DependentTier::UnparsedModsyl(refused) = tier else {
            return Err("damaged line must stay unparsed".into());
        };
        assert!(matches!(refused.refusal(), PhonRefusal::Grammar(_)));
        Ok(())
    }

    /// Guards: A line lacking colon-tab reports `NoSeparator` and cites interval rule 3.1.
    /// Kind: boundary
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. An external envelope must be checked before the
    ///   body grammar can be selected.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_line_without_the_tier_separator_says_so() -> Result<(), Box<dyn std::error::Error>> {
        for syntax in [PhonLineSyntax::Clean, PhonLineSyntax::Damaged] {
            let tier = lower(PhonTierKind::Phoint, "%phoint: k\n", syntax)?;
            let DependentTier::UnparsedPhoint(refused) = tier else {
                return Err("a line with no separator has no body to parse".into());
            };
            assert_eq!(refused.refusal(), &PhonRefusal::NoSeparator);
            let message = refused.grammar_diagnostic().message;
            assert!(
                message.contains("has no ':<TAB>' after its label"),
                "{message}"
            );
            assert!(message.contains("Phon rule 3.1"), "{message}");
        }
        Ok(())
    }

    /// A line is lowered only as the tier its own label names. Offered
    /// under another kind, it is marked unreadable under its own label, and
    /// the caller's defect is reported once: the lowering is total, so the
    /// line's slot cannot vanish and the two backends cannot treat it
    /// differently.
    /// Guards: A mismatched requested kind preserves the actual line label and reports one internal
    ///   fault.
    /// Kind: boundary
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. The raw line and requested enum arrive
    ///   independently at backend admission and need a checked association.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_line_of_another_tier_is_marked_unreadable_and_reported()
    -> Result<(), Box<dyn std::error::Error>> {
        for (kind, text, own_label) in [
            (PhonTierKind::Modsyl, "%com:\tx\n", "com"),
            // The two syllabification tiers share a grammar, not a label.
            (PhonTierKind::Modsyl, "%phosyl:\tk:Oa:N\n", "phosyl"),
            (PhonTierKind::Phosyl, "%modsyl:\tk:Oa:N\n", "modsyl"),
            (PhonTierKind::Phoaln, "%phoalnx:\tk\u{2194}k\n", "phoalnx"),
        ] {
            let errors = crate::ErrorCollector::new();
            let tier = kind.lower(line(text)?, PhonLineSyntax::Clean, &errors);
            let DependentTier::UnreadableText(kept) = &tier else {
                return Err(format!("{text:?} offered as {kind:?} lowered to {tier:?}").into());
            };
            // Marked under the label the line carries, never the kind's.
            assert_eq!(kept.label(), own_label);
            let reported = errors.into_vec();
            assert_eq!(reported.len(), 1, "{text:?}");
            assert_eq!(reported[0].code, ErrorCode::InternalError);
            assert!(reported[0].message.contains(kind.prefix()));
        }
        Ok(())
    }

    /// The wire keeps only the line; readback re-derives the same refusal.
    /// Guards: Refused-tier JSON retains exact source and reconstructs its grammar reason.
    /// Kind: wire
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. External retained-line bytes must be read
    ///   through the same judgement boundary.
    /// State: none
    /// Concurrency: none
    #[test]
    fn json_readback_rederives_the_refusal_from_the_retained_line()
    -> Result<(), Box<dyn std::error::Error>> {
        let tier = lower(
            PhonTierKind::Phoaln,
            "%phoaln:\tk\u{2194}k,a\u{2194}\n",
            PhonLineSyntax::Clean,
        )?;
        let json = serde_json::to_value(&tier)?;
        assert_eq!(
            json,
            serde_json::json!({
                "type": "UnparsedPhoaln",
                "data": { "source": "%phoaln:\tk\u{2194}k,a\u{2194}\n" }
            })
        );
        let back: DependentTier = serde_json::from_value(json)?;
        let (DependentTier::UnparsedPhoaln(before), DependentTier::UnparsedPhoaln(after)) =
            (&tier, &back)
        else {
            return Err("readback changed the variant".into());
        };
        assert_eq!(before.refusal(), after.refusal());
        assert!(matches!(after.refusal(), PhonRefusal::Grammar(_)));
        Ok(())
    }

    /// Readback takes the parser's route, so it refuses what a parser
    /// cannot produce: a recovery variant holding another tier's line.
    /// Guards: JSON cannot put another label into a relation-specific refusal payload.
    /// Kind: wire
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. Imported tagged variants and raw labels need
    ///   admission before their typed pairing exists.
    /// State: none
    /// Concurrency: none
    #[test]
    fn json_readback_refuses_a_line_of_another_tier() -> Result<(), Box<dyn std::error::Error>> {
        for (variant, source) in [
            ("UnparsedModsyl", "%com:\tx\n"),
            ("UnparsedModsyl", "%phosyl:\tk:Oa:N\n"),
            ("UnparsedPhosyl", "%modsyl:\tk:Oa:N\n"),
            ("UnparsedPhoaln", "%phoint:\tk\n"),
            ("UnparsedPhoint", "%phoaln:\tk\u{2194}k\n"),
        ] {
            let json = serde_json::json!({"type": variant, "data": {"source": source}});
            assert!(
                serde_json::from_value::<DependentTier>(json).is_err(),
                "{variant} holding {source:?}"
            );
        }
        // A grammatical line under its own recovery variant is still read:
        // a parser retains one only for damage it reported.
        let json = serde_json::json!({
            "type": "UnparsedModsyl",
            "data": {"source": "%modsyl:\tk:Oa:N\n"}
        });
        let DependentTier::UnparsedModsyl(refused) = serde_json::from_value::<DependentTier>(json)?
        else {
            return Err("readback changed the variant".into());
        };
        assert_eq!(refused.refusal(), &PhonRefusal::ReportedDamage);
        Ok(())
    }

    /// Everything the lowering can produce is the same value after a trip
    /// through JSON, refusal included.
    /// Guards: Clean, damaged, empty and malformed lowered lines preserve value and refusal through
    ///   JSON.
    /// Kind: wire
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. The serializer and deserializer must retain
    ///   observed source and cause across the byte boundary.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_lowered_line_survives_the_wire_unchanged() -> Result<(), Box<dyn std::error::Error>> {
        for (kind, text) in [
            (PhonTierKind::Modsyl, "%modsyl:\tk:Oa:N\n"),
            (PhonTierKind::Modsyl, "%modsyl:\tk:O  a:N\n"),
            (PhonTierKind::Phosyl, "%phosyl:\t\n"),
            (PhonTierKind::Phoaln, "%phoaln:\tk\u{2194}k\n"),
            (PhonTierKind::Phoint, "%phoint: k\n"),
            (PhonTierKind::Phoint, "%phoint:\tk \u{15}0_1\u{15}\n"),
        ] {
            for syntax in [PhonLineSyntax::Clean, PhonLineSyntax::Damaged] {
                let tier = lower(kind, text, syntax)?;
                let json = serde_json::to_value(&tier)?;
                let back: DependentTier = serde_json::from_value(json)?;
                assert_eq!(back, tier, "{text:?} {syntax:?}");
                let refusal = |tier: &DependentTier| match tier.phon_companion_role() {
                    crate::model::dependent_tier::PhonCompanionRole::Modsyl(companion) => companion
                        .refused()
                        .map(|refused| format!("{:?}", refused.refusal())),
                    crate::model::dependent_tier::PhonCompanionRole::Phosyl(companion) => companion
                        .refused()
                        .map(|refused| format!("{:?}", refused.refusal())),
                    crate::model::dependent_tier::PhonCompanionRole::Phoaln(companion) => companion
                        .refused()
                        .map(|refused| format!("{:?}", refused.refusal())),
                    crate::model::dependent_tier::PhonCompanionRole::Phoint(companion) => companion
                        .refused()
                        .map(|refused| format!("{:?}", refused.refusal())),
                    crate::model::dependent_tier::PhonCompanionRole::NotCompanion => None,
                };
                assert_eq!(refusal(&back), refusal(&tier), "{text:?} {syntax:?}");
            }
        }
        Ok(())
    }

    /// A retained line is one tier line, and the schema says what readback
    /// enforces: the label and the single line.
    /// Guards: Retained-line JSON and schema agree on one labelled logical line including legal
    ///   continuation.
    /// Kind: wire
    /// Not a type: `JudgedLine` consumes an admitted labelled line into a parsed body or a typed
    ///   `RefusedPhonTier` retaining its exact line. A private line proof cannot enforce grammar
    ///   inside an external JSON string or generated regex.
    /// State: none
    /// Concurrency: none
    #[test]
    fn json_readback_refuses_more_than_one_line_and_the_schema_says_so()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::model::dependent_tier::unparsed::retained_line_pattern;
        let pattern = regex::Regex::new(&retained_line_pattern("modsyl"))?;
        for (source, admitted) in [
            ("%modsyl:\tk:Oa:N\n", true),
            ("%modsyl:\tk:Oa:N", true),
            ("%modsyl:\tk:Oa:N\r\n", true),
            // A continuation is part of the one line.
            ("%modsyl:\tk:Oa:N\n\tt:Oa:N\n", true),
            ("%modsyl:\tk:Oa:N\r\n\tt:Oa:N\r\n", true),
            // Lines a parser retains for other reasons are still one line.
            ("%modsyl: k\n", true),
            ("%modsyl\n", true),
            ("%modsyl", true),
            ("%modsyl:\tk:O  a:N\n", true),
            // A second line of the file is not part of the tier.
            ("%modsyl:\tk:Oa:N\n%com:\tx\n", false),
            ("%modsyl:\tk:Oa:N\n*CHI:\thi .\n", false),
            ("%modsyl:\tk:Oa:N\n\n", false),
            ("%modsyl\nx", false),
            // Another tier's label.
            ("%modsylx:\tk:Oa:N\n", false),
            ("%phosyl:\tk:Oa:N\n", false),
            ("modsyl:\tk\n", false),
        ] {
            let json = serde_json::json!({"type": "UnparsedModsyl", "data": {"source": source}});
            assert_eq!(
                serde_json::from_value::<DependentTier>(json).is_ok(),
                admitted,
                "{source:?}"
            );
            assert_eq!(pattern.is_match(source), admitted, "{source:?}");
        }
        // The single line is the retained line's own proof, so no refused
        // tier can be offered more than one.
        assert_eq!(
            UnparsedTier::new(Location::Unlocated, "%modsyl:\tk\nx\n"),
            Err(crate::model::dependent_tier::UnparsedTierError::SeveralLines)
        );
        // Each relation has its own definition, with its own label.
        use crate::model::dependent_tier::{ModsylRelation, PhointRelation};
        use schemars::JsonSchema;
        assert_eq!(
            RefusedPhonTier::<ModsylRelation>::schema_name(),
            "RetainedModsylLine"
        );
        let schema = schemars::schema_for!(RefusedPhonTier<PhointRelation>);
        assert_eq!(
            schema.pointer("/properties/source/pattern"),
            Some(&serde_json::json!(retained_line_pattern("phoint")))
        );
        Ok(())
    }
}
