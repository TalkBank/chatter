//! CI gate: the reference corpus exercises every concrete grammar node type it
//! is supposed to, and none that it must not.
//!
//! `corpus_node_coverage` ended in `std::process::exit(1)`, and CI runs
//! `cargo test`, never `cargo run`, so that exit code had never been observed
//! by anything while `book/src/contributing/reference-corpus.md` cited the tool
//! as the coverage check.

use generators::node_coverage::{Request, run};
use generators::repo_paths::RepoRoot;

// Test concurrency tools-node-coverage-isolation-2: unique temporary corpus roots and local native
// parsers/reports.

// Test state tools-node-coverage-state-2: canonical node types/reference inputs are read-only;
// focused adapter cases own temporary copied source populations to establish actual
// discovery/evidence aggregation.

/// SURVIVES: policy. WHICH node types a curated corpus must exercise, and which
/// are excused, is a judgement with real alternatives; no type holds it. What
/// the types hold is that an exclusion's KIND decides which reverse check
/// applies, and that the verdict and its text are one value the renderer
/// shares, so `cargo run` and CI cannot disagree.
/// Guards: complete canonical reference population satisfies grammar-node coverage policy
/// Kind: contract
/// Not a type: Report retains parsed/recovered source observations, ForbiddenSyntax derives its
///   registered code, and static exclusion policy sets are const-checked as disjoint. Actual
///   independent grammar node types and source population must supply every required witness.
/// State: [tools-node-coverage-state-2]
/// Concurrency: [tools-node-coverage-isolation-2]
#[test]
fn the_reference_corpus_covers_the_grammar() -> Result<(), String> {
    let root = RepoRoot::resolve(None).map_err(|why| why.to_string())?;
    run(&Request::for_repo(&root))?
        .outcome()
        .map(|summary| println!("{summary}"))
}

/// Real unconditional violations retain their code and every contributing file.
/// Guards: each unconditional finding retains both actual source filenames and code
/// Kind: contract
/// Not a type: Report retains parsed/recovered source observations, ForbiddenSyntax derives its
///   registered code, and static exclusion policy sets are const-checked as disjoint. Native corpus
///   observation must preserve per-file evidence rather than only a category count.
/// State: [tools-node-coverage-state-2]
/// Concurrency: [tools-node-coverage-isolation-2]
#[test]
fn unconditional_findings_retain_source_evidence() -> Result<(), Box<dyn std::error::Error>> {
    let root = RepoRoot::resolve(None)?;
    for (fixture, expected) in [
        (
            "spec/rules/E747/blank-line-between-utterances.cha",
            "blank_line (E747)",
        ),
        (
            "spec/rules/E256/a-curly-apostrophe-in-a-word.cha",
            "illegal_curly_quote (E256)",
        ),
        (
            "spec/rules/E203/two-form-markers-on-one-word.cha",
            "repeated_form_marker (E203)",
        ),
    ] {
        let temporary = tempfile::tempdir()?;
        for filename in ["first.cha", "second.cha"] {
            std::fs::copy(root.join(fixture), temporary.path().join(filename))?;
        }
        let report = run(&Request {
            corpus_dir: temporary.path().to_owned(),
            node_types: root.join("grammar/src/node-types.json"),
        })?;
        assert_eq!(report.invalid_present().len(), 1, "{fixture}");
        let finding = report.invalid_present()[0].to_string();
        assert!(finding.starts_with(expected), "{finding}");
        assert!(finding.contains("first.cha"), "{finding}");
        assert!(finding.contains("second.cha"), "{finding}");
        let Err(refusal) = report.outcome() else {
            return Err("forbidden observed syntax received a clean verdict".into());
        };
        assert!(refusal.contains(&finding));
    }
    Ok(())
}

/// Guards: A catalogue containing only excluded kinds refuses a coverage run.
/// Kind: contract
/// Not a type: A nonempty required catalogue is structural after loading. The given JSON
///   can still contain a real named node while leaving nothing in the required partition.
/// State: A temporary catalogue contains only the excluded thumbnail-header kind, with one
///   clean authored transcript ready for the report.
/// Concurrency: This request owns its temporary catalogue and corpus path.
#[test]
fn an_exclusion_only_catalogue_cannot_produce_coverage() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let catalog = temp.path().join("node-types.json");
    std::fs::write(&catalog, r#"[{"type":"thumbnail_header","named":true}]"#)?;
    let root = RepoRoot::resolve(None)?;
    std::fs::copy(
        root.join("corpus/reference/core/basic-conversation.cha"),
        temp.path().join("control.cha"),
    )?;
    let Err(why) = run(&Request {
        node_types: catalog,
        corpus_dir: temp.path().to_owned(),
    }) else {
        return Err("an empty required catalogue produced a coverage report".into());
    };
    assert!(
        why.contains("no required concrete named node types"),
        "{why}"
    );
    Ok(())
}

/// Guards: Complete node presence still refuses native recovery and observed policy exclusions.
/// Kind: contract
/// Not a type: The completed census reports presence and recovery independently. One actual
///   authored root is observed in all three files, but only the clean control admits success.
///   The unsupported thumbnail independently exercises the exclusion policy.
/// State: An isolated catalogue and one corpus file observe three immutable authored inputs.
/// Concurrency: Each invocation owns the directory and replaces its file between observations.
#[test]
fn complete_node_presence_cannot_hide_recovery_or_excluded_syntax()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let request = Request {
        node_types: temp.path().join("node-types.json"),
        corpus_dir: temp.path().to_owned(),
    };
    std::fs::write(
        &request.node_types,
        r#"[{"type":"source_file","named":true}]"#,
    )?;
    let root = RepoRoot::resolve(None)?;
    let source_path = temp.path().join("sample.cha");
    std::fs::copy(
        root.join("corpus/reference/core/basic-conversation.cha"),
        &source_path,
    )?;
    run(&request)?.outcome()?;

    std::fs::copy(
        root.join("spec/rules/E244/separated-stress-with-a-missing-shortening-close.cha"),
        &source_path,
    )?;
    let report = run(&request)?;
    assert!(report.missing().is_empty());
    assert_eq!(report.files_with_errors(), 1);
    let Err(recovery) = report.outcome() else {
        return Err("native recovery received a clean verdict".into());
    };
    assert!(
        recovery.contains("Parser recovery (ERROR or MISSING nodes)"),
        "{recovery}"
    );

    std::fs::copy(
        root.join("spec/rules/E525/thumbnail-header.cha"),
        &source_path,
    )?;
    let report = run(&request)?;
    assert!(report.missing().is_empty());
    assert_eq!(report.files_with_errors(), 0);
    let Err(review) = report.outcome() else {
        return Err("a present exclusion received a clean verdict".into());
    };
    assert!(review.contains("thumbnail_header"), "{review}");
    assert!(
        review.contains("Review support and validation policy"),
        "{review}"
    );
    Ok(())
}
