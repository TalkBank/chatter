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
//! its main-tier line, the decision ([`Reading`]: tag with a code, keep as
//! it is, or unclear and left for review), a [`Reason`] that cannot be
//! blank, and, as recorded evidence only, what the detector said
//! ([`UnmarkedEvidence`], from `chatter-languages --format unmarked`, which
//! proposes the candidates). The file is matched to the transcript by the
//! digest of its bytes through the shared contract in
//! [`crate::language_vetting`].
//!
//! # A tag is made only from a read decision
//!
//! The decision for one utterance is a [`Decision`]: leave it (with the
//! reason), or a [`TagLicence`]. A licence has private fields and is made in
//! exactly one place, from a [`Reading::Tag`] decision whose code the
//! model's role owner ([`talkbank_model::model::DeclaredLanguagesRef::member`])
//! confirms is a declared language other than the primary. The detector's
//! evidence is never consulted on that edge, so no reading of the detector,
//! however confident, can make a licence; and the only route to the language
//! writer is [`TagLicence::apply`], which consumes the licence.
//!
//! ```mermaid
//! flowchart TD
//!     U["unmarked utterance, its main-tier line"] --> R{"read decision at the line?"}
//!     R -->|"none"| NV["left: NotRead"]
//!     R -->|"Keep / Unclear, with reason"| L["left, with the reader's reason"]
//!     R -->|"Tag(code), with reason"| M{"member(code): Secondary or Further?"}
//!     M -->|"Primary or undeclared"| NS["left: NotASwitch"]
//!     M -->|"yes"| T["TagLicence"]
//!     T -->|"apply (consumes)"| W["TierContent::set_utterance_language: [- code]"]
//!     D["detector evidence"] -.->|"reported beside the decision, never decides"| R
//! ```
//!
//! A decision at a line that is not an unmarked utterance's main tier (a
//! precoded utterance, a header) is not applied and is reported, so no
//! decision is silently dropped.
//!
//! The precode is written by the one writer of an utterance language,
//! [`talkbank_model::model::TierContent::set_utterance_language`], the same
//! one `primary-language` and `drop-redundant-precodes` go through.
//!
//! # Bare shortcuts change meaning, and are counted
//!
//! A bare `@s` switches between the primary and the secondary language, so
//! in an utterance newly tagged with the secondary a bare `@s` word now
//! resolves to the primary. That is usually the restoration of what the
//! transcriber meant (the shortcut was written against the utterance's real
//! language), but it is a change, so each tag reports how many words marked
//! by a bare shortcut resolve differently, with the model's own resolver run
//! before and after ([`crate::primary_language::shortcut_words_changed`]).
//!
//! Dependent tiers generated from the old labels, such as `%mor`, are not
//! changed and should be regenerated.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use talkbank_model::model::{
    DeclaredLanguage, DeclaredLanguagesRef, DeclaredRole, LanguageCode, LanguageDeclarationError,
    Utterance, UtteranceLanguageWrite,
};
use talkbank_model::{ChatFileEdit, SourceIndex};

use crate::language_vetting::SourceDigest;
use crate::primary_language::shortcut_words_changed;

/// What the detector's reading of an unmarked utterance means for it: the
/// part of the reading a tag acts on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnmarkedEvidence {
    /// Confidently the primary language, the one already in force.
    InForce,
    /// Confidently this one declared language, not the primary: the only
    /// evidence a tag can be made from.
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
    /// The 1-based line of the utterance's main tier (`*SPK:`) in the vetted
    /// bytes.
    pub line: NonZeroUsize,
    /// What the detector's reading means for it.
    pub evidence: UnmarkedEvidence,
}

/// One file's vetted unmarked utterances, bound to the bytes that were
/// judged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnmarkedFileVetting {
    /// The digest of the bytes the vetting judged.
    pub source: SourceDigest,
    /// Every placed unmarked utterance of the file, in file order.
    pub utterances: Vec<VettedUnmarked>,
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
    /// The 1-based line of the utterance's main tier in the bytes read.
    pub line: NonZeroUsize,
    /// What the reader decided.
    pub decision: Reading,
    /// Why, in the reader's words.
    pub reason: Reason,
    /// What the detector said, recorded as evidence beside the decision;
    /// `None` where it gave no reading. Never decides anything.
    pub detector: Option<UnmarkedEvidence>,
}

/// One file's reading decisions, bound to the bytes that were read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionsFile {
    /// The digest of the bytes read.
    pub source: SourceDigest,
    /// The decisions, one per line read.
    pub decisions: Vec<ReadDecision>,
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

/// An unmarked utterance left as it is, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftUtterance {
    /// Its main tier's 1-based line.
    pub line: NonZeroUsize,
    /// Why it has no tag.
    pub reason: LeftReason,
}

/// An unmarked utterance given a `[- code]` precode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaggedUtterance {
    /// Its main tier's 1-based line.
    pub line: NonZeroUsize,
    /// The code written.
    pub code: LanguageCode,
    /// The reader's reason.
    pub reason: Reason,
    /// The detector's evidence recorded beside the decision.
    pub detector: Option<UnmarkedEvidence>,
    /// Words marked by a bare shortcut whose language the tag changed.
    pub shortcut_words_reinterpreted: usize,
}

/// What [`apply_read_decisions`] did to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagOutcome {
    /// The utterances tagged, in file order.
    pub tagged: Vec<TaggedUtterance>,
    /// The unmarked utterances left untagged, in file order.
    pub left: Vec<LeftUtterance>,
    /// Lines with a decision that are not an unmarked utterance's main tier,
    /// in line order: decisions not applied.
    pub unmatched: Vec<NonZeroUsize>,
}

/// Why no utterance of a file could be tagged. The caller writes nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TagRefusal {
    /// The file has no single usable `@Languages` declaration.
    #[error(transparent)]
    Declaration(#[from] LanguageDeclarationError),
    /// An utterance has no source position, so it cannot be matched to the
    /// decisions' lines. A parsed file places every utterance.
    #[error("an utterance has no source position")]
    Unplaced,
    /// The decisions file has two different decisions for one line.
    #[error("two different decisions for line {0}")]
    Conflict(NonZeroUsize),
    /// Internal: the shared language writer did not write a precode for a
    /// language the role owner called a switch, at this line. A defect,
    /// never a property of a file.
    #[error("internal: the language writer did not write the precode at line {0}")]
    WriterDisagreed(NonZeroUsize),
}

/// Tag the unmarked utterances of `file` that `decided` records a reader's
/// tag decision for.
///
/// `source` is the exact text `file` was parsed from, unedited, so main-tier
/// positions map to the decisions' lines; the caller has already matched
/// `decided` to it by [`SourceDigest`].
///
/// # Errors
///
/// A file with no usable declaration, or two different decisions for one
/// line, is refused before any edit. An utterance with no source position
/// ([`TagRefusal::Unplaced`]) and [`TagRefusal::WriterDisagreed`] (an
/// internal defect) are found mid-walk; the model may then be partly edited,
/// and the caller must not write it.
pub fn apply_read_decisions(
    file: &mut ChatFileEdit,
    source: &str,
    decided: &[ReadDecision],
) -> Result<TagOutcome, TagRefusal> {
    let index = SourceIndex::new(source);
    // Owned, so the declaration can be read while utterances are edited.
    let declaration = file.document().language_declaration()?.to_owned();
    let declaration = declaration.as_ref();
    let mut records = by_line(decided)?;

    let mut outcome = TagOutcome {
        tagged: Vec::new(),
        left: Vec::new(),
        unmatched: Vec::new(),
    };
    // One walk: each utterance is decided and, if licensed, tagged in place,
    // so no decision can be paired with the wrong utterance.
    for utterance in file.document_mut().utterances_mut() {
        match decide(utterance, declaration, &index, &mut records)? {
            Decision::Precoded => {}
            Decision::Leave(left) => outcome.left.push(left),
            Decision::Tag(licence) => outcome.tagged.push(licence.apply(utterance, declaration)?),
        }
    }
    // Every decision met by an unmarked utterance was taken out of the map;
    // what is left was not applied, and is reported.
    outcome.unmatched = records.into_keys().collect();
    outcome.unmatched.sort_unstable();
    Ok(outcome)
}

/// The decisions by line, each line once.
fn by_line(decided: &[ReadDecision]) -> Result<HashMap<NonZeroUsize, &ReadDecision>, TagRefusal> {
    let mut records = HashMap::with_capacity(decided.len());
    for record in decided {
        match records.entry(record.line) {
            Entry::Vacant(slot) => {
                slot.insert(record);
            }
            Entry::Occupied(seen) => {
                if *seen.get() != record {
                    return Err(TagRefusal::Conflict(record.line));
                }
            }
        }
    }
    Ok(records)
}

/// What happens to one utterance.
enum Decision<'d> {
    /// It already has a precode: not this transform's.
    Precoded,
    /// An unmarked utterance left as it is.
    Leave(LeftUtterance),
    /// An unmarked utterance a reader decided is in another declared
    /// language.
    Tag(TagLicence<'d>),
}

/// Permission to tag one utterance: made only by [`decide`], from a
/// [`Reading::Tag`] decision whose code the declaration holds as a switch
/// away from the primary. The detector's evidence rides along for the
/// report and plays no part in making it.
struct TagLicence<'d> {
    /// The utterance's main-tier line.
    line: NonZeroUsize,
    /// The proof the code is declared, and not the primary.
    language: DeclaredLanguage<'d>,
    /// The reader's reason.
    reason: Reason,
    /// The detector's recorded evidence.
    detector: Option<UnmarkedEvidence>,
}

impl TagLicence<'_> {
    /// Write the licensed precode on `utterance`, the one the licence was
    /// decided for, consuming the licence.
    fn apply(
        self,
        utterance: &mut Utterance,
        declaration: DeclaredLanguagesRef<'_>,
    ) -> Result<TaggedUtterance, TagRefusal> {
        let (_, before) = utterance.resolve_languages(Ok(declaration)).into_parts();
        let written = utterance
            .edit_tiers()
            .main
            .content
            .set_utterance_language(self.language);
        match written {
            UtteranceLanguageWrite::Precode => {}
            // The licence holds a non-primary role, for which the writer
            // always writes a precode: a defect, reported as such.
            UtteranceLanguageWrite::InForce => return Err(TagRefusal::WriterDisagreed(self.line)),
        }
        let (_, after) = utterance.resolve_languages(Ok(declaration)).into_parts();
        Ok(TaggedUtterance {
            line: self.line,
            code: self.language.code().clone(),
            reason: self.reason,
            detector: self.detector,
            shortcut_words_reinterpreted: shortcut_words_changed(&before, &after),
        })
    }
}

/// Decide one utterance from its precode, its line and the decision recorded
/// there, taking that decision out of `records`.
fn decide<'d>(
    utterance: &Utterance,
    declaration: DeclaredLanguagesRef<'d>,
    index: &SourceIndex,
    records: &mut HashMap<NonZeroUsize, &ReadDecision>,
) -> Result<Decision<'d>, TagRefusal> {
    if utterance.main.content.language_code.is_some() {
        return Ok(Decision::Precoded);
    }
    let line = utterance
        .main
        .location
        .span()
        .map(|span| index.position_of(span.start()).line)
        .ok_or(TagRefusal::Unplaced)?;
    let leave = |reason| Ok(Decision::Leave(LeftUtterance { line, reason }));
    let Some(record) = records.remove(&line) else {
        return leave(LeftReason::NotRead);
    };
    match &record.decision {
        Reading::Keep => leave(LeftReason::Kept(record.reason.clone())),
        Reading::Unclear => leave(LeftReason::Unclear(record.reason.clone())),
        Reading::Tag(code) => match declaration.member(code) {
            Some(language) => match language.role() {
                DeclaredRole::Secondary | DeclaredRole::Further => Ok(Decision::Tag(TagLicence {
                    line,
                    language,
                    reason: record.reason.clone(),
                    detector: record.detector.clone(),
                })),
                DeclaredRole::Primary => leave(LeftReason::NotASwitch(code.clone())),
            },
            None => leave(LeftReason::NotASwitch(code.clone())),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, parse, render};

    // Test state language-tagging-embedded-bytes: authored CHAT bytes embedded in the test are
    // parsed by the native Tree-sitter parser into an owned editable model; nothing touches disk.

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

    fn record(line: usize, decision: Reading, detector: Option<UnmarkedEvidence>) -> ReadDecision {
        ReadDecision {
            line: NonZeroUsize::new(line).expect("line"),
            decision,
            reason: Reason::try_from("read in context".to_owned()).expect("reason"),
            detector,
        }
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
        let mut file = parse(SOURCE);
        let ita = || Reading::Tag(code("ita"));
        let says_ita = || Some(UnmarkedEvidence::Declared(code("ita")));
        let records = [
            record(6, ita(), says_ita()),
            record(7, Reading::Keep, Some(UnmarkedEvidence::InForce)),
            // The detector reads Italian; the reader found it unclear.
            record(8, Reading::Unclear, says_ita()),
            record(9, ita(), None),
            // A decision at the precoded line is not this transform's.
            record(10, Reading::Tag(code("eng")), None),
            record(11, Reading::Tag(code("eng")), None),
            record(12, Reading::Tag(code("spa")), None),
            record(13, Reading::Tag(code("deu")), None),
        ];
        let outcome = apply_read_decisions(&mut file, SOURCE, &records).expect("declared");
        let tagged: Vec<_> = outcome
            .tagged
            .iter()
            .map(|tag| {
                (
                    tag.line.get(),
                    tag.code.to_string(),
                    tag.shortcut_words_reinterpreted,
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
            .map(|left| (left.line.get(), left.reason.clone()))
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
        assert_eq!(
            outcome.unmatched,
            vec![NonZeroUsize::new(10).expect("line")]
        );
        let out = render(&file);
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

    /// Guards: with no decisions every unmarked utterance is left as not read, and two
    ///   different decisions for one line are refused before any edit.
    /// Kind: policy
    /// Not a type: decisions arrive as data from a file; two for one line is a property of
    ///   that data, found when it is indexed by line.
    /// State: [language-tagging-embedded-bytes]
    /// Concurrency: [language-tagging-owned-models]
    #[test]
    fn missing_and_conflicting_decisions() {
        let mut file = parse(SOURCE);
        let outcome = apply_read_decisions(&mut file, SOURCE, &[]).expect("declared");
        assert!(outcome.tagged.is_empty());
        assert_eq!(outcome.left.len(), 7);
        assert!(
            outcome
                .left
                .iter()
                .all(|left| left.reason == LeftReason::NotRead)
        );

        let mut file = parse(SOURCE);
        let conflicting = [
            record(6, Reading::Tag(code("ita")), None),
            record(6, Reading::Unclear, None),
        ];
        assert_eq!(
            apply_read_decisions(&mut file, SOURCE, &conflicting),
            Err(TagRefusal::Conflict(NonZeroUsize::new(6).expect("line")))
        );
        assert_eq!(render(&file), render(&parse(SOURCE)));
    }
}
