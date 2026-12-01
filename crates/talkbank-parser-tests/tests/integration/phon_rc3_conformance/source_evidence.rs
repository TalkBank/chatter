//! Shared source findings never carry the first companion's diagnostic context.

use super::Rule::{AlignmentGroupPause, AlignmentSources, IntervalGroupPause, SylGroupPause};
use super::*;

#[derive(Clone, Copy)]
enum SharedSourceCase {
    Admitted,
    GroupPause,
    MissingModel,
}

const CASES: &[(&str, SharedSourceCase)] = &[
    (
        "rules/E772/all-companions-share-the-same-admitted-sources.cha",
        SharedSourceCase::Admitted,
    ),
    (
        "rules/E772/shared-group-failure-retains-each-companion-rule.cha",
        SharedSourceCase::GroupPause,
    ),
    (
        "rules/E772/cached-group-failure-cannot-outrank-a-missing-model-source.cha",
        SharedSourceCase::MissingModel,
    ),
];

/// Guards: shared source facts retain each companion rule context and presence priority
/// Kind: contract
/// Not a type: ObservedFile now owns an immutable ModelReview through ReviewedFile, lends its
///   completed diagnostics directly, and only consuming into_uncomputed withdraws computations
///   before raw mutation. Actual companion dependencies must reuse source facts without reusing
///   another companion's diagnostic identity.
/// State: Read-only authored shared-source specification and local paired native reviews retain all
///   source/companion observations.
/// Concurrency: Immutable source inputs, independent backend parsers and review owners.
#[test]
fn shared_source_facts_preserve_each_companions_admission() -> Result<(), TestError> {
    let backends = Backends::new()?;
    for &(example, expectation) in CASES {
        let source = repo_paths::spec_example(example);
        let observations = backends.observe(&source, TranscriptName::Anonymous);
        for (backend, observed) in observations.each() {
            let phon = observed
                .validation_diagnostics()
                .iter()
                .filter(|diagnostic| PHON_TIER_FINDINGS.contains(&diagnostic.code))
                .collect::<Vec<_>>();
            let groups = phon
                .iter()
                .filter(|diagnostic| diagnostic.code == ErrorCode::PhonGroupPause)
                .collect::<Vec<_>>();
            let expected: &[(&str, Rule)] = match expectation {
                SharedSourceCase::Admitted => {
                    assert!(
                        observed.diagnostics().next().is_none(),
                        "{backend} {example}: {:?}",
                        observed.codes()
                    );
                    &[]
                }
                SharedSourceCase::GroupPause => {
                    assert_eq!(phon.len(), 3, "{backend} {example}: {phon:?}");
                    &[
                        ("%phosyl", SylGroupPause),
                        ("%phoaln", AlignmentGroupPause),
                        ("%phoint", IntervalGroupPause),
                    ]
                }
                SharedSourceCase::MissingModel => {
                    assert_eq!(phon.len(), 3, "{backend} {example}: {phon:?}");
                    assert!(
                        phon.iter().any(|diagnostic| diagnostic.code
                            == ErrorCode::PhonSourceMissing
                            && diagnostic.message.contains("%phoaln requires %mod")
                            && diagnostic
                                .message
                                .contains(&AlignmentSources.citation().to_string())),
                        "{backend} {example}: {phon:?}"
                    );
                    &[("%phosyl", SylGroupPause), ("%phoint", IntervalGroupPause)]
                }
            };
            assert_eq!(
                groups.len(),
                expected.len(),
                "{backend} {example}: {groups:?}"
            );
            for &(companion, rule) in expected {
                let marker = rule.citation().to_string();
                assert!(
                    groups.iter().any(|diagnostic| diagnostic
                        .message
                        .starts_with(&format!("{companion} cannot use %pho word 1:"))
                        && diagnostic.message.contains(&marker)),
                    "{backend} {example}: {groups:?}"
                );
            }
        }
    }
    Ok(())
}
