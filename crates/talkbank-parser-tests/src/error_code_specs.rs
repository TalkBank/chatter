//! Every declared error code has a rule page, `spec/rules/<CODE>/README.md`,
//! with its examples.
//!
//! Why gates live in library modules rather than a binary's `main`: see
//! [`crate::gate`]. This one's own history is that it was
//! `error_coverage::test_error_code_spec_coverage`, the most deceptive member
//! of that family, because it genuinely RAN in CI and appeared in the passing
//! list while computing `missing_specs`, printing them, and asserting nothing.

use std::collections::BTreeSet;

use talkbank_model::ErrorCode;

use crate::gate::{Gate, Outcome, ProbeSuite, ReadTree, Tier, UnprovenRule, listing};

/// The declared-code to rule-page correspondence.
pub struct ErrorCodeSpecGate;

/// Where the rule pages are, one directory per code.
const RULES: &str = crate::example_claims::Area::Rules.root();

/// Rules of this gate no plant can reach.
///
/// See [`crate::gate::UnprovenRule`]. The first is the one that matters: the
/// gate's own rule has two sides, and only one of them is on the filesystem.
const UNPROVEN: &[UnprovenRule] = &[
    UnprovenRule::new(
        "the DECLARED side of the coverage rule",
        "`ErrorCode::iter()` is compiled in from `generated_error_code.rs`, so \
         no tree edit adds or removes a declared code without a rebuild. Every \
         plant can only take a PAGE away. The same set-difference branch is \
         exercised, but the scenario the gate exists for (a code added to the \
         registry, `just spec-gen` run, the rule page forgotten) is not \
         reproducible by planting.",
    ),
    UnprovenRule::new(
        "an EMPTY declared set",
        "`missing.is_empty()` returns clean whenever `declared` is empty, \
         printing `0 declared error code(s) all have rule pages`. Only a defect in \
         the derive macro could produce it and no tree plant can. The summary \
         would at least SAY zero, which is why this is a note rather than a \
         change.",
    ),
    UnprovenRule::new(
        "everything about spec CONTENT",
        "The gate asks only whether each code's rule page EXISTS and never \
         reads it, so a one-line stub satisfies it. Examples and claims are \
         the example harness's, and whether a claim makes the code fire is \
         the demonstration gate's. No probe can make it fail on that, \
         because it is not a rule here.",
    ),
];

impl Gate for ErrorCodeSpecGate {
    fn name(&self) -> &'static str {
        "error codes have spec files"
    }

    fn check(&self, tree: ReadTree) -> Outcome {
        // ABSENT and BROKEN are different facts. A filtered clone that omits
        // `spec/` cannot answer the coverage question at all, and reporting
        // that as a corpus defect sends somebody hunting for a page they
        // never had. From the pre-push tier upward it is fatal either way.
        if !tree.dir_exists(RULES) {
            return Outcome::unavailable(
                format!("{RULES} is not in this checkout; a sparse or filtered clone omits it"),
                Tier::PrePush,
            );
        }

        // `ErrorCode::iter()` IS the declaration: the derive macro generates
        // it from `spec/codes/error-codes.toml`, so this asks one question:
        // is every registered code DOCUMENTED by its rule page? A rule
        // directory named for no registered code is the demonstration gate's
        // refusal, which reads every page.
        let declared: BTreeSet<ErrorCode> = ErrorCode::iter().copied().collect();
        // The codes whose page exists, by the one statement of what an
        // example page is (`example_claims::page_location`). A page under
        // `spec/rules/` anywhere but directly in its code's directory is
        // refused there, not silently left uncounted.
        let files = match tree.files_under(RULES) {
            Ok(files) => files,
            Err(err) => return Outcome::failed(format!("FAIL: cannot enumerate {RULES}: {err}")),
        };
        let mut paged = BTreeSet::new();
        for file in &files {
            match crate::example_claims::page_location(file.as_str()) {
                None => {}
                Some(Err(why)) => return Outcome::failed(format!("FAIL: {why}")),
                Some(Ok(page)) => match page.location {
                    crate::example_claims::PageLocation::Rule(code) => {
                        paged.insert(code);
                    }
                    crate::example_claims::PageLocation::Notation
                    | crate::example_claims::PageLocation::Gallery => {}
                },
            }
        }
        let missing: Vec<&str> = declared
            .difference(&paged)
            .map(|code| code.as_str())
            .collect();

        // NO exemption list, deliberately. There was one, with eleven entries,
        // and every single one was dead. If an exemption is ever genuinely
        // needed, it needs a stated reason and a check in both directions so
        // a dead entry fails.
        if missing.is_empty() {
            return tree.clean(format!(
                "{} declared error code(s) all have rule pages",
                declared.len()
            ));
        }

        Outcome::failed(listing(
            &format!(
                "FAIL: {} registered error code(s) have no rule page under {RULES}.\n\
                 Write `{RULES}/<CODE>/README.md` with its examples:",
                missing.len(),
            ),
            missing,
        ))
    }

    /// One probe per rule the gate can reach: the coverage difference, a
    /// failed enumeration, and the precondition that tells an absent tree
    /// from a broken one.
    fn probes(&self) -> ProbeSuite {
        ProbeSuite::must_fail(
            "a registered code whose rule page is deleted",
            "registered error code(s) have no rule page under",
            |edit| {
                edit.remove_file("spec/rules/E002/README.md");
                Ok(())
            },
        )
        .refusing(
            "a rule page moved below its code's directory",
            "is not directly in a directory named for a registered code",
            |edit| {
                // A page one level too deep is a notation-style directory,
                // not the code's page, so it must not count as coverage.
                let text = edit.read("spec/rules/E002/README.md")?;
                edit.remove_file("spec/rules/E002/README.md");
                edit.write("spec/rules/E002/moved/README.md", text);
                Ok(())
            },
        )
        .refusing(
            "the rule pages cannot be ENUMERATED",
            "cannot enumerate spec/rules",
            |edit| {
                edit.fail_walk_under(RULES);
                Ok(())
            },
        )
        .declining(
            "the rule pages are not in this checkout at all",
            "spec/rules is not in this checkout",
            Tier::PrePush,
            |edit| {
                edit.remove_dir(RULES);
                Ok(())
            },
        )
    }

    fn unproven_rules(&self) -> &'static [UnprovenRule] {
        UNPROVEN
    }
}
