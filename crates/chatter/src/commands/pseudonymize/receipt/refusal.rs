//! A rejection can write evidence, but cannot produce publication authority.

use super::{Database, ReceiptError, records};
use sqlx::{Connection, Sqlite, Transaction};
use std::path::Path;
use talkbank_transform::pseudonymize::*;

/// A private evidence owner binds its key to the completed source outcome.
/// Callers can select/admit input or retain an actual output-plan refusal.
pub(in crate::commands::pseudonymize) struct RejectedDocument<'a> {
    key: &'a str,
    outcome: Rejection<'a>,
}

enum Rejection<'a> {
    Unmapped(&'a str),
    Admission(InputRejection<'a>),
    Plan(&'a OutputRefusal<'a>),
}

impl<'a> RejectedDocument<'a> {
    pub(in crate::commands::pseudonymize) fn admit<'map>(
        map: &'map NameMap,
        key: &'a str,
        source: &'a str,
        name: talkbank_model::TranscriptName<'_>,
        rules: talkbank_model::RuleSelection,
        parser: &talkbank_parser::TreeSitterParser,
    ) -> Result<PseudonymizationInput<'a, 'map>, Self> {
        let names = map.for_transcript(key).ok_or(Self {
            key,
            outcome: Rejection::Unmapped(source),
        })?;
        names
            .admit_document(source, name, rules, parser)
            .map_err(|rejected| Self {
                key,
                outcome: Rejection::Admission(rejected),
            })
    }

    pub(in crate::commands::pseudonymize) fn plan(
        key: &'a str,
        refusal: &'a OutputRefusal<'a>,
    ) -> Self {
        Self {
            key,
            outcome: Rejection::Plan(refusal),
        }
    }
}

pub(in crate::commands::pseudonymize) async fn record_rejection(
    receipt: &Path,
    rejected: RejectedDocument<'_>,
) -> Result<(), ReceiptError> {
    let key = rejected.key;
    let (source, status, reason) = match &rejected.outcome {
        Rejection::Unmapped(source) => (*source, "unmapped", "no_map_entry".to_owned()),
        Rejection::Admission(rejected) => (
            rejected.input(),
            "input_refused",
            format!("{:?}", rejected.reason()),
        ),
        Rejection::Plan(refusal) => (
            refusal.plan().source(),
            "output_refused",
            format!("{:?}", refusal.reason()),
        ),
    };
    let mut database = Database::create(receipt).await?;
    let mut transaction = database
        .connection
        .begin()
        .await
        .map_err(|_| ReceiptError::Storage)?;
    sqlx::query("INSERT INTO document (id, schema_version, map_key, source_blake3, status, reason) VALUES (1, 1, ?, ?, ?, ?)")
        .bind(key).bind(blake3::hash(source.as_bytes()).to_hex().as_str()).bind(status).bind(reason)
        .execute(&mut *transaction).await.map_err(|_| ReceiptError::Storage)?;
    if let Rejection::Plan(refusal) = rejected.outcome {
        records::write_proposals(&mut transaction, refusal.plan()).await?;
    }
    transaction
        .commit()
        .await
        .map_err(|_| ReceiptError::Storage)?;
    database.sync()?;
    database.close().await
}

fn integer(value: Option<usize>) -> Result<Option<i64>, ReceiptError> {
    value
        .map(i64::try_from)
        .transpose()
        .map_err(|_| ReceiptError::Storage)
}

async fn insert(
    transaction: &mut Transaction<'_, Sqlite>,
    domain: &str,
    reason: &str,
    location: Option<WordLocation>,
    // The refused word's source location: `None` when the refusal has no
    // word, `Some(Unlocated)` when the word has no source position.
    source: Option<talkbank_model::Location>,
    tier: Option<&str>,
) -> Result<(), ReceiptError> {
    let target = location.and_then(|location| match location.spelling() {
        WordSpelling::Spoken => None,
        WordSpelling::ReplacementTarget(index) => Some(index),
    });
    sqlx::query("INSERT INTO refusal (document_id, domain, reason, utterance, word, target, source_start, source_end, tier) VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(domain).bind(reason).bind(integer(location.map(WordLocation::utterance))?)
        .bind(integer(location.map(WordLocation::word))?).bind(integer(target)?)
        .bind(integer(source.and_then(talkbank_model::Location::span).map(|span| span.start()))?)
        .bind(integer(source.and_then(talkbank_model::Location::span).map(|span| span.end()))?)
        .bind(tier).execute(&mut **transaction).await.map_err(|_| ReceiptError::Storage)?;
    Ok(())
}

pub(super) async fn write_findings(
    transaction: &mut Transaction<'_, Sqlite>,
    plan: &LexicalPlan<'_>,
) -> Result<(), ReceiptError> {
    for word in plan.refusals() {
        insert(
            transaction,
            "word",
            &format!("{:?}", word.reason()),
            Some(word.location()),
            Some(word.source()),
            None,
        )
        .await?;
    }
    for review in plan.morphology() {
        if let MorphologyOutcome::Refused { reason, .. } = review.outcome() {
            insert(
                transaction,
                "mor",
                &format!("{reason:?}"),
                Some(review.location()),
                Some(review.word().location),
                Some("mor"),
            )
            .await?;
        }
    }
    for review in plan.timing() {
        if let TimingOutcome::Refused(reason) = review.outcome() {
            insert(
                transaction,
                "wor",
                &format!("{reason:?}"),
                None,
                Some(review.original().location),
                Some("wor"),
            )
            .await?;
        }
    }
    for review in plan.pronunciation() {
        let reason = match review.evidence() {
            PronunciationEvidence::AlignedItem(_) => "aligned_pronunciation",
            PronunciationEvidence::CompanionReview => "companion_review",
            PronunciationEvidence::MissingAlignment => "missing_alignment",
        };
        insert(
            transaction,
            "pronunciation",
            reason,
            Some(review.location()),
            Some(review.tier().location()),
            Some(review.tier().kind()),
        )
        .await?;
    }
    if plan.header_fields().is_err() {
        insert(transaction, "metadata", "source_binding", None, None, None).await?;
    }
    if plan.free_text().is_err() {
        insert(transaction, "prose", "source_binding", None, None, None).await?;
    }
    Ok(())
}
