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
//! # Bare shortcuts change meaning, and are counted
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
//! Dependent tiers generated from the old labels, such as `%mor`, are not
//! changed and should be regenerated.

use serde::{Deserialize, Serialize};
use talkbank_model::model::{
    DeclaredLanguage, DeclaredLanguagesRef, LanguageCode, SwitchLanguage, Utterance,
};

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
}

/// The repair: tag each unmarked utterance a reader decided is in another
/// declared language.
#[derive(Clone, Copy, Debug, Default)]
pub struct TagLanguages;

/// An unmarked utterance found by [`TagLanguages::scope`], with the
/// declaration its decision is checked against.
pub struct UnmarkedUtterance<'d> {
    declaration: DeclaredLanguagesRef<'d>,
}

/// Permission to tag one utterance, made only by [`TagLanguages::judge`].
///
/// It is made from a [`Reading::Tag`] decision whose code the declaration
/// proves is a switch away from the primary. The detector's evidence rides
/// along for the report and plays no part in making it.
pub struct TagLicence<'d> {
    /// The proof the code is declared and switches, which the writer takes.
    language: SwitchLanguage<'d>,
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
            None => Scope::Judged(UnmarkedUtterance { declaration }),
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
                Some(DeclaredLanguage::Switch(language)) => Judgement::Apply(TagLicence {
                    language,
                    declaration: judged.declaration,
                    reason: item.reason.clone(),
                    detector: item.detector.clone(),
                }),
                Some(DeclaredLanguage::InForce(_)) | None => {
                    Judgement::Leave(LeftReason::NotASwitch(code.clone()))
                }
            },
        }
    }

    fn apply(&self, licence: TagLicence<'_>, utterance: &mut Utterance) -> TaggedUtterance {
        let code = licence.language.code().clone();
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
        }
    }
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

    // Test concurrency language-tagging-owned-models: every test parses its own copy of immutable
    // embedded bytes and owns the resulting model; nothing is shared.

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
    /// Concurrency: [language-tagging-owned-models]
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
}
