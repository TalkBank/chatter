//! Tag unmarked utterances with the declared language a reader decided they
//! are in.
//!
//! # The defect
//!
//! An utterance with no `[- code]` precode is in the first `@Languages`
//! language. In a bilingual transcript whose second language was often left
//! untagged (an `ita, deu` file whose mother speaks German and whose child
//! speaks mostly Italian, few of either marked), every untagged Italian line
//! claims to be German, or the reverse, whichever order the header has. The
//! repair adds `[- code]` to each unmarked utterance a reader decided, in
//! context, is in another declared language, and leaves every other
//! utterance alone.
//!
//! # A person decides; the detector only proposes
//!
//! Language ascription is a judgement of what the speaker meant, made by
//! reading the utterance in context (its neighbours, its speaker, the file's
//! conventions), never a mechanical consequence of a detector's score
//! (maintainer ruling, 2026-12-03). So this repair's input is a file of
//! READING DECISIONS, one [`ReadDecision`] per utterance a reader looked at:
//! its main-tier line ([`crate::language_vetting::MainTierLine`]), the decision ([`Reading`]: tag with a code, keep as
//! it is, or unclear and left for review), a [`Reason`] that cannot be
//! blank, and, as recorded evidence only, what the detector said
//! ([`UnmarkedEvidence`], from `chatter-languages --format unmarked`, which
//! proposes the candidates). The file is matched to the transcript by the
//! digest of its bytes through the shared contract in
//! [`crate::language_vetting`].
//!
//! # A tag is made only from a read decision
//!
//! The walk, the lookup by line and the report of decisions no unmarked
//! utterance took are the shared engine's ([`crate::vetted_repair`]); this
//! module is the per-utterance decision, [`TagLanguages`]. It leaves an
//! utterance (with the reason) or makes a [`TagLicence`]. A licence has
//! private fields and is made in exactly one place, from a [`Reading::Tag`]
//! decision whose code the model's role owner
//! ([`talkbank_model::model::DeclaredLanguagesRef::member`]) proves is a
//! switch away from the primary
//! ([`talkbank_model::model::SwitchLanguage`]). The detector's evidence is
//! never consulted on that edge, so no reading of the detector, however
//! confident, can make a licence; and the only route to the language writer
//! is the engine's apply step, which consumes the licence.
//!
//! ```mermaid
//! flowchart TD
//!     U["unmarked utterance, its main-tier line"] --> R{"read decision at the line?"}
//!     R -->|"none"| NV["left: NotRead"]
//!     R -->|"Keep / Unclear, with reason"| L["left, with the reader's reason"]
//!     R -->|"Tag(code), with reason"| M{"member(code): Secondary or Further?"}
//!     M -->|"InForce, or undeclared"| NS["left: NotASwitch"]
//!     M -->|"Switch"| T["TagLicence"]
//!     T -->|"apply (consumes)"| W["TierContent::write_switch_language: [- code]"]
//!     D["detector evidence"] -.->|"reported beside the decision, never decides"| R
//! ```
//!
//! A decision at a line that is not an unmarked utterance's main tier (a
//! precoded utterance, a header) is not applied and is reported, so no
//! decision is silently dropped; two different decisions for one line are
//! refused when the decisions file is read.
//!
//! The precode is written by the language writer that takes the switch
//! proof, [`talkbank_model::model::TierContent::write_switch_language`], so
//! it cannot disagree with the decision.
//!
//! # Bare shortcuts: reinterpreted under the secondary, made explicit under a further code
//!
//! A bare `@s` switches between the primary and the secondary language, so
//! in an utterance newly tagged with the secondary a bare `@s` word now
//! resolves to the primary. That is usually the restoration of what the
//! transcriber meant (the shortcut was written against the utterance's real
//! language), but it is a change, so each tag reports how many words marked
//! by a bare shortcut resolve differently, with the model's own resolver run
//! before and after
//! ([`talkbank_model::model::LanguageMetadata::shortcut_words_changed`]).
//!
//! From a third or later declared language a bare `@s` switches to nothing
//! (E248: it cannot say which of the first two it means). So a tag naming a
//! further code first makes every bare `word@s` of the utterance explicit,
//! `word@s:code`, with the code the model resolved it to before the tag
//! (the secondary, since the utterance was in the primary), and every word
//! keeps its language. The model's own answer to "what does a bare `@s`
//! switch to from this language" ([`DeclaredLanguage::shortcut_alternate`])
//! chooses the plan, once, in the licence ([`ShortcutPlan`]). A bare
//! `<...> [@s]` span has no mutable walk to rewrite it, so an utterance
//! holding one is left, with that reason, rather than tagged into E248.
//!
//! Dependent tiers generated from the old labels, such as `%mor`, are not
//! changed and should be regenerated.

use serde::{Deserialize, Serialize};
use talkbank_model::alignment::helpers::{WordItemMut, walk_code_switch_spans, walk_words_mut};
use talkbank_model::model::{
    CodeSwitchSpan, DeclaredLanguage, DeclaredLanguagesRef, LanguageCode, SwitchLanguage,
    Utterance, Word, WordLanguageMarker,
};
use talkbank_model::validation::{GoverningMark, LanguageResolution};

use crate::language_vetting::MainTierLine;
use crate::retag_language::holds_bare_shortcut;
use crate::vetted_repair::{Judgement, Scope, VettedRepair};

/// What the detector's reading of an unmarked utterance means for it: the
/// part of the reading a tag acts on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnmarkedEvidence {
    /// Confidently the primary language, the one already in force.
    InForce,
    /// Confidently this one declared language, not the primary.
    Declared(LanguageCode),
    /// Confidently something no single declared code names: a language the
    /// file does not declare, or several declared ones the detector cannot
    /// separate.
    Other,
    /// Not judged: too short, not confident, or a language the detector
    /// cannot model.
    Unjudged,
}

/// One unmarked utterance as the detector read it: a candidate for a
/// reader, written by `chatter-languages --format unmarked`; no repair reads
/// it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VettedUnmarked {
    /// The utterance's main-tier line in the vetted bytes.
    pub line: MainTierLine,
    /// What the detector's reading means for it.
    pub evidence: UnmarkedEvidence,
}

/// A reader's reason for a decision: text that is not blank.
///
/// Made only by [`TryFrom<String>`], which refuses blank text, so a decision
/// can never be recorded without one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Reason(String);

/// A decision's reason was blank.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a reading decision needs a reason")]
pub struct BlankReason;

impl TryFrom<String> for Reason {
    type Error = BlankReason;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.trim().is_empty() {
            true => Err(BlankReason),
            false => Ok(Self(text)),
        }
    }
}

impl From<Reason> for String {
    fn from(reason: Reason) -> Self {
        reason.0
    }
}

impl std::fmt::Display for Reason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a reader decided about one unmarked utterance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reading {
    /// The utterance is in this declared language: write `[- code]`.
    Tag(LanguageCode),
    /// The utterance is in the language already in force: leave it.
    Keep,
    /// Mixed or unclear in context: leave it, for review.
    Unclear,
}

/// One reader's decision about one unmarked utterance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadDecision {
    /// The utterance's main-tier line in the bytes read.
    pub line: MainTierLine,
    /// What the reader decided.
    pub decision: Reading,
    /// Why, in the reader's words.
    pub reason: Reason,
    /// What the detector said, recorded as evidence beside the decision;
    /// `None` where it gave no reading. Never decides anything.
    pub detector: Option<UnmarkedEvidence>,
}

/// Why an unmarked utterance was left without a tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftReason {
    /// The reader decided it is in the language already in force.
    Kept(Reason),
    /// The reader found it mixed or unclear.
    Unclear(Reason),
    /// No decision was recorded for it.
    NotRead,
    /// The decision names a code that is not a switch away from the primary
    /// in this declaration: the primary itself, or an undeclared code.
    NotASwitch(LanguageCode),
    /// The decision names a third or later declared code, and the utterance
    /// holds a bare `<...> [@s]` span, which would then switch to nothing
    /// (E248) and which this repair cannot rewrite as explicit.
    ShortcutSpanUnderFurther(LanguageCode),
}

/// An unmarked utterance given a `[- code]` precode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaggedUtterance {
    /// The code written.
    pub code: LanguageCode,
    /// The reader's reason.
    pub reason: Reason,
    /// The detector's evidence recorded beside the decision.
    pub detector: Option<UnmarkedEvidence>,
    /// Words marked by a bare shortcut whose language the tag changed.
    pub shortcut_words_reinterpreted: usize,
    /// Bare `word@s` markers written as `word@s:code`, with the language
    /// they had, because the tag names a further code from which a bare
    /// `@s` switches to nothing.
    pub shortcut_words_made_explicit: usize,
}

/// The repair: tag each unmarked utterance a reader decided is in another
/// declared language.
#[derive(Clone, Copy, Debug, Default)]
pub struct TagLanguages;

/// An unmarked utterance found by [`TagLanguages::scope`], with the
/// declaration its decision is checked against.
pub struct UnmarkedUtterance<'d> {
    declaration: DeclaredLanguagesRef<'d>,
    /// Whether it holds a bare `<...> [@s]` span, found while scoping.
    spans: ShortcutSpans,
}

/// Whether an utterance holds a bare `<...> [@s]` span, whose meaning a tag
/// can change and which this repair has no writer for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShortcutSpans {
    /// None.
    Absent,
    /// At least one.
    Present,
}

/// What a tag does to the utterance's bare shortcuts, chosen in
/// [`TagLanguages::judge`] from what a bare `@s` switches to from the tag's
/// language ([`DeclaredLanguage::shortcut_alternate`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutPlan {
    /// The tag names the secondary: a bare `@s` now switches back to the
    /// primary, the intended restoration, and changed words are counted.
    Reinterpret,
    /// The tag names a further code: a bare `@s` would switch to nothing
    /// (E248), so each bare `word@s` is first made `word@s:code` with the
    /// language it had.
    MakeExplicit,
}

/// Permission to tag one utterance, made only by [`TagLanguages::judge`].
///
/// It is made from a [`Reading::Tag`] decision whose code the declaration
/// proves is a switch away from the primary. The detector's evidence rides
/// along for the report and plays no part in making it.
pub struct TagLicence<'d> {
    /// The proof the code is declared and switches, which the writer takes.
    language: SwitchLanguage<'d>,
    /// What happens to the utterance's bare shortcuts.
    shortcuts: ShortcutPlan,
    /// The declaration, to resolve the utterance's words before and after.
    declaration: DeclaredLanguagesRef<'d>,
    /// The reader's reason.
    reason: Reason,
    /// The detector's recorded evidence.
    detector: Option<UnmarkedEvidence>,
}

impl VettedRepair for TagLanguages {
    type Item = ReadDecision;
    type Judged<'d> = UnmarkedUtterance<'d>;
    type Licence<'d> = TagLicence<'d>;
    type Changed = TaggedUtterance;
    type Left = LeftReason;

    fn scope<'d>(
        &self,
        utterance: &Utterance,
        declaration: DeclaredLanguagesRef<'d>,
    ) -> Scope<UnmarkedUtterance<'d>> {
        match utterance.main.content.language_code {
            // A precoded utterance is not this repair's: a decision at its
            // line is reported as not applied.
            Some(_) => Scope::Outside,
            None => Scope::Judged(UnmarkedUtterance {
                declaration,
                spans: shortcut_spans(&utterance.main.content.content),
            }),
        }
    }

    fn judge<'d>(
        &self,
        judged: Self::Judged<'d>,
        item: Option<&ReadDecision>,
    ) -> Judgement<Self::Licence<'d>, Self::Left> {
        let Some(item) = item else {
            return Judgement::Leave(LeftReason::NotRead);
        };
        match &item.decision {
            Reading::Keep => Judgement::Leave(LeftReason::Kept(item.reason.clone())),
            Reading::Unclear => Judgement::Leave(LeftReason::Unclear(item.reason.clone())),
            Reading::Tag(code) => match judged.declaration.member(code) {
                Some(DeclaredLanguage::Switch(language)) => {
                    // What a bare `@s` switches to from the tag's language:
                    // the primary from the secondary, nothing from a further
                    // code.
                    let shortcuts = match (
                        DeclaredLanguage::Switch(language).shortcut_alternate(),
                        judged.spans,
                    ) {
                        (Some(_), _) => ShortcutPlan::Reinterpret,
                        (None, ShortcutSpans::Absent) => ShortcutPlan::MakeExplicit,
                        (None, ShortcutSpans::Present) => {
                            return Judgement::Leave(LeftReason::ShortcutSpanUnderFurther(
                                code.clone(),
                            ));
                        }
                    };
                    Judgement::Apply(TagLicence {
                        language,
                        shortcuts,
                        declaration: judged.declaration,
                        reason: item.reason.clone(),
                        detector: item.detector.clone(),
                    })
                }
                Some(DeclaredLanguage::InForce(_)) | None => {
                    Judgement::Leave(LeftReason::NotASwitch(code.clone()))
                }
            },
        }
    }

    fn apply(&self, licence: TagLicence<'_>, utterance: &mut Utterance) -> TaggedUtterance {
        let code = licence.language.code().clone();
        // Under a further code, each bare `word@s` keeps its language by
        // becoming explicit before the tag moves the baseline it switched
        // from; the judge left an utterance with a bare span it cannot
        // rewrite.
        let shortcut_words_made_explicit = match licence.shortcuts {
            ShortcutPlan::Reinterpret => 0,
            ShortcutPlan::MakeExplicit => make_shortcuts_explicit(utterance, licence.declaration),
        };
        // Only a word under a bare shortcut can resolve differently, so the
        // words are resolved before and after only when there is one.
        let shortcut_words_reinterpreted =
            match holds_bare_shortcut(&utterance.main.content.content) {
                false => {
                    write_tag(utterance, licence.language);
                    0
                }
                true => {
                    let declaration = Ok(licence.declaration);
                    let (_, before) = utterance.resolve_languages(declaration).into_parts();
                    write_tag(utterance, licence.language);
                    let (_, after) = utterance.resolve_languages(declaration).into_parts();
                    before.shortcut_words_changed(&after)
                }
            };
        TaggedUtterance {
            code,
            reason: licence.reason,
            detector: licence.detector,
            shortcut_words_reinterpreted,
            shortcut_words_made_explicit,
        }
    }
}

/// Whether `content` holds a bare `<...> [@s]` span.
fn shortcut_spans(content: &[talkbank_model::model::UtteranceContent]) -> ShortcutSpans {
    let mut spans = ShortcutSpans::Absent;
    walk_code_switch_spans(content, &mut |span| match span {
        CodeSwitchSpan::Shortcut => spans = ShortcutSpans::Present,
        CodeSwitchSpan::Explicit(_) => {}
    });
    spans
}

/// Write each bare `word@s` of `utterance` as `word@s:code`, with the code
/// the model resolves it to now, under `declaration` and the utterance's
/// current baseline; return how many were written.
///
/// A word's own marker governs it whatever span encloses it, so it is
/// resolved as its own mark ([`GoverningMark::of`] with no span). A bare
/// shortcut that resolves to no single language now is left as it is: it
/// had none to keep.
fn make_shortcuts_explicit(
    utterance: &mut Utterance,
    declaration: DeclaredLanguagesRef<'_>,
) -> usize {
    let baseline = utterance.baseline_language(Ok(declaration));
    let baseline = baseline.code();
    let mut written = 0;
    let mut explicit = |word: &mut Word| {
        if !matches!(word.language_marker(), Some(WordLanguageMarker::Shortcut)) {
            return;
        }
        let resolved = GoverningMark::of(word, None)
            .resolve_with_declaration(baseline, Ok(declaration))
            .resolution;
        match (resolved, word.language_marker_mut()) {
            (LanguageResolution::Single(code), Some(marker)) => {
                *marker = WordLanguageMarker::Explicit(code);
                written += 1;
            }
            (
                LanguageResolution::Single(_)
                | LanguageResolution::Multiple(_)
                | LanguageResolution::Ambiguous(_)
                | LanguageResolution::Unresolved,
                _,
            ) => {}
        }
    };
    walk_words_mut(
        utterance.edit_tiers().main.content.content.as_mut_slice(),
        None,
        &mut |item| match item {
            WordItemMut::Word(word) => explicit(word),
            WordItemMut::ReplacedWord(replaced) => {
                explicit(&mut replaced.word);
                for word in &mut replaced.replacement.words {
                    explicit(word);
                }
            }
            WordItemMut::Separator(_) => {}
        },
    );
    written
}

/// Write the tag the licence proves a switch.
fn write_tag(utterance: &mut Utterance, language: SwitchLanguage<'_>) {
    utterance
        .edit_tiers()
        .main
        .content
        .write_switch_language(language);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, line, run_repair};

    // Test state language-tagging-embedded-bytes: authored CHAT bytes embedded in the test are
    // parsed by the native Tree-sitter parser and bound, through a source-bound edit, to a
    // decisions text the test writes; nothing touches disk.

    const SOURCE: &str = "@UTF8\n@Begin\n@Languages:\tdeu, ita, eng\n\
        @Participants:\tCHI Target_Child\n@ID:\tdeu|test|CHI|||||Target_Child|||\n\
        *CHI:\tvoglio la palla rossa .\n\
        *CHI:\tich will den Ball haben .\n\
        *CHI:\tno .\n\
        *CHI:\tguarda il Hund@s nel giardino .\n\
        *CHI:\t[- ita] dove sono le scarpe ?\n\
        *CHI:\tI want the ball .\n\
        *CHI:\tguarda la palla .\n\
        *CHI:\tdas ist schön .\n@End\n";

    fn decision(line: usize, decision: &str, detector: &str) -> String {
        format!(
            "{{\"line\":{line},\"decision\":{decision},\"reason\":\"read in context\",\
             \"detector\":{detector}}}"
        )
    }

    /// Guards: only a reader's tag decision tags an unmarked utterance, secondary or further
    ///   code alike, and a confident detector reading beside a keep or unclear decision tags
    ///   nothing; a decision naming the primary or an undeclared code leaves the utterance as
    ///   not a switch; an utterance with no decision is left as not read; a decision at a
    ///   precoded line is not applied and is reported as unmatched. The bare `Hund@s` in a
    ///   newly `[- ita]` utterance now resolves to the primary and is counted.
    /// Kind: policy
    /// Not a type: the licence type keeps everything but a tag decision from the writer; what
    ///   remains is matching decisions, data from a file, to utterances by line at run time.
    /// State: [language-tagging-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn only_read_tag_decisions_tag() {
        let ita = r#"{"tag":"ita"}"#;
        let says_ita = r#"{"declared":"ita"}"#;
        let decisions = [
            decision(6, ita, says_ita),
            decision(7, r#""keep""#, r#""in_force""#),
            // The detector reads Italian; the reader found it unclear.
            decision(8, r#""unclear""#, says_ita),
            decision(9, ita, "null"),
            // A decision at the precoded line is not this transform's.
            decision(10, r#"{"tag":"eng"}"#, "null"),
            decision(11, r#"{"tag":"eng"}"#, "null"),
            decision(12, r#"{"tag":"spa"}"#, "null"),
            decision(13, r#"{"tag":"deu"}"#, "null"),
        ];
        let (outcome, out) = run_repair(&TagLanguages, SOURCE, "read_decisions", &decisions);
        let tagged: Vec<_> = outcome
            .changed
            .iter()
            .map(|tag| {
                (
                    tag.line.get().get(),
                    tag.what.code.to_string(),
                    tag.what.shortcut_words_reinterpreted,
                )
            })
            .collect();
        assert_eq!(
            tagged,
            vec![
                (6, "ita".to_owned(), 0),
                (9, "ita".to_owned(), 1),
                (11, "eng".to_owned(), 0)
            ]
        );
        let left: Vec<_> = outcome
            .left
            .iter()
            .map(|left| (left.line.get().get(), left.what.clone()))
            .collect();
        let reason = || Reason::try_from("read in context".to_owned()).expect("reason");
        assert_eq!(
            left,
            vec![
                (7, LeftReason::Kept(reason())),
                (8, LeftReason::Unclear(reason())),
                (12, LeftReason::NotASwitch(code("spa"))),
                (13, LeftReason::NotASwitch(code("deu"))),
            ]
        );
        assert_eq!(outcome.unmatched, vec![line(10)]);
        assert!(
            out.contains("*CHI:\t[- ita] voglio la palla rossa .\n"),
            "{out}"
        );
        assert!(out.contains("*CHI:\tich will den Ball haben .\n"), "{out}");
        assert!(out.contains("*CHI:\tno .\n"), "{out}");
        assert!(
            out.contains("*CHI:\t[- ita] guarda il Hund@s nel giardino .\n"),
            "{out}"
        );
        assert!(
            out.contains("*CHI:\t[- ita] dove sono le scarpe ?\n"),
            "{out}"
        );
        assert!(out.contains("*CHI:\t[- eng] I want the ball .\n"), "{out}");
        assert!(out.contains("*CHI:\tguarda la palla .\n"), "{out}");
    }
    /// Guards: tagging an utterance with a THIRD declared code (`spa, cat, eng`, `[- eng]`)
    ///   writes its bare `pilota@s` as `pilota@s:cat`, the language it had, so the result is
    ///   the authored expected transcript and has no error; before this, the bare `@s` stayed
    ///   and switched to nothing (E248). An utterance holding a bare `<...> [@s]` span, which
    ///   has no writer, is left with that reason rather than tagged into E248.
    /// Kind: transcript
    /// Not a type: the licence's shortcut plan is chosen by type from the model's own
    ///   "what a bare @s switches to" answer; what remains is the rendered transcript and its
    ///   validity, which only the authored bytes and the validator witness.
    /// State: [language-tagging-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_further_code_tag_makes_bare_shortcuts_explicit() {
        let source = include_str!("../../../test-fixtures/tag-languages/third-code.cha");
        let eng = r#"{"tag":"eng"}"#;
        let decisions = [decision(8, eng, "null"), decision(9, eng, "null")];
        let (outcome, out) = run_repair(&TagLanguages, source, "read_decisions", &decisions);
        let tagged: Vec<_> = outcome
            .changed
            .iter()
            .map(|tag| {
                (
                    tag.line.get().get(),
                    tag.what.shortcut_words_made_explicit,
                    tag.what.shortcut_words_reinterpreted,
                )
            })
            .collect();
        assert_eq!(tagged, vec![(8, 1, 0)]);
        let left: Vec<_> = outcome
            .left
            .iter()
            .map(|left| (left.line.get().get(), left.what.clone()))
            .collect();
        assert_eq!(
            left,
            vec![
                (7, LeftReason::NotRead),
                (9, LeftReason::ShortcutSpanUnderFurther(code("eng")))
            ]
        );
        assert_eq!(
            out,
            include_str!("../../../test-fixtures/tag-languages/third-code-expected.cha")
        );
        let mut written = crate::test_support::parse(&out);
        let errors = talkbank_model::ErrorCollector::new();
        written.document_mut().report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            talkbank_model::model::TranscriptName::Anonymous,
        );
        let errors: Vec<_> = errors
            .into_vec()
            .into_iter()
            .filter(|error| error.is_error())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
    }
}
