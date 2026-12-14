//! Auto-repair of the OBVIOUS subset of E370 ("dangling retrace") errors.
//!
//! E370 fires when an utterance's last main-tier content is a retrace marker
//! with nothing after it, e.g. `*CHI: the dog [/] .`. Empirically these are
//! same-speaker splits: the repeated material starts the NEXT same-speaker
//! utterance. This transform joins the two utterances back into one.
//!
//! Three repair scopes are provided, selected via [`RetraceJoinScope`]:
//!
//! - [`RetraceJoinScope::RepetitionOnly`] (default, Wave 1): joins ONLY
//!   partial-repetition retraces (`[/]`, [`RetraceKind::Repetition`]) where the
//!   next same-speaker utterance's leading lexical words repeat the retraced
//!   material. Corrections (`[//]`), multiple retraces (`[///]`), reformulations
//!   (`[/-]`), and non-repeating successors are deliberately left untouched.
//!
//! - [`RetraceJoinScope::RepetitionAndCorrections`] (Wave 3a, opt-in): joins
//!   `[/]` under the SAME verified-repeat gate as `RepetitionOnly` (corrections
//!   never loosens the `[/]` rule), AND additionally joins correction retraces
//!   (`[//]` Full, `[///]` Multiple, `[/-]` Reformulation). Corrections REPLACE
//!   rather than repeat, so for those kinds there is no leading-words repeat
//!   check and no pure-word requirement; the gate is a same-speaker successor.
//!
//! - [`RetraceJoinScope::AllSameSpeakerSuccessor`] (Wave 3b, broadest scope,
//!   opt-in): joins ANY dangling retrace kind, including `[/]` Partial where the
//!   successor does NOT repeat the retraced material, with the immediately-
//!   following same-speaker utterance. No repeat-prefix match is required for
//!   any kind. This covers genuine child-language disfluencies (false starts,
//!   partial words, expansions, fillers) where the transcriber correctly coded a
//!   `[/]` but the successor cannot repeat the abandoned material.
//!
//! # The join
//!
//! The joined utterance is U's content (INCLUDING the trailing retrace marker)
//! followed by V's content, terminated by V's terminator. The two main-tier
//! time bullets are unioned (start = U.start, end = V.end). V is removed as a
//! separate line.
//!
//! # Dependent tiers
//!
//! A naive merge of two `%gra` tiers yields two ROOT relations, which chatter
//! rejects (E723). For Wave 1, if either utterance carried any dependent tier,
//! ALL dependent tiers are DROPPED on the joined utterance and the join is
//! counted as "needs re-morphotag" in the stats. A main tier with no dependent
//! tiers is valid CHAT even when sibling utterances carry them; downstream
//! morphotagging (BA3) regenerates `%mor`/`%gra` later.
//!
//! # References
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>

#![deny(clippy::wildcard_enum_match_arm)]

use std::ops::ControlFlow;

use talkbank_model::alignment::helpers::{WordItem, try_walk_words};
use talkbank_model::model::{
    BracketedItem, Bullet, Line, MainTier, NonPositiveTiming, RetraceContent, RetraceKind,
    TierContent, TierEnding, Utterance, UtteranceContent,
};

/// Controls which dangling-retrace kinds the join transform handles.
///
/// The default variant preserves the Wave-1 conservative behavior; each
/// broader variant is an opt-in extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RetraceJoinScope {
    /// Join only partial-repetition retraces (`[/]`). The successor must lead
    /// with the retraced material as a prefix (the "OBVIOUS" gate). This is the
    /// conservative default and the only behavior prior to Wave 3a.
    #[default]
    RepetitionOnly,
    /// Join partial-repetition retraces AND correction retraces (`[//]` Full,
    /// `[///]` Multiple, `[/-]` Reformulation). Corrections replace rather than
    /// repeat the retraced material, so the leading-words prefix check is
    /// skipped; the gate is same-speaker successor only.
    RepetitionAndCorrections,
    /// Join ANY dangling retrace kind (including `[/]` Partial) with the
    /// immediately-following same-speaker utterance, with NO repeat-prefix
    /// match required (Wave 3b). This covers genuine child-language
    /// disfluencies where the transcriber correctly coded a `[/]` but the
    /// successor does NOT repeat the retraced material (false starts, partial
    /// words, expansions, fillers). The gate is same-speaker successor only.
    AllSameSpeakerSuccessor,
}

/// Repair summary for one CHAT file.
///
/// Counts are accumulated across every join performed in the file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JoinRetraceStats {
    /// Number of dangling-retrace utterances joined with their successor.
    pub joined_utterances: usize,
    /// Number of joined utterances that had to drop dependent tiers because
    /// either side carried `%mor`/`%gra`/other dependent tiers.
    pub needs_remorphotag: usize,
    /// Total number of dependent tiers dropped across all joins.
    pub dependent_tiers_dropped: usize,
}

impl JoinRetraceStats {
    /// Returns `true` when no join was performed.
    pub fn is_empty(self) -> bool {
        self.joined_utterances == 0
    }
}

/// Join dangling-retrace utterances with their same-speaker successor in place.
///
/// Scans the file in document order. The `scope` parameter selects which
/// retrace kinds are eligible; see [`RetraceJoinScope`] for the exact gate
/// applied per kind. See the module docs for the join, bullet-union, and
/// dependent-tier rules.
pub fn join_dangling_retraces(
    chat: &mut talkbank_model::ChatFileEdit,
    scope: RetraceJoinScope,
) -> JoinRetraceStats {
    // The edit owns mutable access. Completed output must pass its consuming admission.
    let chat = chat.document_mut();
    let mut stats = JoinRetraceStats::default();

    // The result owns the processed prefix; the iterator owns the untouched
    // suffix. Only the last result line can meet the next source line, so
    // headers are barriers and self-joins are unrepresentable. A merged line
    // stays last, allowing an entire retrace chain to collapse in one pass.
    chat.edit_lines(|source| {
        let mut joined = Vec::with_capacity(source.len());
        for next in source {
            match (joined.last_mut(), next) {
                (Some(Line::Utterance(previous)), Line::Utterance(successor)) => {
                    match EligibleJoin::admit(previous, successor, scope) {
                        Ok(pair) => pair.apply(&mut stats),
                        Err(successor) => joined.push(Line::Utterance(successor)),
                    }
                }
                (_, next) => joined.push(next),
            }
        }
        joined
    });

    stats
}

/// Whether two already adjacent utterances meet the selected repair policy.
///
/// The `scope` controls which retrace kinds are eligible and what material
/// check is required:
///
/// - For [`RetraceJoinScope::RepetitionOnly`], only `[/]` qualifies, and only
///   when the retraced material is a pure plain-word sequence AND the
///   successor's leading words repeat it as a prefix.
/// - For [`RetraceJoinScope::RepetitionAndCorrections`], `[/]` keeps the SAME
///   verified-repeat gate as `RepetitionOnly` (corrections does not loosen the
///   `[/]` rule); additionally `[//]`/`[///]`/`[/-]` qualify, and those need no
///   prefix check (corrections replace rather than repeat).
/// - For [`RetraceJoinScope::AllSameSpeakerSuccessor`], any kind qualifies;
///   neither a material purity check nor a prefix match is required.
///
/// Adjacency and header boundaries belong to the owning scan, not indices
/// checked here. Independent of scope, the join is refused when the speakers
/// differ, or when the successor carries leading linkers or an
/// utterance-scoped language code (which inlining would silently drop).
fn join_policy_allows(u: &Utterance, v: &Utterance, scope: RetraceJoinScope) -> bool {
    if v.main.speaker != u.main.speaker
        || v.main.content.language_code.is_some()
        || !v.main.content.linkers.is_empty()
    {
        return false;
    }
    match JoinRequirement::for_main(&u.main, scope) {
        None => false,
        Some(JoinRequirement::SameSpeaker) => true,
        Some(JoinRequirement::RepeatedWords(material)) => {
            leading_words_match_prefix(&v.main, material)
        }
    }
}

/// The selected scope determines which evidence this retrace needs.
/// Material belongs only to repetition admission, borrowed from its actual source.
enum JoinRequirement<'a> {
    SameSpeaker,
    RepeatedWords(&'a RetraceContent),
}

impl<'a> JoinRequirement<'a> {
    fn for_main(main: &'a MainTier, scope: RetraceJoinScope) -> Option<Self> {
        let UtteranceContent::Retrace(retrace) = main.content.content.last()? else {
            return None;
        };
        match (retrace.kind, scope) {
            (
                RetraceKind::Repetition
                | RetraceKind::Retracing
                | RetraceKind::Reformulation
                | RetraceKind::FalseStart,
                RetraceJoinScope::AllSameSpeakerSuccessor,
            ) => Some(Self::SameSpeaker),
            (
                RetraceKind::Repetition,
                RetraceJoinScope::RepetitionOnly | RetraceJoinScope::RepetitionAndCorrections,
            ) => Some(Self::RepeatedWords(&retrace.content)),
            (
                RetraceKind::Retracing | RetraceKind::Reformulation | RetraceKind::FalseStart,
                RetraceJoinScope::RepetitionOnly,
            ) => None,
            (
                RetraceKind::Retracing | RetraceKind::Reformulation | RetraceKind::FalseStart,
                RetraceJoinScope::RepetitionAndCorrections,
            ) => Some(Self::SameSpeaker),
        }
    }
}

/// Admit one plain-word prefix item without copying its spelling.
fn plain_word(item: &BracketedItem) -> Option<&talkbank_model::Word> {
    match item {
        BracketedItem::Word(word) => Some(word),
        BracketedItem::AnnotatedWord(_)
        | BracketedItem::ReplacedWord(_)
        | BracketedItem::Event(_)
        | BracketedItem::AnnotatedEvent(_)
        | BracketedItem::Pause(_)
        | BracketedItem::Action(_)
        | BracketedItem::AnnotatedAction(_)
        | BracketedItem::Group(_)
        | BracketedItem::AnnotatedGroup(_)
        | BracketedItem::Retrace(_)
        | BracketedItem::AnnotatedRetrace(_)
        | BracketedItem::PhoGroup(_)
        | BracketedItem::SinGroup(_)
        | BracketedItem::Quotation(_)
        | BracketedItem::AnnotatedQuotation(_)
        | BracketedItem::OverlapPoint(_)
        | BracketedItem::Separator(_)
        | BracketedItem::InternalBullet(_)
        | BracketedItem::OrphanAnnotation(_)
        | BracketedItem::Unreadable(_)
        | BracketedItem::Freecode(_)
        | BracketedItem::LongFeatureBegin(_)
        | BracketedItem::LongFeatureEnd(_)
        | BracketedItem::UnderlineBegin(_)
        | BracketedItem::UnderlineEnd(_)
        | BracketedItem::NonvocalBegin(_)
        | BracketedItem::NonvocalEnd(_)
        | BracketedItem::NonvocalSimple(_)
        | BracketedItem::OtherSpokenEvent(_) => None,
    }
}

/// Compare the borrowed material and successor in one short-circuiting pass.
/// Every prefix item must be a top-level plain word. Successor word order and
/// container descent come from the shared walker. Once matched or refused,
/// no remaining successor subtree is visited.
fn leading_words_match_prefix(main: &MainTier, prefix: &RetraceContent) -> bool {
    enum PrefixDecision {
        Matched,
        Refused,
    }
    let mut remaining = prefix.rest().iter();
    let Some(mut expected) = plain_word(prefix.first()) else {
        return false;
    };
    let decision = try_walk_words(&main.content.content, None, &mut |item| {
        match item {
            WordItem::Word(word) if word.cleaned_text() == expected.cleaned_text() => {}
            WordItem::Word(_) | WordItem::ReplacedWord(_) | WordItem::Separator(_) => {
                return ControlFlow::Break(PrefixDecision::Refused);
            }
        }
        match remaining.next() {
            None => ControlFlow::Break(PrefixDecision::Matched),
            Some(item) => match plain_word(item) {
                Some(word) => {
                    expected = word;
                    ControlFlow::Continue(())
                }
                None => ControlFlow::Break(PrefixDecision::Refused),
            },
        }
    });
    matches!(decision, ControlFlow::Break(PrefixDecision::Matched))
}

/// An admitted mutation owns the successor and exclusively borrows its target.
/// Neither endpoint can change or disappear between policy admission and apply.
struct EligibleJoin<'a> {
    previous: &'a mut Utterance,
    successor: Box<Utterance>,
    unioned_bullet: Option<Bullet>,
}

impl<'a> EligibleJoin<'a> {
    /// Refusal returns the complete untouched successor to the line scan.
    fn admit(
        previous: &'a mut Utterance,
        successor: Box<Utterance>,
        scope: RetraceJoinScope,
    ) -> Result<Self, Box<Utterance>> {
        if previous.main.content.has_unparsed_bullets()
            || successor.main.content.has_unparsed_bullets()
        {
            return Err(successor);
        }
        if !join_policy_allows(previous, &successor, scope) {
            return Err(successor);
        }
        // The previous tier's postcodes are kept before the successor's, so
        // they need its terminator: with none, the join would leave postcodes
        // without a terminator, which the model cannot hold.
        if successor.main.content.ending.is_unterminated()
            && !previous.main.content.ending.postcodes().is_empty()
        {
            return Err(successor);
        }
        let unioned_bullet = union_bullets(
            previous
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed),
            successor
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed),
        );
        match unioned_bullet {
            Ok(unioned_bullet) => Ok(Self {
                previous,
                successor,
                unioned_bullet,
            }),
            // Two bullets that are not both intervals have no union: the
            // pair is left unjoined, as a pair with a rejected bullet is. The
            // refusal is the return of the successor; no caller records why a
            // pair stayed apart.
            Err(NonPositiveTiming::Empty { .. } | NonPositiveTiming::Backward { .. }) => {
                Err(successor)
            }
        }
    }

    /// Consume the admitted pair; no line lookup or endpoint recheck is needed.
    fn apply(self, stats: &mut JoinRetraceStats) {
        let Self {
            previous: u,
            successor,
            unioned_bullet,
        } = self;
        let v = (*successor).into_tiers();

        // Count dependent tiers dropped from BOTH sides before consuming V.
        // Neither set aligns with the joined main tier under this repair policy.
        let dropped = u.dependent_tiers.len() + v.dependent_tiers.len();

        // Exhaustively destructure so future TierContent fields require review.
        // Admission excludes leading linkers and language codes, which cannot
        // be re-expressed mid-utterance. Spans are diagnostic-only here.
        let TierContent {
            linkers: _,
            language_code: _,
            content: v_items,
            ending: successor_ending,
            bullet: _,
            location: _,
        } = v.main.content;

        let u = u.edit_tiers();
        // U retains its retrace marker; V supplies the terminator, and U's
        // postcodes come before V's.
        u.main.content.content.append(v_items);
        match successor_ending {
            TierEnding::Terminated(later) => u.main.content.ending.conclude_with(later),
            // Admission refused this when the previous tier had postcodes,
            // so only its terminator is replaced, by V's absence of one.
            TierEnding::Unterminated => u.main.content.ending = TierEnding::Unterminated,
        }
        u.main.content.bullet = unioned_bullet.map(Into::into);

        if dropped > 0 {
            u.dependent_tiers.clear();
            stats.dependent_tiers_dropped += dropped;
            stats.needs_remorphotag += 1;
        }
        stats.joined_utterances += 1;
    }
}

/// Union two optional main-tier time bullets.
///
/// If both sides carry a bullet, each is admitted as an interval and the
/// result is their hull
/// ([`talkbank_model::model::MediaTiming::hull`]): from the earlier start to
/// the later end, so it is never backward, whatever order the two were
/// written in. If either is empty or backward, there is no union (the
/// [`NonPositiveTiming`] says why) and the caller leaves the pair alone. If
/// only one side has a bullet, that bullet is kept as written. If neither has
/// one, the result is `None`.
fn union_bullets(
    u_bullet: Option<&Bullet>,
    v_bullet: Option<&Bullet>,
) -> Result<Option<Bullet>, NonPositiveTiming> {
    match (u_bullet, v_bullet) {
        (Some(u), Some(v)) => {
            let hull = u.timing.try_admit()?.hull(v.timing.try_admit()?);
            Ok(Some(Bullet::from_timing(
                talkbank_model::Location::Unlocated,
                hull,
            )))
        }
        (Some(u), None) => Ok(Some(u.clone())),
        (None, Some(v)) => Ok(Some(v.clone())),
        (None, None) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::{JoinRetraceStats, RetraceJoinScope, join_dangling_retraces};

    use talkbank_parser::TreeSitterParser;
    use talkbank_parser_tests::test_error::ParseProductTestExt;

    /// Parse, run the join transform (repetition-only scope), and return the
    /// serialized result and stats.
    fn join(chat: &str) -> (String, JoinRetraceStats) {
        join_with_scope(chat, RetraceJoinScope::RepetitionOnly)
    }

    /// Parse, run the join transform with an explicit scope, and return the
    /// serialized result and stats.
    fn join_with_scope(chat: &str, scope: RetraceJoinScope) -> (String, JoinRetraceStats) {
        let parser = TreeSitterParser::new().expect("parser");
        let mut parsed = parser
            .parse_chat_file(chat)
            .expect_error_free()
            .into_editable();
        let stats = join_dangling_retraces(&mut parsed, scope);
        (
            // The edited model's lines, observed: a repair claims no
            // validity, and the command writes it through a source-bound edit.
            parsed
                .admit()
                .expect("recovery-free retrace edit")
                .into_document()
                .unvalidated_text()
                .into_unvalidated_string(),
            stats,
        )
    }

    /// Derive the policy control by replacing the complete authored speech region.
    /// The reference supplies the real CHI/MOT declarations and complete headers.
    fn doc(body: &str) -> String {
        let source = include_str!("../../../corpus/reference/core/basic-conversation.cha");
        let (header, speech) = source
            .split_once("*CHI:\t")
            .expect("first authored child speech anchor");
        assert!(speech.ends_with("@End\n"), "authored terminal End");
        format!("{header}{body}@End\n")
    }

    // Test state join-retrace-reference-edit: each test builds its input from the basic-
    // conversation reference (compiled in with include_str!), keeping its real CHI and MOT
    // declarations, and parses and edits it in memory; nothing touches the filesystem, a process,
    // the network or a live clock.

    // Test concurrency immutable-input-owned-models: inputs are immutable, and each test owns its
    // mutable models and collectors.

    /// The OBVIOUS single-word `[/]` case joins into one utterance.
    /// Guards: an eligible single-word repetition joins with exact counts and output.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The supplied repetition prefix must satisfy join admission, and the renderer must emit the exact single-turn content with the expected counters.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_obvious_partial_retrace() {
        let input = doc("*CHI:\tI want and [/] .\n*CHI:\tand the cat .\n");
        let (out, stats) = join(&input);
        assert_eq!(
            stats,
            JoinRetraceStats {
                joined_utterances: 1,
                needs_remorphotag: 0,
                dependent_tiers_dropped: 0,
            }
        );
        assert!(
            out.contains("*CHI:\tI want and [/] and the cat ."),
            "got:\n{out}"
        );
        assert_eq!(out.matches("*CHI:").count(), 1, "got:\n{out}");
    }

    /// A multi-word group retrace `<the dog> [/]` joins when the successor
    /// repeats the full retraced material as a prefix.
    /// Guards: an eligible group repetition joins with its complete repeated prefix.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. An admitted group can contain several words, whose concrete sequence must match the successor prefix before a repetition join is issued.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_group_form_partial_retrace() {
        let input = doc("*CHI:\t<the dog> [/] .\n*CHI:\tthe dog runs .\n");
        let (out, stats) = join(&input);
        assert_eq!(stats.joined_utterances, 1);
        assert!(
            out.contains("*CHI:\t<the dog> [/] the dog runs ."),
            "got:\n{out}"
        );
    }

    /// When either side carried dependent tiers, the join drops them and
    /// reports the utterance as needing re-morphotag.
    /// Guards: a retrace join reports every dropped dependent tier and remorphotag requirement.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The joined candidate can carry different concrete tier populations on each side, which determine the exact loss count and remorphotag receipt.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn drops_dependent_tiers_and_flags_remorphotag() {
        let input = doc(
            "*CHI:\t<the dog> [/] .\n%mor:\tdet:art|the noun|dog .\n%gra:\t1|2|DET 2|0|ROOT 3|2|PUNCT\n*CHI:\tthe dog runs .\n%mor:\tdet:art|the noun|dog verb|run-3S .\n%gra:\t1|2|DET 2|3|NSUBJ 3|0|ROOT 4|3|PUNCT\n",
        );
        let (out, stats) = join(&input);
        assert_eq!(stats.joined_utterances, 1);
        assert_eq!(stats.needs_remorphotag, 1);
        // Two %mor and two %gra tiers dropped (one of each per side).
        assert_eq!(stats.dependent_tiers_dropped, 4);
        assert!(
            !out.contains("%mor:") && !out.contains("%gra:"),
            "joined utterance must drop dependent tiers, got:\n{out}"
        );
        assert!(
            out.contains("*CHI:\t<the dog> [/] the dog runs ."),
            "got:\n{out}"
        );
    }

    /// Bullets union: start from U, end from V.
    /// Guards: joining turns uses the first start and second end timestamps.
    /// Kind: measurement
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. Two independently admitted bullets supply numeric endpoints, and the join must select the earlier owner's start and successor owner's end in its output.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn unions_main_tier_time_bullets() {
        let input = doc(
            "*CHI:\t<the dog> [/] . \u{0015}0_500\u{0015}\n*CHI:\tthe dog runs . \u{0015}500_1200\u{0015}\n",
        );
        let (out, stats) = join(&input);
        assert_eq!(stats.joined_utterances, 1);
        assert!(out.contains("\u{0015}0_1200\u{0015}"), "got:\n{out}");
    }

    /// Negative (RepetitionOnly): a `[//]` correction is left untouched under
    /// the default scope.
    /// Guards: repetition-only scope preserves a correction retrace.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The concrete correction marker belongs outside repetition-only scope, whose constructor must select an unchanged result for this supplied pair.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn leaves_correction_retrace_untouched_under_repetition_only() {
        let input = doc("*CHI:\tthe cat [//] .\n*CHI:\tthe dog runs .\n");
        let (out, stats) = join(&input);
        assert!(stats.is_empty(), "stats: {stats:?}");
        assert_eq!(out, input);
    }

    /// Negative: a non-repeating successor is left untouched.
    /// Guards: conservative retrace scope preserves a non-repeating successor.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. Both utterances are structurally admitted, while the actual successor word sequence fails the conservative repetition-prefix comparison.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn leaves_non_repeating_successor_untouched() {
        let input = doc("*CHI:\tthe dog [/] .\n*CHI:\twhat happened next .\n");
        let (out, stats) = join(&input);
        assert!(stats.is_empty(), "stats: {stats:?}");
        assert_eq!(out, input);
    }

    /// Negative: a different-speaker successor is left untouched.
    /// Guards: repetition scope preserves a different-speaker successor.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The two supplied speaker codes can differ despite valid declarations, and repetition admission must preserve their separate turns.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn leaves_different_speaker_successor_untouched() {
        let input = doc("*CHI:\tthe dog [/] .\n*MOT:\tthe dog runs .\n");
        let (out, stats) = join(&input);
        assert!(stats.is_empty(), "stats: {stats:?}");
        assert_eq!(out, input);
    }

    // --- Wave 3a: RepetitionAndCorrections scope ---

    /// A dangling `[//]` full-correction retrace joins under
    /// RepetitionAndCorrections, producing `the cat [//] the dog runs .` which
    /// `chatter validate` would accept.
    /// Guards: correction scope joins a full-correction retrace with exact output.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. A full-correction marker selects the correction-enabled branch, whose admitted pair must still render the supplied replacement continuation correctly.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_full_correction_retrace_under_corrections_scope() {
        let input = doc("*CHI:\tthe cat [//] .\n*CHI:\tthe dog runs .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert_eq!(
            stats,
            JoinRetraceStats {
                joined_utterances: 1,
                needs_remorphotag: 0,
                dependent_tiers_dropped: 0,
            }
        );
        assert!(
            out.contains("*CHI:\tthe cat [//] the dog runs ."),
            "expected joined correction retrace, got:\n{out}"
        );
        assert_eq!(out.matches("*CHI:").count(), 1, "got:\n{out}");
    }

    /// A `[//]` dangling retrace with a DIFFERENT-speaker successor is NOT
    /// joined even under RepetitionAndCorrections.
    /// Guards: correction scope refuses a different-speaker successor.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. Correction-enabled scope does not establish that the two actual utterances share a speaker, which remains an admission obligation.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn does_not_join_correction_different_speaker() {
        let input = doc("*CHI:\tthe cat [//] .\n*MOT:\tthe dog runs .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert!(stats.is_empty(), "stats: {stats:?}");
        assert_eq!(out, input);
    }

    /// Dependent tiers on a `[//]` join are dropped and flagged as
    /// needing re-morphotag.
    /// Guards: correction joining reports and drops both turns' dependent tiers.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The supplied correction turns each own dependent tiers, and their actual population must be removed and counted when their boundary disappears.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn drops_dependent_tiers_on_correction_join() {
        let input = doc(
            "*CHI:\tthe cat [//] .\n%mor:\tdet:art|the noun|cat .\n*CHI:\tthe dog runs .\n%mor:\tdet:art|the noun|dog verb|run-3S .\n",
        );
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert_eq!(stats.joined_utterances, 1);
        assert_eq!(stats.needs_remorphotag, 1);
        assert_eq!(stats.dependent_tiers_dropped, 2);
        assert!(!out.contains("%mor:"), "tiers must be dropped, got:\n{out}");
        assert!(
            out.contains("*CHI:\tthe cat [//] the dog runs ."),
            "got:\n{out}"
        );
    }

    /// A dangling `[///]` multiple-retrace joins under RepetitionAndCorrections.
    /// Guards: correction scope includes the multiple-retrace marker.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The external multiple-retrace spelling must lower to the correction-family kind that the selected scope admits for this continuation.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_multiple_retrace_under_corrections_scope() {
        let input = doc("*CHI:\tgoing [///] .\n*CHI:\tI want to go .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert_eq!(stats.joined_utterances, 1);
        assert!(
            out.contains("*CHI:\tgoing [///] I want to go ."),
            "got:\n{out}"
        );
    }

    /// A dangling `[/-]` reformulation retrace joins under RepetitionAndCorrections.
    /// Guards: correction scope includes the reformulation marker.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The external reformulation spelling must retain its kind through parsing and select the correction-enabled join policy.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_reformulation_retrace_under_corrections_scope() {
        let input = doc("*CHI:\tand then [/-] .\n*CHI:\tso we went .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert_eq!(stats.joined_utterances, 1);
        assert!(
            out.contains("*CHI:\tand then [/-] so we went ."),
            "got:\n{out}"
        );
    }

    // --- Wave 3b: AllSameSpeakerSuccessor scope ---

    /// A non-repeating `[/]` successor (the successor does NOT begin with the
    /// retraced material) JOINS under `AllSameSpeakerSuccessor` but NOT under
    /// `RepetitionOnly` or `RepetitionAndCorrections`.
    ///
    /// The fixture uses "要 去 [/]" with successor "我 要 去 公 園": the
    /// retraced material is "要 去" but the successor leads with "我" (not
    /// "要"), so the prefix match fails, confirming a true non-repeat case.
    /// Guards: only broad scope joins the supplied non-repeating Unicode continuation.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The actual Unicode word sequence fails prefix matching, so the scope-dependent constructor must refuse conservative modes and admit the broad mode.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_nonrepeat_partial_retrace_under_all_scope() {
        let input = doc("*CHI:\t要 去 [/] .\n*CHI:\t我 要 去 公 園 .\n");
        let (out_rep, stats_rep) = join_with_scope(&input, RetraceJoinScope::RepetitionOnly);
        assert!(
            stats_rep.is_empty(),
            "RepetitionOnly must not join: {stats_rep:?}"
        );
        assert_eq!(out_rep, input);

        let (out_cor, stats_cor) =
            join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert!(
            stats_cor.is_empty(),
            "RepetitionAndCorrections must not join a non-repeat [/]: {stats_cor:?}"
        );
        assert_eq!(out_cor, input);

        let (out_all, stats_all) =
            join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(
            stats_all.joined_utterances, 1,
            "AllSameSpeakerSuccessor must join: {stats_all:?}"
        );
        assert!(
            out_all.contains("*CHI:\t要 去 [/] 我 要 去 公 園 ."),
            "expected joined non-repeat [/], got:\n{out_all}"
        );
        assert_eq!(out_all.matches("*CHI:").count(), 1, "got:\n{out_all}");
    }

    /// A `[//]` correction still joins under `AllSameSpeakerSuccessor`.
    /// Guards: broad scope includes full-correction joining.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The supplied full-correction pair must remain eligible under the broader scope and retain its exact serialized marker and continuation.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_full_correction_retrace_under_all_scope() {
        let input = doc("*CHI:\tthe cat [//] .\n*CHI:\tthe dog runs .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(stats.joined_utterances, 1);
        assert!(
            out.contains("*CHI:\tthe cat [//] the dog runs ."),
            "got:\n{out}"
        );
    }

    /// A different-speaker successor is NEVER joined, even under
    /// `AllSameSpeakerSuccessor`.
    /// Guards: broad scope still refuses a different-speaker continuation.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. Broad scope relaxes material matching, while the actual unequal speaker values must still prevent this join.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn does_not_join_different_speaker_under_all_scope() {
        let input = doc("*CHI:\t要 去 [/] .\n*MOT:\t要 去 公 園 .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert!(
            stats.is_empty(),
            "different speaker must never join: {stats:?}"
        );
        assert_eq!(out, input);
    }

    /// Dependent tiers are dropped and flagged for re-morphotag under
    /// `AllSameSpeakerSuccessor`.
    /// Guards: broad-scope joining retains explicit dependent-tier loss counts.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The broad-scope candidate carries concrete dependent tiers whose exact loss count must accompany the rebuilt utterance.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn drops_dependent_tiers_under_all_scope() {
        let input = doc(
            "*CHI:\t要 去 [/] .\n%mor:\tverb|要 verb|去 .\n*CHI:\t我 要 去 公 園 .\n%mor:\tpro|我 verb|要 verb|去 noun|公園 .\n",
        );
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(stats.joined_utterances, 1);
        assert_eq!(stats.needs_remorphotag, 1);
        assert_eq!(stats.dependent_tiers_dropped, 2);
        assert!(!out.contains("%mor:"), "tiers must be dropped, got:\n{out}");
    }

    // --- Wave 3c: relaxed pure-word material gate ---

    /// A dangling `[/]` whose retraced material contains an embedded pause
    /// (non-pure-word) JOINS under `AllSameSpeakerSuccessor` but is NOT
    /// joined under `RepetitionOnly` (which needs pure words for prefix-match).
    ///
    /// Fixture: `<the (.) dog> [/]` with successor `the dog runs .`
    /// The embedded `(.)` pause prevents a plain-word repetition proof.
    /// The broad scope admits the same-speaker continuation without that proof.
    /// Guards: broad scope joins pause-bearing repetition material that conservative scope refuses.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. A pause inside the supplied retraced group removes pure-word prefix evidence, which must affect conservative and broad scope admission differently.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_partial_retrace_with_pause_material_under_all_scope() {
        let input = doc("*CHI:\t<the (.) dog> [/] .\n*CHI:\tthe dog runs .\n");

        // RepetitionOnly must NOT join: it needs pure-word material for prefix-match.
        let (out_rep, stats_rep) = join_with_scope(&input, RetraceJoinScope::RepetitionOnly);
        assert!(
            stats_rep.is_empty(),
            "RepetitionOnly must not join non-pure-word material: {stats_rep:?}"
        );
        assert_eq!(out_rep, input);

        // AllSameSpeakerSuccessor MUST join: material is irrelevant for this scope.
        let (out_all, stats_all) =
            join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(
            stats_all.joined_utterances, 1,
            "AllSameSpeakerSuccessor must join [/] with non-pure-word material: {stats_all:?}"
        );
        assert!(
            out_all.contains("*CHI:\t<the (.) dog> [/] the dog runs ."),
            "expected joined output, got:\n{out_all}"
        );
        assert_eq!(out_all.matches("*CHI:").count(), 1, "got:\n{out_all}");
    }

    /// A dangling `[//]` whose retraced material contains an embedded pause
    /// JOINS under `RepetitionAndCorrections` and `AllSameSpeakerSuccessor`,
    /// but NOT under `RepetitionOnly`.
    ///
    /// Fixture: `<my (.) falled> [//]` with successor `I fell down .`
    /// Guards: correction scopes join pause-bearing correction material.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The supplied correction material contains a pause, whose presence must not impose the partial-repetition purity rule on correction-enabled scopes.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn joins_correction_retrace_with_pause_material_under_corrections_scope() {
        let input = doc("*CHI:\t<my (.) falled> [//] .\n*CHI:\tI fell down .\n");

        // RepetitionOnly must NOT join corrections at all.
        let (out_rep, stats_rep) = join_with_scope(&input, RetraceJoinScope::RepetitionOnly);
        assert!(
            stats_rep.is_empty(),
            "RepetitionOnly must not join [//]: {stats_rep:?}"
        );
        assert_eq!(out_rep, input);

        // RepetitionAndCorrections MUST join: corrections skip the prefix-match
        // and the material gate should not apply.
        let (out_cor, stats_cor) =
            join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert_eq!(
            stats_cor.joined_utterances, 1,
            "RepetitionAndCorrections must join [//] with non-pure-word material: {stats_cor:?}"
        );
        assert!(
            out_cor.contains("*CHI:\t<my (.) falled> [//] I fell down ."),
            "expected joined correction, got:\n{out_cor}"
        );
        assert_eq!(out_cor.matches("*CHI:").count(), 1, "got:\n{out_cor}");

        // AllSameSpeakerSuccessor MUST also join.
        let (out_all, stats_all) =
            join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(
            stats_all.joined_utterances, 1,
            "AllSameSpeakerSuccessor must join [//] with non-pure-word material: {stats_all:?}"
        );
        assert!(
            out_all.contains("*CHI:\t<my (.) falled> [//] I fell down ."),
            "got:\n{out_all}"
        );
    }

    /// A different-speaker successor with non-pure-word material is NEVER joined,
    /// even under `AllSameSpeakerSuccessor`.
    /// Guards: pause-bearing material cannot bypass the same-speaker gate.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The actual pair combines pause-bearing material with unequal speakers, and broad material admission must not override the separate speaker refusal.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn does_not_join_pause_material_retrace_different_speaker() {
        let input = doc("*CHI:\t<the (.) dog> [/] .\n*MOT:\tthe dog runs .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert!(
            stats.is_empty(),
            "different speaker must never join: {stats:?}"
        );
        assert_eq!(out, input);
    }

    // --- Review fixes (2026-06-24): chain collapse, header boundary,
    //     successor attributes, scope-ladder monotonicity ---

    /// A CHAIN of same-speaker dangling retraces collapses FULLY in one pass.
    /// `the [/]` -> `the dog [/]` -> `the dog runs`: joining the first two
    /// yields `the [/] the dog [/]`, whose last node is STILL a dangling
    /// retrace. The transform must re-examine the merged line and join the
    /// third utterance too, leaving exactly one utterance (no residual E370).
    /// Guards: one scan collapses a complete dangling-retrace chain.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. After one admitted join the resulting last utterance can meet another source successor, and the actual chain must collapse without another external scan.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn chain_of_dangling_retraces_collapses_in_one_pass() {
        let input = doc("*CHI:\tthe [/] .\n*CHI:\tthe dog [/] .\n*CHI:\tthe dog runs .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(
            stats.joined_utterances, 2,
            "both joins must happen in one pass: {stats:?}\n{out}"
        );
        assert_eq!(
            out.matches("*CHI:").count(),
            1,
            "chain must collapse to ONE utterance, got:\n{out}"
        );
        assert!(
            out.contains("*CHI:\tthe [/] the dog [/] the dog runs ."),
            "got:\n{out}"
        );
    }

    /// A repetition chain also collapses under the DEFAULT scope when each
    /// level prefix-matches: `the [/]` -> `the [/]` -> `the dog`.
    /// Guards: default scope collapses successive prefix-matching repetitions.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. Each newly exposed successor supplies another concrete matching prefix, whose admission must continue until the default-scope chain is exhausted.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn repetition_chain_collapses_under_default_scope() {
        let input = doc("*CHI:\tthe [/] .\n*CHI:\tthe [/] .\n*CHI:\tthe dog .\n");
        let (out, stats) = join(&input);
        assert_eq!(stats.joined_utterances, 2, "{stats:?}\n{out}");
        assert_eq!(out.matches("*CHI:").count(), 1, "got:\n{out}");
    }

    /// A join is REFUSED across an intervening `@`-header (gem / comment):
    /// the successor must be the IMMEDIATELY following line. Crossing a header
    /// would silently move it past the content it scoped (or pull V out of a
    /// gem), producing a structurally wrong file that still parses.
    /// Guards: an intervening header remains a join barrier.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. Adjacency belongs to the source scan, and the actual header line must remain a barrier between otherwise joinable utterances.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn does_not_join_across_intervening_header() {
        let input = doc("*CHI:\tthe dog [/] .\n@Comment:\tchild paused\n*CHI:\tthe dog runs .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert!(
            stats.is_empty(),
            "must not join across a header: {stats:?}\n{out}"
        );
        assert_eq!(
            out.matches("*CHI:").count(),
            2,
            "both utterances must remain, got:\n{out}"
        );
    }

    /// A join is REFUSED when the successor carries an utterance-scoped
    /// language code (`[- code]`); inlining it after the retrace marker would
    /// silently relabel the continuation's language. Verified under all-scope
    /// so only the successor-attribute gate can block it.
    /// Guards: a successor's utterance language prevents an inlining join.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The supplied successor owns an utterance-scoped language value that cannot survive inlining, which must prevent join admission.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn does_not_join_when_successor_has_language_code() {
        let input = doc("*CHI:\tthe dog [/] .\n*CHI:\t[- spa] el perro corre .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert!(
            stats.is_empty(),
            "must not join a [- code] successor: {stats:?}\n{out}"
        );
        assert_eq!(out.matches("*CHI:").count(), 2, "got:\n{out}");
    }

    /// A join is REFUSED when the successor begins with a linker (`++`, `+<`,
    /// ...); inlining it mid-utterance would silently drop the linker.
    /// Guards: a successor's leading linker prevents an inlining join.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The supplied successor's leading linker cannot be preserved mid-utterance, so the constructor must refuse that concrete attribute state.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn does_not_join_when_successor_has_linker() {
        let input = doc("*CHI:\tthe dog [/] .\n*CHI:\t++ the dog runs .\n");
        let (out, stats) = join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert!(
            stats.is_empty(),
            "must not join a ++ linker successor: {stats:?}\n{out}"
        );
        assert_eq!(out.matches("*CHI:").count(), 2, "got:\n{out}");
    }

    /// Scope-ladder monotonicity: a NON-pure-word `[/]` (material contains a
    /// pause) with a NON-repeating successor is NOT joined under `corrections`
    /// (corrections does not loosen the `[/]` repeat rule; it only adds the
    /// correction kinds). It joins ONLY under `all`.
    /// Guards: correction scope preserves its conservative rule for non-pure partial repetitions.
    /// Kind: policy
    /// Not a type: Scope selection now carries either same-speaker policy or borrowed repetition material. EligibleJoin retains both actual endpoints exclusively until consuming application. The actual partial-retrace material lacks a pure-word prefix, and correction scope must preserve its partial-kind restriction while broad scope admits the pair.
    /// State: [join-retrace-reference-edit]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn nonpureword_partial_not_joined_under_corrections_scope() {
        let input = doc("*CHI:\t<the (.) dog> [/] .\n*CHI:\twhat happened next .\n");

        let (out_cor, stats_cor) =
            join_with_scope(&input, RetraceJoinScope::RepetitionAndCorrections);
        assert!(
            stats_cor.is_empty(),
            "corrections must NOT join a non-pure-word [/]: {stats_cor:?}\n{out_cor}"
        );
        assert_eq!(out_cor, input);

        let (_out_all, stats_all) =
            join_with_scope(&input, RetraceJoinScope::AllSameSpeakerSuccessor);
        assert_eq!(
            stats_all.joined_utterances, 1,
            "all-scope must still join it: {stats_all:?}"
        );
    }
}
