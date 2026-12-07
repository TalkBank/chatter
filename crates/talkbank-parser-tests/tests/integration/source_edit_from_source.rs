//! Byte custody during a repair of an authored transcript.

use talkbank_model::model::CommentContent;
use talkbank_model::{ErrorFreeChatFile, Header, Line};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_transform::source_edit::SourceBoundEdit;

/// Guards: a repair replaces a comment with UTF-8 text, removes an utterance,
///   and copies all other bytes from the admitted reference transcript.
/// Kind: transcript
/// Not a type: admission binds the original lines to byte ranges and carries
///   their owner through editing. The actual source determines which bytes
///   belong to the removed utterance and which bytes survive on either side.
/// State: the immutable reference fixture and its shared Tree-sitter parse.
/// Concurrency: the fixture owns one OnceLock; each edit owns its own model.
#[test]
fn untouched_lines_are_copied_and_changes_rendered() -> Result<(), Box<dyn std::error::Error>> {
    let corpus = ChatCorpus::reference()?;
    let fixture =
        corpus.fixture(&workspace_root().join("corpus/reference/core/basic-conversation.cha"))?;
    let parser = TreeSitterParser::new()?;
    let parsed = fixture
        .parsed_tree_sitter(&parser)
        .map_err(|error| error.to_string())?;
    let mut edit =
        SourceBoundEdit::open(fixture.source(), fixture, ErrorFreeChatFile::clone(parsed))?
            .begin_edit();
    let lines = edit.model_mut().document_mut().lines_mut();
    let comment = lines
        .as_mut_slice()
        .iter_mut()
        .find_map(|line| match line {
            Line::Header(header) if matches!(header.header(), Header::Comment { .. }) => {
                Some(header)
            }
            Line::Header(_) | Line::Utterance(_) | Line::Unreadable(_) | Line::Record(_) => None,
        })
        .ok_or("reference needs a comment")?;
    *comment.header_mut() = Header::Comment {
        content: CommentContent::try_from_text("Revisé le commentaire")?,
    };
    let first = lines
        .iter()
        .position(|line| matches!(line, Line::Utterance(_)))
        .ok_or("reference needs an utterance")?;
    lines.remove(first);
    let edited = edit
        .finish()
        .map_err(|error| format!("edit refused: {error:?}"))?;
    let expected = fixture
        .source()
        .replacen(
            "@Comment:\tMinimal valid CHAT file with two speakers\n",
            "@Comment:\tRevisé le commentaire\n",
            1,
        )
        .replacen("*CHI:\tI want some cookies .\n", "", 1);
    assert_eq!(edited.text(), expected);
    Ok(())
}
