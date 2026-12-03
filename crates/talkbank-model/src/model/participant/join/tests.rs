//! Wire contract for retained participant metadata.

use indexmap::IndexMap;

use super::build_participants_from_lines;
use crate::model::{
    Header, IDHeader, LanguageCode, Line, NotOneParticipantWord, Participant, ParticipantEntry,
    ParticipantName, SpeakerCode, StandardRole,
};
use crate::{ErrorCode, ErrorCollector, ParseError};

/// Run the join over fixture headers, returning the map and the diagnostics it
/// reported.
///
/// The sink is the join's only route to the map, so this is also the shortest
/// honest way to read the diagnostics back.
fn join(headers: Vec<Header>) -> (IndexMap<SpeakerCode, Participant>, Vec<ParseError>) {
    let lines: Vec<Line> = headers
        .into_iter()
        .map(|header| Line::header(crate::Location::Unlocated, header))
        .collect();
    let errors = ErrorCollector::new();
    let participants = build_participants_from_lines(&lines).report_into(&errors);
    (participants, errors.into_vec())
}

/// An `@ID` for the shared fixture language.
fn id(speaker: &str, role: StandardRole) -> Result<IDHeader, Box<dyn std::error::Error>> {
    Ok(IDHeader::new(
        LanguageCode::new("eng")
            .map_err(|error| format!("test literal is non-empty: {error:?}"))?,
        speaker,
        role,
    ))
}

/// A single-speaker `@Participants` declaration. `name` is admitted at run
/// time, so a name that is not one word fails the test through `?`.
fn declares(
    speaker: &str,
    name: &str,
    role: StandardRole,
) -> Result<Header, NotOneParticipantWord> {
    Ok(Header::Participants {
        entries: vec![ParticipantEntry::new(
            SpeakerCode::new(speaker),
            Some(ParticipantName::new(name)?),
            role.into(),
        )]
        .into(),
    })
}

/// A rejected ID cannot establish absence, even after the wire loses locations.
/// Guards: Rejected ID evidence preserves uncertainty through JSON roundtrip.
/// Kind: wire
/// Not a type: The join retains declaration membership and borrowed matched metadata before
///   consuming its report into owned snapshots. Raw malformed ID bytes must suppress invented
///   absence while readable orphan metadata still proves inconsistency.
/// State: none
/// Concurrency: none
#[test]
fn rejected_id_preserves_uncertainty_without_inventing_metadata()
-> Result<(), Box<dyn std::error::Error>> {
    let rejected = Header::UnparsedID(crate::model::UnparsedIDHeader::new(
        crate::Location::Unlocated,
        "@ID:\teng,,ara|corpus|CHI|||||Target_Child|||",
    ));
    for header in [
        rejected.clone(),
        serde_json::from_value(serde_json::to_value(rejected)?)?,
    ] {
        let (participants, errors) = join(vec![
            declares("CHI", "Ruth", StandardRole::TargetChild)?,
            header,
            Header::ID(id("INV", StandardRole::Investigator)?),
        ]);
        assert!(participants.is_empty());
        assert!(
            errors
                .iter()
                .all(|error| error.code != ErrorCode::SpeakerNotDefined)
        );
        // Readable orphan metadata still proves its own inconsistency.
        assert!(
            errors
                .iter()
                .any(|error| error.code == ErrorCode::OrphanIDHeader)
        );
    }
    Ok(())
}
