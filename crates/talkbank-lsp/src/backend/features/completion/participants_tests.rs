//! Native declared-identity and missing-role completion contracts.

use super::*;
use crate::test_fixtures::anonymous_analysis as analyze;
use talkbank_model::model::ReadChatFile;

/// Guards: Speaker-prefix completion offers declared identities and separately admits ID-only
///   evidence when a participant declaration is absent. Each identity is offered once.
/// Kind: boundary
/// Not a type: Source-bound syntax prevents mixing producers. Declaration and ID-only fallback
///   remain authored CHAT choices. Native sources must select the right evidence and emit the
///   exact CHI/MOT labels, class kinds and token edits.
/// State: Each case owns one completed native analysis. The absent-declaration case keeps real
///   findings while exercising the healthy-region reader. No filesystem access is required.
/// Concurrency: Analyses and candidate vectors are independently owned local values.
#[test]
fn speaker_code_completion_preserves_declaration_and_id_only_evidence() {
    let declared = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child, MOT Mother\n@ID:\teng|corpus|CHI|||||Child|||\n@ID:\teng|corpus|MOT|||||Mother|||\n*CHI:\thello .\n@End\n";
    let id_only = declared.replace("@Participants:\tCHI Child, MOT Mother\n", "");
    for source in [declared, &id_only] {
        let analysis = analyze(source);
        let syntax = analysis.syntax().expect("native syntax");
        if source == id_only {
            assert!(matches!(
                syntax.file().participant_declaration(),
                Err(talkbank_model::model::ParticipantDeclarationError::Absent)
            ));
        }
        let start = source.find("*CHI").expect("speaker token");
        let position = utils::offset_to_position(source, start + 1);
        let Some(CompletionResponse::Array(items)) = completion(&syntax, position) else {
            panic!("speaker completion response");
        };
        let labels: Vec<_> = items.iter().map(|item| item.label.as_str()).collect();
        assert_eq!(labels, ["CHI", "MOT"]);
        for item in items {
            assert_eq!(item.kind, Some(CompletionItemKind::CLASS));
            let Some(CompletionTextEdit::Edit(edit)) = item.text_edit else {
                panic!("explicit speaker token edit");
            };
            assert_eq!(edit.new_text, item.label);
            assert_eq!(
                utils::position_to_offset(source, edit.range.start),
                start + 1
            );
            assert_eq!(utils::position_to_offset(source, edit.range.end), start + 4);
        }
    }
}

// Test concurrency lsp-completion-owned-strings: all edits operate on owned strings with local
// parser/tree owners. No editor session process state or filesystem is shared.

/// Guards: Missing participant declarations produce no invented speaker suggestions.
/// Kind: boundary
/// Not a type: Source-bound syntax restricts producer identity. The header-only native source
///   supplies neither a declaration nor ID evidence, and must emit no invented speaker list.
/// State: One native header-only analysis retains its actual findings. No external resource
///   is needed to observe absent participant evidence.
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn complete_speaker_code_empty_when_no_participants() {
    let content = "@UTF8\n@Begin\n@Languages:\teng\n@End\n";
    let analysis = analyze(content);
    let result = complete_speaker_code(
        &analysis.document(),
        PrefixCompletionSite::Token(Range::default()),
    );
    assert!(
        result.is_none(),
        "Expected None when no participants declared"
    );
}

/// Guards: Speaker completion retains declared identity without filling its missing role from
///   ID metadata.
/// Kind: boundary
/// Not a type: Declaration evidence distinguishes a missing role from an ID-provided role.
///   Presentation policy must retain that absence. The native E513 specimen must suggest CHI
///   without detail and with explicit role-missing documentation.
/// State: One native source analysis retains the E513 validation rejection and its declared
///   participants. No external resource is needed for the role-presentation decision.
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn completion_preserves_the_declared_speaker_with_a_missing_role() {
    let source = include_str!("../../../../../../spec/rules/E513/a-code-with-no-role.cha");
    let analysis = analyze(source);
    let items = complete_speaker_code(
        &analysis.document(),
        PrefixCompletionSite::Token(Range::default()),
    )
    .expect("known speaker");
    let chi = items.iter().find(|item| item.label == "CHI").expect("CHI");
    assert!(
        chi.detail.is_none(),
        "ID metadata must not supply a missing declared role"
    );
    assert!(
        matches!(&chi.documentation, Some(Documentation::String(text)) if text.contains("role missing"))
    );
}
