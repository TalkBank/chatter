//! Participant-role diagnostics for `@Participants` and `@ID`.
//!
//! The vocabulary itself is [`StandardRole`](crate::model::StandardRole):
//! a role outside it is read as
//! [`ParticipantRole::Unrecognized`](crate::model::ParticipantRole::Unrecognized),
//! and this module only words the E532 report for one.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Role_Field>

/// Suggest a likely canonical role for a misspelled or colloquial input.
///
/// This is a heuristic fallback intended for user-facing diagnostics, not a
/// semantic normalization layer.
fn suggest_similar_role(invalid_role: &str) -> &'static str {
    let lower = invalid_role.to_lowercase();

    if lower.contains("chi") {
        "Child or Target_Child"
    } else if lower.contains("mom") || lower.contains("mot") {
        "Mother"
    } else if lower.contains("dad") || lower.contains("fat") {
        "Father"
    } else if lower.contains("adu") {
        "Adult or Target_Adult"
    } else if lower.contains("teach") {
        "Teacher"
    } else if lower.contains("stud") {
        "Student"
    } else {
        "Child, Mother, Father, Adult"
    }
}

/// Report one unrecognized role (E532), at `location`, naming the field it
/// was written in (`role` for `@Participants`, `id_role` for `@ID`).
pub(crate) fn report_unrecognized_role(
    role: &crate::model::UnsupportedSpelling<crate::model::ParticipantRole>,
    location: crate::DiagnosticLocation,
    field: &'static str,
    errors: &impl crate::ErrorSink,
) {
    errors.report(
        crate::ParseError::new(
            crate::ErrorCode::InvalidParticipantRole,
            location,
            crate::ErrorContext::new(role.as_str(), crate::Span::new(0, 0), field),
            format!("Invalid participant role: '{}'", role.as_str()),
        )
        .with_suggestion(format!(
            "Use a valid CHAT role such as: {}",
            suggest_similar_role(role.as_str())
        )),
    );
}
