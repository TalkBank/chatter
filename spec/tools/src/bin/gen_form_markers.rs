//! Generate every site that carries the CHAT form-marker inventory.
//!
//! One owner, `spec/form_markers/form_marker_registry.json`; three derived
//! sites. Run it after any registry change:
//!
//! ```bash
//! just form-markers-gen
//! ```
//!
//! The re2c output additionally requires regenerating the vendored lexer
//! (`just verify-vendored-lexer`), and a change to the model's shape or doc
//! comments requires regenerating the JSON Schema. Both are stated on every run
//! rather than left to be remembered; see `spec/form_markers/README.md` for why
//! neither can be a test in this workspace.

use anyhow::Result;
use generators::form_markers::RenderedFormMarkers;
use generators::repo_paths::RepoRoot;

fn main() -> Result<()> {
    let repo_root = RepoRoot::resolve(None)?;
    let rendered = RenderedFormMarkers::load(&repo_root)?;
    println!("form-marker registry: {} markers", rendered.marker_count());
    for report in rendered.publish()?.reports() {
        println!("{report}");
    }

    println!(
        "\nTwo follow-ups this generator cannot do for you:\n\
         \x20 1. regenerate the vendored re2c lexer: `just verify-vendored-lexer`\n\
         \x20 2. regenerate the JSON Schema if the model's shape or docs moved:\n\
         \x20    just schema-gen"
    );

    Ok(())
}
