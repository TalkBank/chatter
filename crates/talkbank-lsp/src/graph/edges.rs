//! DOT emitters consume graph endpoints resolved during preparation.

use super::nodes::GraphNodes;
use talkbank_model::alignment::GraDependency;

/// Add invisible ordering edges without a trailing-index branch.
pub(super) fn append_ordering_edges(dot: &mut String, nodes: &GraphNodes<'_, '_>) {
    for ((current, _), (next, _)) in nodes.iter().zip(nodes.iter().skip(1)) {
        dot.push_str(&format!("  {} -> {} [style=invis];\n", current, next));
    }
    dot.push('\n');
}

/// Every endpoint already belongs to the prepared graph's node list.
pub(super) fn append_dependency_edges(dot: &mut String, edges: &[GraDependency<'_>]) {
    for edge in edges {
        let color = relation_color(edge.relation());
        dot.push_str(&format!(
            "  {} -> {} [label=\"{}\", color=\"{}\", fontcolor=\"{}\", constraint=false];\n",
            edge.source(),
            edge.target(),
            edge.relation(),
            color,
            color
        ));
    }
}

/// Pick a stable color for a `%gra` relation label.
fn relation_color(relation: &str) -> &'static str {
    match relation {
        "SUBJ" => "#4a90e2",
        "OBJ" | "OBJ2" => "#e24a4a",
        "ROOT" => "#50c878",
        "JCT" => "#f5a623",
        "MOD" => "#9b59b6",
        "DET" => "#3498db",
        "QUANT" => "#16a085",
        "AUX" => "#e67e22",
        "COMP" => "#c0392b",
        "COORD" => "#27ae60",
        _ => "#95a5a6",
    }
}
