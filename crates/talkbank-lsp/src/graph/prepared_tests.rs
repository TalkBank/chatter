//! A native GRA head outside the node list is refused before rendering.

use crate::backend::{LspBackendError, ParseState};
use crate::graph::{GraDependencyError, generate_dot_graph};
use crate::test_fixtures::{first_utterance, parse_chat_with_alignments};

fn source() -> &'static str {
    include_str!("../../../../corpus/reference/tiers/mor-gra.cha")
}

/// Guards: a native GRA head outside the utterance's node list is refused by name before any DOT
///   is rendered
/// Kind: boundary
/// Not a type: GraDependencies owns resolved endpoints and the renderer consumes that owner, but a
///   head number is authored text; the real parse of a source whose head is 999 must reach the
///   refusal with that head and its chunk.
/// State: One reference transcript, with one head changed, is parsed and aligned normally; no
///   imported rows exist since alignments are only ever computed.
/// Concurrency: Parser, model and DOT buffers are local. No filesystem resource is opened.
#[test]
fn native_head_outside_the_node_list_is_refused() -> Result<(), String> {
    let invalid_head = source().replacen("1|4|NSUBJ", "1|999|NSUBJ", 1);
    assert_ne!(invalid_head, source());
    let invalid_head = first_utterance(&parse_chat_with_alignments(&invalid_head))?;
    assert!(matches!(
        generate_dot_graph(&invalid_head, ParseState::Clean),
        Err(LspBackendError::Graph(
            GraDependencyError::InvalidHeadIndex {
                head: 999,
                chunk_index: 998
            }
        ))
    ));
    Ok(())
}
