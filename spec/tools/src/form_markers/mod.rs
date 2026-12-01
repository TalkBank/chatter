//! The CHAT special-form-marker registry, and the three artifacts derived from
//! it.
//!
//! # What this replaced
//!
//! The set of markers (`@b`, `@k`, `@z:label`, ...) was spelled out by hand in
//! sixteen places across this repository: five in the model's `form.rs` alone
//! (the enum, its parse, its inverse, and two lists in its documentation), five
//! in the re2c lexer (one of them a dead definition nothing referenced, and
//! four live rules), a comment in `grammar.js`, a literal in the parser's E203
//! diagnostic, two tables in the book, a list in the E202 spec, and a doc
//! comment on a regression test.
//!
//! They drifted, as copies do, and always silently. The `grammar.js` comment
//! and the enum disagreed for two years. Two copies had drifted again within an
//! hour of a session that corrected the others: the book's short list glossed
//! `@si` as "signed word" (that is `@sl`; `@si` is singing), and a test's doc
//! comment still advertised `@a` one commit after `@a` was retired.
//!
//! # The shape of the cure
//!
//! One owner, [`registry`], and renderers, [`render`], that produce each site
//! from it. The publication command and currency gate consume the same
//! rendered set.

use std::collections::HashSet;
use std::path::PathBuf;

use anyhow::{Context, Result, ensure};

use crate::artifacts::{GeneratedFiles, Ownership};
use crate::owned_output::PublicationPlan;
use crate::repo_paths::RepoRoot;

pub mod registry;
pub mod render;

/// All form-marker outputs rendered from one checkout's admitted registry.
pub struct RenderedFormMarkers<'repo> {
    root: &'repo RepoRoot,
    marker_count: usize,
    files: GeneratedFiles,
}

impl<'repo> RenderedFormMarkers<'repo> {
    /// Render the complete set before admitting any destination for writing.
    pub fn load(root: &'repo RepoRoot) -> Result<Self> {
        let registry = registry::FormMarkerRegistry::load(root.as_path()).with_context(|| {
            format!(
                "loading the form-marker registry under {}",
                root.as_path().display()
            )
        })?;
        let mut files = GeneratedFiles::new();
        for site in render::OUTPUTS {
            let rendered =
                (site.render)(&registry).with_context(|| format!("rendering {}", site.what))?;
            ensure!(
                files.insert(site.path.into(), rendered).is_none(),
                "duplicate form-marker output {}",
                site.path
            );
        }
        Ok(Self {
            root,
            marker_count: registry.markers().len(),
            files,
        })
    }

    /// Number of markers in the registry that produced these outputs.
    pub fn marker_count(&self) -> usize {
        self.marker_count
    }

    /// Observe all named destinations and atomically install changed files.
    pub fn publish(self) -> Result<PublishedFormMarkers<'repo>> {
        let plan =
            PublicationPlan::prepare(self.root.as_path(), Ownership::NamedFiles, &self.files)
                .context("preparing form-marker outputs")?;
        let mut written = HashSet::new();
        plan.publish(|path| {
            written.insert(path);
        })?
        .retire()?;
        Ok(PublishedFormMarkers {
            root: self.root,
            written,
        })
    }
}

/// A completed publication with the paths actually installed by this run.
pub struct PublishedFormMarkers<'repo> {
    root: &'repo RepoRoot,
    written: HashSet<PathBuf>,
}

impl PublishedFormMarkers<'_> {
    /// Report each site in registry order, including unchanged outputs.
    pub fn reports(&self) -> impl Iterator<Item = String> + '_ {
        render::OUTPUTS.iter().map(|site| {
            let status = if self.written.contains(&self.root.join(site.path)) {
                "written:  "
            } else {
                "unchanged:"
            };
            format!("  {status} {} ({})", site.path, site.what)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RenderedFormMarkers;
    use super::registry::FormMarkerRegistry;
    use super::registry::RegistryError;
    use crate::repo_paths::RepoRoot;
    use anyhow::{Context, Result};
    use std::path::Path;

    /// Guards: Every committed form-marker artifact equals the bytes admitted for publication.
    /// Kind: contract
    /// Not a type: RenderedFormMarkers binds all three paths to the renderers and source registry.
    ///   The actual committed bytes can drift independently of that complete rendered set.
    /// State: Reads the checked-in source and three outputs. The Rust renderer uses rustfmt.
    /// Concurrency: The test borrows the checkout read-only and owns its rendered bytes.
    #[test]
    fn generated_form_marker_sites_are_current() -> Result<()> {
        let root = RepoRoot::resolve(None)?;
        let outputs = RenderedFormMarkers::load(&root)?;
        for (relative, rendered) in outputs.files {
            let full = root.join(&relative);
            let committed = std::fs::read_to_string(&full)
                .with_context(|| format!("reading {}", full.display()))?;
            assert_eq!(
                committed,
                rendered,
                "{} is stale. Regenerate with `just form-markers-gen`, and if that \
                 changes the model's shape or doc comments, regenerate the JSON Schema in the \
                 same commit.",
                relative.display()
            );
        }
        Ok(())
    }

    // Test concurrency tools-form-markers-isolation: local registries/reports and immutable input
    // files; generator checks do not publish output.

    // Test state tools-form-markers-state: registry/currency contracts read actual immutable
    // registry/artifacts; symbol currency invokes real read-only Node checks. Refusal rows use in-
    // memory JSON/report text.

    /// The committed registry parses, and holds the markers the corpus
    /// authority sanctions in `depfile.cut`.
    ///
    /// This is a POLICY test, not an invariant one: it says which markers CHAT
    /// has, which no type can decide. It is the one assertion here that a
    /// reader of a future diff should stop and think about.
    /// Guards: current registry matches the adjudicated marker vocabulary
    /// Kind: policy
    /// Not a type: A unique registry can still admit the wrong vocabulary. The actual authored
    ///   codes must match the corpus authority's current policy.
    /// State: [tools-form-markers-state]
    /// Concurrency: [tools-form-markers-isolation]
    #[test]
    fn committed_registry_matches_the_sanctioned_set() -> Result<()> {
        let root = RepoRoot::resolve(None)?;
        let registry = FormMarkerRegistry::load(root.as_path())?;
        let markers: Vec<&str> = registry
            .markers()
            .iter()
            .map(|row| row.marker.as_str())
            .collect();
        assert_eq!(
            markers,
            [
                "b", "c", "d", "f", "fp", "g", "i", "k", "l", "ls", "n", "o", "p", "q", "sas",
                "si", "sl", "t", "u", "wp", "x", "z",
            ],
            "the marker set must match the main-line `*@...` entries in \
             clan-info/lib/depfile.cut. `@a`, `@e` and `@lp` were retired by the corpus \
             authority in 2024 and must not come back; `@s` is the language suffix, which is a \
             separate construct."
        );
        Ok(())
    }

    /// Two rows cannot claim the same marker. This one survives typing: no
    /// type can see its neighbours.
    /// Guards: duplicate b marker cannot enter the registry
    /// Kind: boundary
    /// Not a type: An admitted registry gives each marker one owner. Raw JSON can repeat the
    ///   same marker under distinct Rust variants.
    /// State: [tools-form-markers-state]
    /// Concurrency: [tools-form-markers-isolation]
    #[test]
    fn duplicate_markers_are_refused() -> Result<()> {
        let json = r#"{
            "version": 1,
            "description": "seeded",
            "authorities": {},
            "markers": [
                {"marker": "b", "variant": "B", "gloss": "Babbling",
                 "manual_anchor": "Babbling_Marker", "example_stem": "abame",
                 "example_note": null, "label": "forbidden"},
                {"marker": "b", "variant": "Bee", "gloss": "Something else",
                 "manual_anchor": "Other_Marker", "example_stem": "buzz",
                 "example_note": null, "label": "forbidden"}
            ]
        }"#;
        let Err(error) = FormMarkerRegistry::from_json(json) else {
            anyhow::bail!("registry admitted a duplicate marker");
        };
        assert!(
            matches!(
                error,
                RegistryError::Duplicate {
                    field: "marker",
                    ref value,
                } if value == "b"
            ),
            "expected a duplicate-marker error, got: {error}"
        );
        Ok(())
    }

    /// The newtypes' `TryFrom` must actually run during deserialization.
    ///
    /// Kept because `#[serde(try_from = "String")]` is an attribute that can be
    /// dropped without any compile error: the field would still be a
    /// `MarkerCode`, and every invariant it advertises would silently stop
    /// being checked. This tests the WIRING, not the predicate.
    /// Guards: @B cannot bypass marker grammar through JSON
    /// Kind: wire
    /// Not a type: MarkerCode owns the lowercase grammar once admitted. External JSON can
    ///   still supply `@B`, so decoding must route the field through the checked constructor.
    /// State: [tools-form-markers-state]
    /// Concurrency: [tools-form-markers-isolation]
    #[test]
    fn marker_code_invariant_is_enforced_through_serde() -> Result<()> {
        let json = r#"{
            "version": 1,
            "description": "seeded",
            "authorities": {},
            "markers": [
                {"marker": "@B", "variant": "B", "gloss": "Babbling",
                 "manual_anchor": "Babbling_Marker", "example_stem": "abame",
                 "example_note": null, "label": "forbidden"}
            ]
        }"#;
        let Err(error) = FormMarkerRegistry::from_json(json) else {
            anyhow::bail!("registry admitted a marker outside its lexical grammar");
        };
        assert!(
            error.to_string().contains("@B"),
            "the error should quote the offending code, got: {error}"
        );
        Ok(())
    }

    /// Guards: A Rust keyword or an unknown nested label field cannot enter form-marker rendering.
    /// Kind: wire
    /// Not a type: VariantName and LabelPolicy carry the renderable shape after admission.
    ///   The JSON reader still has to route arbitrary external bytes through those boundaries.
    /// State: Each raw row is loaded from an in-memory registry with its own source.
    /// Concurrency: The bad rows share no mutable state.
    #[test]
    fn unrenderable_form_marker_rows_are_refused() -> Result<()> {
        use serde_json::json;

        let mut admitted = Vec::new();
        for (variant, label, expected) in [
            ("Self", json!("forbidden"), "variant name"),
            (
                "B",
                json!({"required": {"example_label": "tag", "old_label": "retired"}}),
                "old_label",
            ),
        ] {
            let source = json!({
                "version": 1,
                "description": "fixture",
                "authorities": {},
                "markers": [{
                    "marker": "b",
                    "variant": variant,
                    "gloss": "Babbling",
                    "example_stem": "abame",
                    "label": label
                }]
            });
            match FormMarkerRegistry::from_json(&source.to_string()) {
                Ok(_) => admitted.push(expected),
                Err(RegistryError::Parse { source }) => {
                    assert!(source.to_string().contains(expected), "{source}");
                }
                Err(error) => anyhow::bail!("unexpected registry refusal: {error}"),
            }
        }
        anyhow::ensure!(admitted.is_empty(), "registry admitted {admitted:?}");
        Ok(())
    }

    /// Guards: Every discovered Node generator checks current artifacts and names an output.
    /// Kind: contract
    /// Not a type: Discovery happens in the actual checkout. A successful subprocess must
    ///   attest to an artifact in its own report, and the committed bytes can drift.
    /// State: Runs the repository's Node generators with their real inputs in read-only check
    ///   mode. Rust outputs are checked through the generator's actual rustfmt invocation.
    /// Concurrency: Each command owns its output and only reads from the checkout.
    #[test]
    fn generated_symbol_sets_are_current() -> Result<()> {
        let root = RepoRoot::resolve(None)?;
        let symbols_dir = root.join("spec").join("symbols");
        let mut scripts = Vec::new();
        for entry in std::fs::read_dir(&symbols_dir)? {
            let entry = entry?;
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if name.starts_with("generate_") && name.ends_with(".js") {
                let path = entry.path();
                anyhow::ensure!(
                    entry.file_type()?.is_file(),
                    "generator is not a file: {}",
                    path.display()
                );
                scripts.push(path);
            }
        }
        scripts.sort();
        let Some((first, rest)) = scripts.split_first() else {
            anyhow::bail!("no symbol generators found in {}", symbols_dir.display());
        };

        for script in std::iter::once(first).chain(rest) {
            let output = std::process::Command::new("node")
                .arg(script)
                .arg("--check")
                .output()
                .with_context(|| format!("running node for {}", script.display()))?;
            anyhow::ensure!(
                output.status.success(),
                "symbol generator {} failed check mode: {}",
                script.display(),
                String::from_utf8_lossy(&output.stderr),
            );
            check_symbol_report(script, &String::from_utf8(output.stdout)?)?;
        }
        Ok(())
    }

    /// The report is admitted while the producing command is still its sole owner.
    fn check_symbol_report(generator: &Path, report: &str) -> Result<()> {
        let named = report
            .lines()
            .filter_map(|line| line.strip_prefix("current: "))
            .any(|path| !path.trim().is_empty());
        anyhow::ensure!(
            named,
            "{} reported no checked artifact",
            generator.display()
        );
        Ok(())
    }

    /// Guards: Raw stdout cannot establish currency with an unnamed artifact.
    /// Kind: wire
    /// Not a type: Each invocation checks its own report. External output can still omit
    ///   the current line or give it an empty artifact name.
    /// State: Raw report strings in memory.
    /// Concurrency: Each case owns its observation.
    #[test]
    fn symbol_reports_reject_unnamed_artifacts() -> Result<()> {
        let generator = Path::new("generate_empty.js");
        for report in ["", "finished successfully\n", "current:\n", "current: \t\n"] {
            let Err(error) = check_symbol_report(generator, report) else {
                anyhow::bail!("generator without an artifact was admitted: {report:?}");
            };
            assert!(error.to_string().contains("generate_empty.js"), "{error}");
        }
        Ok(())
    }

    /// An unknown field is a rename that missed a site, so it fails rather than
    /// being ignored.
    ///
    /// This is how the `example_meaning` to `example_note` rename was caught
    /// while this registry was being built: without it, a renamed field reads
    /// as an absent one and every site silently loses the text.
    /// Guards: stale example_meaning key fails strict registry decoding
    /// Kind: wire
    /// Not a type: The admitted row contains the current example-note field. External JSON can
    ///   still supply the retired key, which must cause decoding to fail rather than drop text.
    /// State: [tools-form-markers-state]
    /// Concurrency: [tools-form-markers-isolation]
    #[test]
    fn unknown_fields_are_refused() -> Result<()> {
        let json = r#"{
            "version": 1,
            "description": "seeded",
            "authorities": {},
            "markers": [
                {"marker": "b", "variant": "B", "gloss": "Babbling",
                 "manual_anchor": "Babbling_Marker", "example_stem": "abame",
                 "example_note": null, "label": "forbidden",
                 "example_meaning": "stale name"}
            ]
        }"#;
        let Err(RegistryError::Parse { source }) = FormMarkerRegistry::from_json(json) else {
            anyhow::bail!("marker row did not fail strict decoding");
        };
        assert!(source.to_string().contains("example_meaning"), "{source}");
        Ok(())
    }
}
