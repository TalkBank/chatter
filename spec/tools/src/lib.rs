//! # CHAT Specification Generators
//!
//! This crate generates the committed artifacts derived from the authored
//! specification (the rule pages in `spec/rules/` and the code registry),
//! through the [`output`] formatters:
//!
//! - **The `ErrorCode` enum and `DiagnosticKind` lookup** in `talkbank-model`,
//!   from the code registry.
//! - **Error documentation** -- one Markdown page per rule directory, with its
//!   examples, and the index of every code.
//!
//! The example directories' CHAT files (`spec/rules/`, `spec/notation/`,
//! `spec/gallery/`) are not lowered into any generated copy: the example
//! harness in `talkbank-parser-tests` reads them as they are. Tree-sitter's
//! own tests are hand-maintained under `grammar/test/corpus/manual/`.
//!
//! Corpus candidate selection and live parser/model validation live in the
//! sibling `spec/runtime-tools` crate. Package-selected source generation does
//! not link Rust parser/model crates; the full workspace enables the runtime adapter.
//!
//! # Running the generators
//!
//! One command, from anywhere in the checkout:
//!
//! ```bash
//! just spec-gen      # regenerate every committed artifact derived from spec/
//! just spec-check    # report staleness, writing nothing
//! ```
//!
//! The write recipe first runs [`artifacts::BOOTSTRAP_ARTIFACTS`] without the
//! model, then rebuilds the runtime writer for [`artifacts::ARTIFACTS`] and
//! the runtime artifacts. The check covers both phases. Every destination is a constant in
//! that registry, so there is no `--output-dir` to get wrong, and the checker
//! compares without writing because each [`artifacts::Artifact`] RETURNS its
//! files rather than emitting them.
//!
//! # Module map
//!
//! | Module | Purpose |
//! |--------|---------|
//! | [`spec`] | Loader and types for rule pages |
//! | [`output`] | Formatters that turn parsed specs into generated artifacts |
//!
//! ## Binary entry points
//!
//! `just --list` names them, each with the question it answers.
//! `spec/docs/ERROR_SPEC_FORMAT.md` holds the taxonomy, which is the part
//! that is not derivable from `ls src/bin`.

// A dangling rustdoc link is a doc naming an API that does not exist, which is
// the cheapest possible form of the rot this crate exists to prevent. Phase 1b
// shipped two of them within one commit: a link to a module the same commit
// deleted, and one to a method that never existed. Denied rather than warned,
// so deleting a symbol breaks the build instead of rotting a reference.
#![deny(rustdoc::broken_intra_doc_links)]

pub mod artifacts;
pub mod form_markers;
pub mod node_coverage;
pub mod output;
pub mod owned_output;
pub mod repo_paths;
pub mod rust_source;
pub mod spec;

/// Registry fixtures for in-memory consumers of the actual loader.
#[cfg(test)]
pub(crate) mod test_registry {
    use std::fmt::Write as _;

    use anyhow::Result;
    use talkbank_spec_vocabulary::registry::CodeRegistry;
    use talkbank_spec_vocabulary::rule_profile::RuleProfile;
    use talkbank_spec_vocabulary::{SpecErrorCode, Status};

    struct RegistrySource(String);

    impl RegistrySource {
        fn from_codes(codes: &[(&str, Status)]) -> Result<Self> {
            let mut text = String::new();
            for (raw, status) in codes {
                // Each admitted code can also serve as its exact Rust variant spelling.
                let code: SpecErrorCode = raw.parse()?;
                writeln!(
                    text,
                    "[[code]]\ncode = '{code}'\nvariant = '{code}'\n\
                     summary = 'A test code.'\nkind = 'Invalidity'\n\
                     status = '{}'\nrules = '{}'",
                    status.as_str(),
                    RuleProfile::Default.as_str(),
                )?;
            }
            Ok(Self(text))
        }
    }

    pub(crate) fn declaring(codes: &[(&str, Status)]) -> Result<CodeRegistry> {
        let source = RegistrySource::from_codes(codes)?;
        Ok(CodeRegistry::parse(&source.0)?)
    }
}
