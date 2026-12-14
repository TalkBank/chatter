//! Native parsing carriers and remaining intermediate semantic types.
//!
//! MOR and text bodies use shared model values; other families remain under
//! review for direct construction or justified source-bound parsing mechanics.

mod text_tier;
pub use text_tier::TextTierContent;

use crate::token::Token;
use serde::Serialize;
use talkbank_model::dependent_tier::{
    BulletTextTierKind, DependentTierLabelKind, GraLine, ModLine, MorLine, PhoLine,
    PlainTextTierKind, SinLine, StandardTierBody, UnparsedStructuredTier, WorLine,
};
use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
use talkbank_model::generated::phon_tier_labels::PhonTierKind;
use talkbank_model::model::NonEmptyVec;
use talkbank_model::model::OverlapPointKind;
use talkbank_model::model::RetraceKind;

pub(crate) mod chain;
mod chain_atoms;
mod content_ref;
mod enclosure;
mod file;
mod overlap_point;
pub use chain::Chain;
pub use chain_atoms::{ParsedEvent, ZeroAction};
pub use content_ref::{ContentChildren, ContentRef};
pub use enclosure::Enclosure;
pub use overlap_point::WordOverlapPoint;

mod word;
pub use word::{
    LengtheningRun, ParsedAnnotation, ReplacementParsed, RetraceMarker, ScopedAnnotationParsed,
    ScopedOverlapIndex, ShorteningBodyItem, ShorteningParsed, WordBodyItem, WordWithAnnotations,
};

/// Observed nonempty label of a dependent tier that no structured grammar
/// lowered, with what the shared model says the label names.
///
/// The lexer has exact rules for the six structured tiers and one rule for
/// every other label, so for those the label's text is the only evidence of
/// which tier the line is. It is classified exactly once, here, by the
/// model's own mapping ([`DependentTierLabelKind::of`]); nothing after
/// prefix admission compares label text again.
///
/// Only the native prefix-admission edge constructs this carrier; lowering
/// cannot receive an arbitrary token or an empty label in its place.
///
/// ```text
/// use talkbank_parser_re2c::{ast::DependentTierParsed, token::Token};
/// let tier = DependentTierParsed::RejectedText { label: Token::Period(".") };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTierLabel {
    spelling: talkbank_model::NonEmptyString,
    kind: DependentTierLabelKind,
}

/// The wire form is the label as written, as it was before the label
/// carried its classification.
impl Serialize for TextTierLabel {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl TextTierLabel {
    pub(crate) fn from_prefix_text(prefix: &str) -> Result<Self, talkbank_model::EmptyText> {
        let label = prefix.trim_start_matches('%').trim_end_matches(":\t");
        let spelling = talkbank_model::NonEmptyString::new(label)?;
        let kind = DependentTierLabelKind::of(spelling.as_str());
        Ok(Self { spelling, kind })
    }

    /// The admitted label, without the prefix or separator.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.spelling.as_str()
    }

    /// The admitted label, owned, for the marker of a line that could not
    /// be read.
    pub(crate) fn to_label(&self) -> talkbank_model::NonEmptyString {
        self.spelling.clone()
    }

    /// The Phon companion this label names, if it names one. A refused
    /// companion line keeps its tier identity; every other refused line is
    /// marked unreadable under its label.
    pub(crate) const fn phon_companion(&self) -> Option<PhonTierKind> {
        match &self.kind {
            DependentTierLabelKind::Standard(kind) => match kind.body() {
                StandardTierBody::Phon(kind) => Some(kind),
                StandardTierBody::Mor
                | StandardTierBody::Gra
                | StandardTierBody::Phonology(_)
                | StandardTierBody::Sin
                | StandardTierBody::Wor
                | StandardTierBody::BulletText(_)
                | StandardTierBody::PlainText(_)
                | StandardTierBody::Tim => None,
            },
            DependentTierLabelKind::UserDefined(_) | DependentTierLabelKind::Unsupported => None,
        }
    }

    /// Select the lowering of a body the lexer read as text.
    ///
    /// Refuses a label that names one of the six structured tiers: the
    /// lexer gives each of those its own body grammar, so a text body under
    /// such a label means the lexer and the model disagree about the label,
    /// which is a defect of this backend to report, never a tier to build.
    pub(crate) fn into_text_body(self) -> Result<TextBodyLabel, StructuredLabelWithTextBody> {
        let route = match &self.kind {
            DependentTierLabelKind::Standard(kind) => match kind.body() {
                StandardTierBody::PlainText(kind) => TextTierRoute::PlainText(kind),
                StandardTierBody::BulletText(kind) => TextTierRoute::BulletText(kind),
                StandardTierBody::Tim => TextTierRoute::Tim,
                StandardTierBody::Phon(kind) => TextTierRoute::Phon(kind),
                StandardTierBody::Mor
                | StandardTierBody::Gra
                | StandardTierBody::Phonology(_)
                | StandardTierBody::Sin
                | StandardTierBody::Wor => {
                    return Err(StructuredLabelWithTextBody {
                        kind: *kind,
                        label: self,
                    });
                }
            },
            DependentTierLabelKind::UserDefined(label) => TextTierRoute::UserDefined(label.clone()),
            DependentTierLabelKind::Unsupported => TextTierRoute::Unsupported,
        };
        Ok(TextBodyLabel {
            spelling: self.spelling,
            route,
        })
    }
}

/// The lexer read a text body under a label the model lowers with a
/// structured grammar. The label comes back with the fault, so the line can
/// still be kept as rejected source under its own name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the lexer read a text body for the structured tier %{}", .kind.key())]
pub struct StructuredLabelWithTextBody {
    kind: StandardDependentTierKind,
    label: TextTierLabel,
}

impl StructuredLabelWithTextBody {
    /// The label that could not select a text lowering.
    pub(crate) fn into_label(self) -> TextTierLabel {
        self.label
    }
}

/// How a body the lexer read as text becomes a model tier: the closed set
/// of lowerings a text-backed label can select.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextTierRoute {
    /// One of the plain-text standard tiers.
    PlainText(PlainTextTierKind),
    /// One of the bullet-text standard tiers.
    BulletText(BulletTextTierKind),
    /// `%tim`.
    Tim,
    /// A Phon companion, lowered by the shared model from the whole line.
    Phon(PhonTierKind),
    /// A user-defined `%x...` tier, never interpreted.
    UserDefined(talkbank_model::UserDefinedDependentTierLabel),
    /// Any other label.
    Unsupported,
}

/// The label of a tier whose body the lexer read as text, with the lowering
/// that label selects. Made only by `TextTierLabel::into_text_body`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBodyLabel {
    spelling: talkbank_model::NonEmptyString,
    route: TextTierRoute,
}

/// The wire form is the label as written.
impl Serialize for TextBodyLabel {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl TextBodyLabel {
    /// The admitted label, without the prefix or separator.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.spelling.as_str()
    }

    pub(crate) const fn nonempty(&self) -> &talkbank_model::NonEmptyString {
        &self.spelling
    }

    /// The lowering this label selects.
    #[must_use]
    pub const fn route(&self) -> &TextTierRoute {
        &self.route
    }
}

/// A parsed main tier: *SPEAKER:\t `tier_body`
/// grammar.js: `main_tier` = seq(star, speaker, colon, tab, `tier_body`)
#[derive(Debug, Clone, Serialize)]
pub struct MainTier<'a> {
    pub speaker: Token<'a>,
    pub tier_body: TierBody<'a>,
}

/// grammar.js: `tier_body` = seq(
///   optional(linkers),
///   optional(seq(langcode, whitespaces)),
///   contents,
///   `utterance_end`
/// )
#[derive(Debug, Clone, Serialize)]
pub struct TierBody<'a> {
    /// Linkers already admitted and located by the grammar, never arbitrary tokens.
    ///
    /// ```text
    /// use talkbank_parser_re2c::{ast::TierBody, token::Token};
    /// fn insert_non_linker(body: &mut TierBody<'_>) {
    ///     body.linkers.push(Token::Period("."));
    /// }
    /// ```
    pub linkers: Vec<talkbank_model::Linker>,
    /// Shared precode admitted by the grammar, never unchecked extracted text.
    ///
    /// ```text
    /// use talkbank_parser_re2c::{ast::TierBody, token::Extracted};
    /// fn insert_unchecked_precode(body: &mut TierBody<'_>, raw: Extracted<'_>) {
    ///     body.langcode = Some(raw);
    /// }
    /// ```
    pub langcode: Option<talkbank_model::LanguagePrecode>,
    pub contents: Vec<ContentItem<'a>>,
    /// The terminator and the postcodes after it, as one admitted value: a
    /// postcode is only ever read after a terminator, so the AST cannot hold
    /// one without it.
    pub ending: MainTierEnding<'a>,
    pub media_bullet: Option<crate::token::MediaBulletToken<'a>>,
}

/// The ending of a main tier as the re2c grammar read it.
///
/// Mirrors the shared model's [`talkbank_model::model::TierEnding`] at the
/// token level: postcodes are lexed tokens here, lowered with their source
/// later. The invariant is the same, so conversion is total.
#[derive(Debug, Clone, Serialize)]
pub enum MainTierEnding<'a> {
    /// No terminator was written.
    Unterminated,
    /// A terminator, with the postcodes written after it.
    Terminated {
        terminator: talkbank_model::Terminator,
        postcodes: Vec<crate::token::PostcodeToken<'a>>,
    },
}

/// grammar.js: contents = repeat1(choice(whitespaces, `content_item`, separator, `overlap_point`))
/// Whitespace is not stored, structural only.
#[derive(Debug, Clone, Serialize)]
pub enum ContentItem<'a> {
    /// A word with optional trailing annotations.
    Word(WordWithAnnotations<'a>),
    /// grammar.js: `pause_token`
    Pause(talkbank_model::model::Pause),
    /// Freecode (`[^ text]`), a first-class content item. Its payload is the
    /// tag-extracted text, its lexeme the whole `[^ text]`.
    Freecode(crate::token::Extracted<'a>),
    /// An annotation with nothing to scope over, e.g. a `[/]` opening an
    /// utterance. Ungrammatical, and the subject of E759.
    ///
    /// `grammar.js` has no standalone-annotation production at all: an
    /// annotation is always attached to a word or nonword. This variant exists
    /// so the invalid construct survives far enough to be REPORTED, not
    /// because it is content.
    ///
    /// It carried a raw `Token` until 2026-08-09, justified in this comment by
    /// "E759 quotes the marker as written". That was false, and the lexer said
    /// so: three of the seven trigger tokens are tag-extracted, so re2c
    /// reported `Annotation '1'` where tree-sitter reported `Annotation '[<1]'`.
    /// A typed annotation retains the exact written form, exposed through
    /// [`ParsedAnnotation::chat_text`].
    OrphanAnnotation(ParsedAnnotation<'a>),
    /// A stretch the grammar could not read, recovered inside the grammar and
    /// kept as written (the shared model item, built where the stretch was
    /// found); reported once as E316 when the body is checked.
    Unreadable(talkbank_model::UnreadableContent),
    /// Separator admitted directly to the shared model with its source location.
    Separator(talkbank_model::model::Separator),
    /// grammar.js: `overlap_point`, with its kind and index already resolved.
    ///
    /// The parser selects the
    /// four overlap tokens one by one, so it knows the kind at construction,
    /// and storing a raw `Token` forced the converter to re-derive it and
    /// invent a fallback for a shape that cannot arrive. Both call sites then
    /// turned an overlap marker into a WORD on that dead branch.
    OverlapPoint {
        kind: OverlapPointKind,
        /// `⌈2` and friends: the admitted index written after the marker.
        index: Option<talkbank_model::model::OverlapIndex>,
        /// The marker as written, borrowed from the source, so the converter
        /// can place it.
        text: &'a str,
    },
    /// Retrace: word(s) followed by [/], [//], [///], [/-], or [/?]
    /// The retraced content is wrapped here; the corrected content follows.
    Retrace(Retrace<'a>),
    /// grammar.js: `group` = seq(<, contents, >); annotations are separate
    /// items of `contents`, folded here by re2c's own chain.
    Group(Group<'a>),
    /// grammar.js: quotation = `seq(left_double_quote`, contents, `right_double_quote`)
    Quotation(Quotation<'a>),
    /// A source-located event with its ordered, scoped annotations.
    /// Lowering chooses the shared bare or annotated shape once.
    Event(ParsedEvent<'a>, Vec<ScopedAnnotationParsed<'a>>),
    /// Media bullet with lexer-owned numeric admission and original spelling.
    /// Rejected timing remains present until lowering, never a zero sentinel.
    MediaBullet {
        bullet: crate::token::MediaBulletToken<'a>,
    },
    // `CaMarker` was deleted 2026-08-09: nothing constructed it. CA element
    // and delimiter tokens are consumed by the word-body scanner into
    // `WordBodyItem::CaElement` / `CaDelimiter`, so they never reach content
    // level, yet both converters carried an arm for the state and one of them
    // built a whole `Word` for it. The five label variants below carry
    // `&'a str` rather than a `Token`: every consumer read them as
    // `tok.text()` on an already tag-extracted token, so the token was a
    // wrapper around the one field anyone wanted.
    /// Underline begin marker (`␂␁`), as written, so the converter can place
    /// it.
    UnderlineBegin(&'a str),
    /// Underline end marker (`␂␂`). See [`ContentItem::UnderlineBegin`].
    UnderlineEnd(&'a str),
    /// Interposed speech admitted through the ordinary word grammar.
    OtherSpokenEvent(talkbank_model::OtherSpokenEvent),
    /// Phonological group: ‹ contents ›
    PhoGroup(EnclosedGroup<'a>),
    /// Sign group: 〔 contents 〕
    SinGroup(EnclosedGroup<'a>),
    /// Long feature begin (`&{l=LABEL`); its payload is the label alone.
    LongFeatureBegin(talkbank_model::LongFeatureBegin),
    /// Long feature end (`&}l=LABEL`); its payload is the label alone.
    LongFeatureEnd(talkbank_model::LongFeatureEnd),
    /// Nonvocal begin (`&{n=LABEL`); its payload is the label alone.
    NonvocalBegin(talkbank_model::NonvocalBegin),
    /// Nonvocal end (`&}n=LABEL`); its payload is the label alone.
    NonvocalEnd(talkbank_model::NonvocalEnd),
    /// Nonvocal simple, self-closing (`&{n=LABEL}`); its payload is the label alone.
    NonvocalSimple(talkbank_model::NonvocalSimple),
    /// Standalone zero (0), action without speech.
    /// grammar.js: nonword = choice(event, zero)
    /// With annotations: `annotated_action`; without: bare action.
    Action {
        /// The admitted standalone zero spelling and its source coordinates.
        zero: ZeroAction<'a>,
        annotations: Vec<ScopedAnnotationParsed<'a>>,
    },
}

impl<'a> ContentItem<'a> {
    /// The content this item encloses. Empty for a leaf.
    ///
    /// # Why this exists
    ///
    /// The one place that knows which variants of this enum contain other
    /// content. Every recursive walker needs that fact, and until this existed
    /// each answered it with its own match, which is how
    /// the missing-annotation walker came to descend into `Retrace`, `Group`
    /// and `Quotation` but not `PhoGroup` or `SinGroup`. A missing annotation
    /// inside `‹...›` was invisible to it.
    ///
    /// EXHAUSTIVENESS DOES NOT CATCH THAT. A walker can list every variant and
    /// still answer `false` for a container, so `_ => false` and
    /// `PhoGroup(_) => false` are the same defect and
    /// `clippy::wildcard_enum_match_arm` only sees the first. Descent has to be
    /// structural, which is what this accessor makes it: a caller recurses on
    /// `children()` and cannot skip a container, because it never enumerates
    /// them.
    ///
    /// The four container payloads have three different field spellings
    /// (`Retrace.content`, `Group.contents`/`Quotation.contents`, and the bare
    /// `Vec` of the pho/sin groups), which is precisely why a recursion author
    /// stops after the two that look alike.
    ///
    /// `talkbank-model` solved the same problem for its own content enums with
    /// `model::content::structure::ContentStructure`; this is that idea for
    /// re2c's separate AST, which cannot share the type.
    #[inline]
    #[must_use]
    pub fn children(&self) -> ContentChildren<'_, 'a> {
        match self {
            Self::Retrace(retrace) => retrace.body.items(),
            Self::Group(group) => ContentChildren::items(&group.contents),
            Self::Quotation(quotation) => ContentChildren::items(&quotation.contents),
            Self::PhoGroup(group) | Self::SinGroup(group) => {
                ContentChildren::items(&group.contents)
            }
            Self::Word(_)
            | Self::Pause(_)
            | Self::Freecode(_)
            | Self::OrphanAnnotation(_)
            | Self::Unreadable(_)
            | Self::Separator { .. }
            | Self::OverlapPoint { .. }
            | Self::Event(..)
            | Self::MediaBullet { .. }
            | Self::UnderlineBegin(_)
            | Self::UnderlineEnd(_)
            | Self::OtherSpokenEvent(_)
            | Self::LongFeatureBegin(_)
            | Self::LongFeatureEnd(_)
            | Self::NonvocalBegin(_)
            | Self::NonvocalEnd(_)
            | Self::NonvocalSimple(_)
            | Self::Action { .. } => ContentChildren::items(&[]),
        }
    }
}

/// An unannotated group retains its delimiters through model lowering.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct EnclosedGroup<'a> {
    #[serde(skip)]
    pub enclosure: Enclosure<'a>,
    pub contents: NonEmptyVec<ContentItem<'a>>,
}

/// What a retrace marker scopes over: the two shapes the chain fold builds,
/// each carrying exactly what its extent needs, so "no brackets means one
/// item" is the type rather than a convention a converter has to re-check.
#[derive(Debug, Clone, Serialize)]
pub enum RetraceBody<'a> {
    /// `<a b> [/]`: a bare group handed its brackets to the retrace (the
    /// model's `RetraceContent::Group`); the extent runs from the opening
    /// bracket.
    Enclosed(Enclosure<'a>, NonEmptyVec<ContentItem<'a>>),
    /// `word [/]`, `<a b> [?] [/]`, `“a” [/]`: the one item the marker
    /// scopes over, whose own extent starts the retrace's. Only admitted
    /// marker-chain content can occupy this position.
    Single(Box<Chain<'a>>),
}

impl<'a> RetraceBody<'a> {
    /// The retraced items, in order.
    #[must_use]
    pub fn items(&self) -> ContentChildren<'_, 'a> {
        match self {
            Self::Enclosed(_, items) => ContentChildren::items(items),
            Self::Single(item) => ContentChildren::Single(Some(item.as_ref()).into_iter()),
        }
    }
}

/// Retraced content: words the speaker said then corrected.
#[derive(Debug, Clone, Serialize)]
pub struct Retrace<'a> {
    /// What the marker scopes over.
    pub body: RetraceBody<'a>,
    /// The retrace kind.
    pub kind: RetraceKind,
    /// The retrace marker as written (`[/]`, `[//]`, ...), for placement.
    pub marker: RetraceMarker<'a>,
    /// Non-retrace annotations that followed the retrace marker (e.g., `[?]` after `[/]`).
    /// In grammar.js, annotations are separate items of `contents`; this chain
    /// attaches one written after a marker to the retrace, not to the word
    /// inside it.
    pub annotations: Vec<ScopedAnnotationParsed<'a>>,
}

/// grammar.js: `group` (its annotations are separate items of `contents`)
#[derive(Debug, Clone, Serialize)]
pub struct Group<'a> {
    /// The `<` and `>` as written.
    pub enclosure: Enclosure<'a>,
    pub contents: NonEmptyVec<ContentItem<'a>>,
    pub annotations: Vec<ScopedAnnotationParsed<'a>>,
}

/// grammar.js: quotation
#[derive(Debug, Clone, Serialize)]
pub struct Quotation<'a> {
    /// The two quotation marks as written.
    pub enclosure: Enclosure<'a>,
    pub contents: NonEmptyVec<ContentItem<'a>>,
    /// Markers attached to the quotation, retained by the ordered chain fold.
    pub annotations: Vec<ScopedAnnotationParsed<'a>>,
}

// ═══════════════════════════════════════════════════════════════
// Header ASTs
// ═══════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════
// Full file AST
// ═══════════════════════════════════════════════════════════════

pub use file::{
    ChatFile, DependentTierEntryParsed, Line, LocatedHeader, LocatedMainTier, Utterance,
};

/// A parsed dependent tier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum DependentTierParsed<'a> {
    /// Rejected morphology source, retained in the shared recovery model.
    RejectedMor(UnparsedStructuredTier<MorLine>),
    /// Rejected grammar source, retained in the shared recovery model.
    RejectedGra(UnparsedStructuredTier<GraLine>),
    /// Rejected actual phonology source.
    RejectedPho(UnparsedStructuredTier<PhoLine>),
    /// Rejected model phonology source.
    RejectedMod(UnparsedStructuredTier<ModLine>),
    /// Rejected gesture/sign source.
    RejectedSin(UnparsedStructuredTier<SinLine>),
    /// Rejected word-timing source.
    RejectedWor(UnparsedStructuredTier<WorLine>),
    Mor(talkbank_model::MorTier),
    Gra(talkbank_model::GraTier),
    Pho(talkbank_model::PhoTier),
    Mod(talkbank_model::PhoTier),
    Sin(talkbank_model::SinTier),
    /// %wor tier: words with optional inline timing bullets.
    Wor(talkbank_model::WorTier),
    /// Text body rejected before any shortened content can be constructed.
    RejectedText {
        label: TextTierLabel,
    },
    /// A free-text body the shared model judged unreadable, already
    /// reported there.
    Unreadable(talkbank_model::UnreadableTextTier),
    /// Text-backed tier (content is raw text segments + bullets); its label
    /// carries the lowering the name selects.
    Text {
        label: TextBodyLabel,
        content: TextTierContent<'a>,
    },
    /// A structured tier's line the shared model refused to retain (it is
    /// not one line carrying the tier's label): this backend's defect, which
    /// the model reported as a tool failure. Model conversion drops it on
    /// its utterance with that finding, in the domain of `kind`, so the loss
    /// is recorded where it happened, never only on the file.
    Refused {
        /// The tier the line would have been.
        #[serde(serialize_with = "serialize_tier_kind")]
        kind: talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind,
        /// The finding of the reported tool failure.
        #[serde(skip)]
        reported: talkbank_model::RecoveryFinding,
    },
}

/// A refused line's tier, as its key.
fn serialize_tier_kind<S: serde::Serializer>(
    kind: &talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(kind.key())
}

#[cfg(test)]
mod native_tests;

#[cfg(test)]
mod children_tests {
    use super::*;

    fn enclosure(text: &str) -> Result<Enclosure<'_>, Box<dyn std::error::Error>> {
        let (split, _) = text
            .char_indices()
            .nth(1)
            .ok_or("expected a two delimiter fixture")?;
        Ok(Enclosure::new(
            crate::source_text::SourceText::new(text),
            &text[..split],
            &text[split..],
        )
        .map_err(|refused| format!("expected ordered fixture delimiters: {refused:?}"))?)
    }

    /// A distinguishable leaf to look for on the far side of a container.
    fn marker<'a>() -> ContentItem<'a> {
        ContentItem::Pause(talkbank_model::model::Pause::new(
            talkbank_model::Location::Unlocated,
            talkbank_model::model::PauseDuration::Short,
        ))
    }

    fn retrace(
        content: NonEmptyVec<ContentItem<'_>>,
    ) -> Result<ContentItem<'_>, Box<dyn std::error::Error>> {
        Ok(ContentItem::Retrace(Retrace {
            body: RetraceBody::Enclosed(enclosure("<>")?, content),
            kind: RetraceKind::Retracing,
            marker: RetraceMarker::new(crate::source_text::SourceText::new("[//]").whole_slice()),
            annotations: vec![],
        }))
    }

    /// SURVIVES: policy. WHICH variants of this enum enclose content is a fact
    /// about the CHAT model, not something a signature can carry: nothing stops
    /// `children()` returning `&[]` for a real container, which is exactly the
    /// defect it exists to prevent.
    ///
    /// This is the ONE test the class needs, and it is deliberately on the owner
    /// rather than on each walker. Before `children()` every recursion answered
    /// "which variants nest" itself, so guarding the class meant a test per
    /// walker, and the walker that never got one
    /// (the missing-annotation check) is the one that silently skipped
    /// `PhoGroup` and `SinGroup`.
    ///
    /// Exhaustiveness cannot replace it. A `match` listing every variant and
    /// answering `&[]` for a container compiles clean and passes clippy, so
    /// `_ => &[]` and `PhoGroup(_) => &[]` are the same bug and only the first
    /// is a lint. The compiler guards that every variant is CONSIDERED; this
    /// guards that each is considered CORRECTLY.
    /// Guards: Every enclosing native content variant exposes its child population.
    /// Kind: contract
    /// Not a type: `ContentChildren` and `ContentRef` borrow the selected native variant, while
    ///   Enclosure retains ordered source geometry. These traversal contracts concern the native
    ///   value algebra and make no claim of whole-document grammar validity. The five
    ///   retrace/group/quotation/phonology/sign variants must each retain one declared child
    ///   through their traversal projection.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_container_yields_its_children() -> Result<(), Box<dyn std::error::Error>> {
        let cases: Vec<(&str, ContentItem<'_>)> = vec![
            ("Retrace", retrace(NonEmptyVec::new(marker(), []))?),
            (
                "Group",
                ContentItem::Group(Group {
                    enclosure: enclosure("<>")?,
                    contents: NonEmptyVec::new(marker(), []),
                    annotations: vec![],
                }),
            ),
            (
                "Quotation",
                ContentItem::Quotation(Quotation {
                    enclosure: enclosure("\u{201C}\u{201D}")?,
                    contents: NonEmptyVec::new(marker(), []),
                    annotations: vec![],
                }),
            ),
            (
                "PhoGroup",
                ContentItem::PhoGroup(EnclosedGroup {
                    enclosure: enclosure("‹›")?,
                    contents: NonEmptyVec::new(marker(), []),
                }),
            ),
            (
                "SinGroup",
                ContentItem::SinGroup(EnclosedGroup {
                    enclosure: enclosure("〔〕")?,
                    contents: NonEmptyVec::new(marker(), []),
                }),
            ),
        ];

        for (name, item) in cases {
            assert_eq!(
                item.children().len(),
                1,
                "{name} encloses content but children() did not yield it; a walker \
                 recursing through children() would silently skip everything inside it"
            );
        }
        Ok(())
    }

    /// Every restricted container remains visible through a single retrace.
    /// Guards: Single retraces expose group, quotation and wrapped-chain descendants.
    /// Kind: contract
    /// Not a type: `ContentChildren` and `ContentRef` borrow the selected native variant, while
    ///   Enclosure retains ordered source geometry. These traversal contracts concern the native
    ///   value algebra and make no claim of whole-document grammar validity. The three legal
    ///   delimiter/carrier combinations independently exercise nested child descent to an actual
    ///   pause payload.
    /// State: none
    /// Concurrency: none
    #[test]
    fn single_retrace_descent_preserves_each_chain_container()
    -> Result<(), Box<dyn std::error::Error>> {
        let group_enclosure = enclosure("<>")?;
        let cases = [
            Chain::Group(group_enclosure, NonEmptyVec::new(marker(), []), vec![]),
            Chain::Quotation(Quotation {
                enclosure: enclosure("“”")?,
                contents: NonEmptyVec::new(marker(), []),
                annotations: vec![],
            }),
            Chain::Wrapped(Retrace {
                body: RetraceBody::Enclosed(group_enclosure, NonEmptyVec::new(marker(), [])),
                kind: RetraceKind::Retracing,
                marker: RetraceMarker::new(
                    crate::source_text::SourceText::new("[//]").whole_slice(),
                ),
                annotations: vec![],
            }),
        ];
        for chain in cases {
            let outer = ContentItem::Retrace(Retrace {
                body: RetraceBody::Single(Box::new(chain)),
                kind: RetraceKind::Repetition,
                marker: RetraceMarker::new(
                    crate::source_text::SourceText::new("[/]").whole_slice(),
                ),
                annotations: vec![],
            });
            let mut children = outer.children();
            assert_eq!(children.len(), 1);
            let child = children.next().ok_or("expected a single retrace child")?;
            assert_eq!(children.len(), 0);
            assert!(
                child
                    .children()
                    .any(|item| { matches!(item, ContentRef::Item(ContentItem::Pause(_))) })
            );
        }
        Ok(())
    }

    /// SURVIVES: policy. That a leaf yields nothing is the other half of the
    /// same fact, and a `children()` that returned its own item would loop
    /// forever rather than answer wrong.
    /// Guards: An event leaf exposes no child content.
    /// Kind: contract
    /// Not a type: `ContentChildren` and `ContentRef` borrow the selected native variant, while
    ///   Enclosure retains ordered source geometry. These traversal contracts concern the native
    ///   value algebra and make no claim of whole-document grammar validity. The admitted laughs
    ///   event is the leaf control for the traversal algebra.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_leaf_yields_nothing() -> Result<(), Box<dyn std::error::Error>> {
        assert!(
            ContentItem::Event(
                ParsedEvent::new(
                    crate::source_text::SourceText::new("&=laughs").whole_slice(),
                    talkbank_model::EventType::new("laughs")?,
                ),
                Vec::new()
            )
            .children()
            .next()
            .is_none()
        );
        Ok(())
    }

    /// SURVIVES: behaviour. Descent through `children()` reaches content nested
    /// inside a pho group, which is the precise case
    /// the missing-annotation check used to miss.
    /// Guards: A phonological container exposes its nested retrace.
    /// Kind: contract
    /// Not a type: `ContentChildren` and `ContentRef` borrow the selected native variant, while
    ///   Enclosure retains ordered source geometry. These traversal contracts concern the native
    ///   value algebra and make no claim of whole-document grammar validity. The nested
    ///   PhoGroup/Retrace value must retain the child variant through `ContentRef` projection.
    /// State: none
    /// Concurrency: none
    #[test]
    fn descent_reaches_content_inside_a_pho_group() -> Result<(), Box<dyn std::error::Error>> {
        let nested = ContentItem::PhoGroup(EnclosedGroup {
            enclosure: enclosure("‹›")?,
            contents: NonEmptyVec::new(retrace(NonEmptyVec::new(marker(), []))?, []),
        });
        let found = nested
            .children()
            .any(|item| matches!(item, ContentRef::Item(ContentItem::Retrace(_))));
        assert!(found, "a retrace inside a pho group must be reachable");
        Ok(())
    }
}

#[cfg(test)]
mod text_tier_label_tests {
    use super::{TextTierLabel, TextTierRoute};
    use talkbank_model::dependent_tier::{BulletTextTierKind, PlainTextTierKind};
    use talkbank_model::generated::phon_tier_labels::PhonTierKind;

    /// Guards: Tier-label admission retains text and refuses missing names.
    /// Kind: boundary
    /// Not a type: `ContentChildren` and `ContentRef` borrow the selected native variant, while
    ///   Enclosure retains ordered source geometry. These traversal contracts concern the native
    ///   value algebra and make no claim of whole-document grammar validity. The com/xnote/phoaln
    ///   prefixes plus empty/percent/nameless controls adjudicate exact label extraction.
    /// State: none
    /// Concurrency: none
    #[test]
    fn prefix_admission_preserves_labels_and_refuses_absence()
    -> Result<(), Box<dyn std::error::Error>> {
        for (prefix, expected) in [
            ("%com:\t", "com"),
            ("%com", "com"),
            ("%xnote:\t", "xnote"),
            ("%phoaln:\t", "phoaln"),
        ] {
            assert_eq!(TextTierLabel::from_prefix_text(prefix)?.as_str(), expected);
        }
        for prefix in ["", "%", "%:\t"] {
            assert!(TextTierLabel::from_prefix_text(prefix).is_err());
        }
        Ok(())
    }

    /// A text body's lowering follows from the label once, and a structured
    /// label never selects one.
    /// Guards: Text-body admission selects the recorded route and refuses structured-only labels.
    /// Kind: boundary
    /// Not a type: `ContentChildren` and `ContentRef` borrow the selected native variant, while
    ///   Enclosure retains ordered source geometry. These traversal contracts concern the native
    ///   value algebra and make no claim of whole-document grammar validity. The explicit
    ///   com/eng/tim/phoint/foo/xmod and six structured labels independently constrain route
    ///   selection and companion classification.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_text_body_label_selects_its_lowering_once() -> Result<(), Box<dyn std::error::Error>> {
        let route = |prefix: &str| -> Result<_, talkbank_model::EmptyText> {
            Ok(TextTierLabel::from_prefix_text(prefix)?
                .into_text_body()
                .map(|label| label.route().clone()))
        };
        assert_eq!(
            route("%com:\t")?,
            Ok(TextTierRoute::BulletText(BulletTextTierKind::Com))
        );
        assert_eq!(
            route("%eng:\t")?,
            Ok(TextTierRoute::PlainText(PlainTextTierKind::Eng))
        );
        assert_eq!(route("%tim:\t")?, Ok(TextTierRoute::Tim));
        assert_eq!(
            route("%phoint:\t")?,
            Ok(TextTierRoute::Phon(PhonTierKind::Phoint))
        );
        assert_eq!(route("%foo:\t")?, Ok(TextTierRoute::Unsupported));
        // `%xmod` is user-defined, never model phonology.
        assert!(matches!(
            route("%xmod:\t")?,
            Ok(TextTierRoute::UserDefined(label)) if label.as_str() == "xmod"
        ));
        for structured in [
            "%mor:\t", "%gra:\t", "%pho:\t", "%mod:\t", "%sin:\t", "%wor:\t",
        ] {
            assert!(route(structured)?.is_err(), "{structured}");
        }
        // A refused line keeps a companion's identity and nothing else's.
        let companion = |prefix: &str| -> Result<_, talkbank_model::EmptyText> {
            Ok(TextTierLabel::from_prefix_text(prefix)?.phon_companion())
        };
        assert_eq!(companion("%phosyl")?, Some(PhonTierKind::Phosyl));
        assert_eq!(companion("%mod")?, None);
        assert_eq!(companion("%xphosyl")?, None);
        Ok(())
    }
}
