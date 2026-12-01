//! Language declarations and the ID and turn references they govern.

use std::collections::HashSet;

use crate::model::participant::join::IdReference;
use crate::model::{DeclaredLanguagesRef, LanguageCode, Utterance};

/// E755: a `[- CODE]` utterance language must be declared in `@Languages`.
///
/// An utterance-level language switch is substantial language presence,
/// so its language belongs in the `@Languages` declaration; a word-level
/// `@s:CODE` insertion deliberately does NOT carry this requirement
/// (maintainer ruling 2026-07-15,
/// `docs/design/2026-07-15-at-s-language-declaration-decision.md`).
/// Matches CLAN CHECK error 152. The check is skipped when no language
/// is declared at all: a missing/empty `@Languages` is its own header
/// error, and double-flagging every precode against it would be noise.
///
/// Spec: `spec/rules/E755/`.
pub(super) struct TierLanguageScan<'declaration, 'file> {
    declaration: &'declaration LanguageMembership<'file>,
    findings: Vec<UndeclaredTierLanguage<'file>>,
}

struct UndeclaredTierLanguage<'file> {
    code: &'file LanguageCode,
    source: crate::Location,
}

impl<'declaration, 'file> TierLanguageScan<'declaration, 'file> {
    pub(super) const fn new(declaration: &'declaration LanguageMembership<'file>) -> Self {
        Self {
            declaration,
            findings: Vec::new(),
        }
    }

    pub(super) fn observe(&mut self, utterance: &'file Utterance) {
        if let Some(code) = &utterance.main.content.language_code
            && !self.declaration.contains(&code.code)
        {
            self.findings.push(UndeclaredTierLanguage {
                code: &code.code,
                source: utterance.main.location,
            });
        }
    }

    pub(super) fn report(self, errors: &impl crate::ErrorSink) {
        use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};
        for UndeclaredTierLanguage { code, source } in self.findings {
            let code = code.as_str();
            errors.report(
                ParseError::new(
                    ErrorCode::UndeclaredUtteranceLanguage,
                    DiagnosticLocation::from(source.start_point()),
                    ErrorContext::new("", crate::Span::new(0, 0), "utterance_language"),
                    format!(
                        "utterance language '{code}' is not declared in @Languages; an utterance-level switch is substantial language presence and belongs in the header"
                    ),
                )
                .with_suggestion(format!("add '{code}' to the @Languages header")),
            );
        }
    }
}

/// The actual admitted declaration shared by ID and utterance-level checks.
/// Most declarations fit a short scan; the first query of a large declaration
/// builds its index for all subsequent references.
pub(super) struct LanguageMembership<'source>(LanguageLookup<'source>);

enum LanguageLookup<'source> {
    Borrowed(DeclaredLanguagesRef<'source>),
    Indexed {
        declaration: DeclaredLanguagesRef<'source>,
        index: std::cell::OnceCell<HashSet<&'source LanguageCode>>,
    },
}

impl<'source> LanguageMembership<'source> {
    pub(super) const fn of(declaration: DeclaredLanguagesRef<'source>) -> Self {
        if declaration.additional().len() < 4 {
            Self(LanguageLookup::Borrowed(declaration))
        } else {
            Self(LanguageLookup::Indexed {
                declaration,
                index: std::cell::OnceCell::new(),
            })
        }
    }

    fn contains(&self, code: &LanguageCode) -> bool {
        match &self.0 {
            LanguageLookup::Borrowed(declaration) => declaration.contains(code),
            LanguageLookup::Indexed { declaration, index } => index
                .get_or_init(|| declaration.iter().collect())
                .contains(code),
        }
    }
}

/// Check the ID's language (CHECK 122) and its declared role (CHECK 142).
pub(super) fn check_id_consistency(
    reference: &IdReference<'_>,
    membership: Option<&LanguageMembership<'_>>,
    findings: &mut crate::ErrorVec,
) {
    use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};

    let id = reference.id();
    let location = DiagnosticLocation::from(reference.location());
    if let Some(membership) = membership {
        for code in id.language.as_slice() {
            if !membership.contains(code) {
                let text = code.as_str();
                findings.push(
                    ParseError::new(
                        ErrorCode::InvalidLanguageCode,
                        location,
                        ErrorContext::new(text, crate::Span::new(0, text.len()), "id_language"),
                        format!(
                            "Language '{text}' on @ID tier is not defined on @Languages header"
                        ),
                    )
                    .with_suggestion(format!(
                        "Add '{text}' to @Languages header or fix the @ID language field"
                    )),
                );
            }
        }
    }

    // A blank ID role is E515. The declaration's role is from the same
    // speaker; a detached raw model can still supply empty interned text.
    if let Some(id_role) = id.role.written().map(crate::ParticipantRole::as_str)
        && let Some(participant) = reference.declaration()
        && let Some(role) = participant.role()
        && !role.as_str().is_empty()
        && role.as_str() != id_role
    {
        let speaker = &participant.speaker_code;
        let participant_role = role.as_str();
        findings.push(
            ParseError::new(
                ErrorCode::InvalidParticipantRole,
                location,
                ErrorContext::new(id_role, crate::Span::new(0, id_role.len()), "id_role"),
                format!("Speaker '{speaker}' has role '{id_role}' on @ID but '{participant_role}' on @Participants"),
            )
            .with_suggestion("Ensure @ID role matches @Participants role for each speaker"),
        );
    }
}
