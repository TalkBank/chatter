//! Assemble the body of a transcript: utterances and `@Comment` lines.
//!
//! An utterance's main tier arrives as text or as model nodes
//! ([`MainTierInput`]). Text goes through the fragment parser in the
//! description's `@Options` context. Model nodes go through what that parser
//! applies beyond reading characters: the `@Options` interpretation and the
//! trailing-bullet rule. Both then take the description's typed facts
//! (precode, timing, `%com`) the same way, so the two routes differ only in
//! where the main tier's content comes from. The body is consumed: every
//! node, comment and `%com` tier moves into the built file.
//!
//! ```text
//! MainTierInput::Text  --fragment parser-->            Utterance --+
//! MainTierInput::Typed --MainTier::new, bullet rule, interpret--> MainTier --+--> state facts --> Line
//! BodyItem::Comment ----------------------------------------------------------------> Line
//! ```

use talkbank_model::Location;
use talkbank_model::model::{
    Bullet, DeclaredLanguage, DependentTier, Header, LanguageCode, Line, MainTier,
    MainTierLocations, Utterance,
};
use talkbank_model::validation::MainTierSpeaker;

use super::parser::BuildChatContext;
use super::{
    BodyItem, BodyPosition, BuildChatError, MainTierInput, TypedMainTier, UtteranceBuildError,
    UtteranceDesc, UtteranceFact,
};

/// Build every body line, in the description's order, consuming the body:
/// each item's nodes move into the line built from it.
pub(super) fn build_body_lines(
    context: &BuildChatContext<'_>,
    body: Vec<BodyItem>,
) -> Result<Vec<Line>, BuildChatError> {
    let mut lines = Vec::with_capacity(body.len());
    for (position, item) in body.into_iter().enumerate() {
        let line = match item {
            BodyItem::Comment(content) => {
                Line::header(Location::Unlocated, Header::Comment { content })
            }
            BodyItem::Utterance(desc) => {
                let UtteranceDesc {
                    speaker,
                    main,
                    language,
                    timing,
                    comment,
                } = desc;
                let facts = StatedFacts { language, timing };
                let built = build_utterance(context, &speaker, main, facts).map(|mut utterance| {
                    if let Some(comment) = comment {
                        utterance
                            .edit_tiers()
                            .dependent_tiers
                            .push(DependentTier::Com(comment).into());
                    }
                    utterance
                });
                match built {
                    Ok(utterance) => Line::Utterance(Box::new(utterance)),
                    Err(error) => {
                        return Err(BuildChatError::Utterance {
                            position: BodyPosition(position),
                            speaker,
                            error,
                        });
                    }
                }
            }
        };
        lines.push(line);
    }
    Ok(lines)
}

/// The facts a description states beside its main tier that the main tier
/// itself could also state: written by [`state_facts`] for both routes.
struct StatedFacts {
    language: Option<LanguageCode>,
    timing: Option<talkbank_model::model::MediaTiming>,
}

/// Build one utterance from its main tier and stated facts.
fn build_utterance(
    context: &BuildChatContext<'_>,
    speaker: &MainTierSpeaker,
    main: MainTierInput,
    facts: StatedFacts,
) -> Result<Utterance, UtteranceBuildError> {
    let mut utterance = match main {
        MainTierInput::Text(text) => parse_text(context, speaker, &text)?,
        MainTierInput::Typed(typed) => Utterance::new(build_typed(context, speaker, typed)?),
    };
    state_facts(context, &mut utterance.edit_tiers().main, facts)?;
    Ok(utterance)
}

/// Read main-tier text through the fragment parser. Blank text is refused:
/// it is no utterance, and a caller with nothing to say omits the body item
/// rather than handing the builder a line to drop.
fn parse_text(
    context: &BuildChatContext<'_>,
    speaker: &MainTierSpeaker,
    text: &str,
) -> Result<Utterance, UtteranceBuildError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(UtteranceBuildError::BlankText);
    }
    // THE FRAGMENT PARSER, not a fabricated document: `parse_utterance` is
    // the entry point for exactly one main tier line. It once was a whole
    // `format!`ted document with an invented language and corpus. The
    // speaker was admitted as a main-tier speaker (no colon, no whitespace),
    // so it cannot change where the tier's prefix ends.
    let line = format!("*{}:\t{text}", speaker.as_code());
    context
        .parse_utterance(&line)
        .map_err(|diagnostics| UtteranceBuildError::TextRefused { diagnostics })
}

/// Build a main tier from model nodes and bring it to the state the
/// fragment parser leaves a tier it reads: the trailing-bullet rule applied,
/// then interpreted in the description's `@Options` context. Both routes
/// then reach [`state_facts`] in the same state. The nodes are moved, not
/// copied: the description was consumed.
fn build_typed(
    context: &BuildChatContext<'_>,
    speaker: &MainTierSpeaker,
    typed: TypedMainTier,
) -> Result<MainTier, UtteranceBuildError> {
    let TypedMainTier {
        linkers,
        content,
        terminator,
        postcodes,
    } = typed;
    // Precode and bullet are the description's own facts, stated by
    // `state_facts` for both routes; nothing else of a main tier is left out.
    let mut main = MainTier::new(
        MainTierLocations::UNLOCATED,
        speaker.as_code().clone(),
        content.into_vec(),
        terminator,
    )
    .with_linkers(linkers)
    .with_postcodes(postcodes);
    main.content.extract_terminal_bullet();
    context
        .interpret(main)
        .map_err(|location| UtteranceBuildError::NeedsCaOption { location })
}

/// State the description's precode and timing on a main tier, refusing a
/// fact the tier already states and a precode that is not a switch to a
/// secondary language.
///
/// The precode's language is admitted by the description's own declaration
/// (`member`), and its role decides both refusals: no membership is
/// [`UtteranceBuildError::UndeclaredLanguage`], the primary role is
/// [`UtteranceBuildError::PrimaryLanguage`]. The precode is then written by
/// [`TierContent::write_switch_language`](talkbank_model::model::TierContent::write_switch_language),
/// which takes the switch proof the match holds, so nothing here compares
/// codes.
fn state_facts(
    context: &BuildChatContext<'_>,
    main: &mut MainTier,
    facts: StatedFacts,
) -> Result<(), UtteranceBuildError> {
    if let Some(language) = facts.language {
        let Some(member) = context.declaration().member(&language) else {
            return Err(UtteranceBuildError::UndeclaredLanguage { language });
        };
        let switch = match member {
            // The utterance is in the primary language already; a marker
            // repeating the language in force is not written (E780).
            DeclaredLanguage::InForce(_) => {
                return Err(UtteranceBuildError::PrimaryLanguage { language });
            }
            DeclaredLanguage::Switch(switch) => switch,
        };
        if main.content.language_code.is_some() {
            return Err(UtteranceBuildError::StatedTwice(UtteranceFact::Language));
        }
        // A built utterance has no source for its precode, so the writer
        // leaves it unlocated.
        main.content.write_switch_language(switch);
    }
    if let Some(timing) = facts.timing {
        // The description holds an admitted interval, so the bullet written
        // from it is never empty or backward.
        let bullet = Bullet::from_timing(Location::Unlocated, timing);
        state_once(
            &mut main.content.bullet,
            bullet.into(),
            UtteranceFact::Timing,
        )?;
    }
    Ok(())
}

/// Fill an empty slot of the main tier, or refuse a fact stated twice.
fn state_once<T>(
    slot: &mut Option<T>,
    value: T,
    fact: UtteranceFact,
) -> Result<(), UtteranceBuildError> {
    match slot {
        Some(_) => Err(UtteranceBuildError::StatedTwice(fact)),
        None => {
            *slot = Some(value);
            Ok(())
        }
    }
}
