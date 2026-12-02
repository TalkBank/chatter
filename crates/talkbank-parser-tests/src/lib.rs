// Unit-test modules: panic-family clippy lints relaxed by policy
// (see the workspace [lints] table for the production deny).
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
    )
)]
#![warn(missing_docs)]
//! Shared parser test harness, golden fixtures, and equivalence infrastructure.
//!
//! This crate provides the testing backbone for TalkBank's two-parser strategy.
//! Tree-sitter and the native re2c backend are peers producing the shared
//! [`talkbank_model::ChatFile`]. Tree-sitter was prototyped first; neither backend
//! owns the model or defines correctness for the other. Each must satisfy the
//! specification independently, alongside semantic agreement on supported
//! well-formed full-file input.
//!
//! It should not assume tree-sitter fragment helpers are the oracle for direct-
//! parser fragment semantics. Fragment and recovery behavior need independent
//! direct-parser-focused coverage.
//!
//! # Architecture
//!
//! The crate serves two purposes:
//!
//! 1. **Library** -- reusable helpers consumed by integration tests in this crate
//!    and by other crates in the workspace.
//! 2. **Integration tests** -- the `tests/` directory contains per-file parser
//!    equivalence tests, spec-generated tests, golden word/tier validation, and
//!    property-based tests.
//!
//! ## Test categories
//!
//! | Test file | What it checks |
//! |-----------|----------------|
//! | `roundtrip_reference_corpus` | Per-file complete validation and CHAT roundtrip on both backends, plus JSON schema and import |
//! | `generated_tests` / `generated` | Spec-generated parse + validation assertions |
//! | `golden_words_validation` | Standalone parse admission of the minimal golden words |
//! | `golden_tiers_validation` | Round-trip fidelity of golden tier corpora |
//! | `property_tests` | Proptest-based structural invariants |
//!
//! ## Parser equivalence vs spec tests
//!
//! *Spec tests* verify that each example file under `spec/rules/`,
//! `spec/notation/` and `spec/gallery/` produces what its page claims (the example harness,
//! `example_specification`, which reads the files as they are).
//!
//! *Parser equivalence tests* compare the two implementations on authored CHAT
//! under `corpus/reference/`. Those files exercise combinations of constructs
//! and whole-document behavior. Fragment tests have their own authored inputs
//! and policies. The repository supplies the test transcripts.
//!
//! # Running the tests
//!
//! ```bash
//! # All tests in this crate
//! cargo test -p talkbank-parser-tests
//!
//! # Authored reference parse admission
//! cargo test -p talkbank-parser-tests --test integration roundtrip_reference_corpus::
//!
//! # A single reference file
//! cargo test -p talkbank-parser-tests some_filename
//!
//! # Golden word round-trip
//! cargo test -p talkbank-parser-tests golden_words
//!
//! # Show output on failure
//! cargo test -p talkbank-parser-tests --no-capture
//! ```
//!
//! # Module map
//!
//! | Module | Purpose |
//! |--------|---------|
//! | [`feature_signature`] | Coarse word classification for deduplicating golden corpus |
//! | [`golden`] | Golden word and tier loaders, shared round-trip runner |
//! | [`snapshot`] | Cross-parser snapshot comparison infrastructure |
//! | [`test_error`] | Unified error type for test binaries and integration suites |
//!
//! # Fixture sources
//!
//! [`chat_corpus::ChatCorpus`] admits canonical fixture bytes and shares their
//! completed native models. Error fixtures are the authored example files
//! themselves, admitted once by [`example_claims::every_committed_example`].
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

/// Evidence-aware curated CHECK mapping report.
pub mod check_mapping_audit;

pub mod chat_corpus;
pub mod check_error_map;
pub mod construct_coverage;
pub mod content_catch_alls;
pub mod coverage_source;
pub mod error_code_demonstration;
pub mod error_code_specs;
/// The example-file specification: pages whose tables are claims.
pub mod example_claims;
pub mod fabricated_ast;
pub mod feature_signature;
pub mod from_source;
pub mod gate;
pub mod gate_discipline;
pub mod golden_word_validity;
pub mod line_ending;
/// What one CHAT text exercises: grammar pairs and diagnostic codes.
pub mod patterns;
/// The generated, source-bound grammar views used by fixture inspectors.
pub use talkbank_parser::generated_views;

pub mod repo_paths;
pub mod snapshot;
pub mod span_offset;
pub mod test_error;
pub mod test_hygiene;

pub use feature_signature::WordFeatureSignature;

pub mod golden {
    //! Golden test helpers for parser implementations.

    use std::path::{Path, PathBuf};
    use talkbank_model::ChatParser;
    use talkbank_model::ErrorCollector;
    use talkbank_model::ParseOutcome;
    use talkbank_model::model::WriteChat;
    use talkbank_parser::TreeSitterParser;

    /// One golden list this crate owns: its file's name in the crate
    /// directory and the bytes compiled in from that file.
    ///
    /// Only the `golden_list!` macro, inside this module, makes one, from a single
    /// literal, so the file a generator writes ([`Self::path`]) and the file
    /// the loaders compile in cannot be two spellings that drift. They were:
    /// `audit_golden_words` wrote to whatever directory it was run from, and
    /// a run from the repository root left tracked copies there that nothing
    /// read.
    pub struct GoldenList {
        /// The file's name, in this crate's directory.
        file_name: &'static str,
        /// The file's bytes as of this build.
        compiled: &'static str,
    }

    /// The [`GoldenList`] for `$file`, a file in this crate's directory.
    macro_rules! golden_list {
        ($file:literal) => {
            GoldenList {
                file_name: $file,
                compiled: include_str!(concat!("../", $file)),
            }
        };
    }

    impl GoldenList {
        /// Where the list lives: the file in this crate's directory that the
        /// next build compiles in. A generator writes here, wherever it is
        /// run from.
        #[must_use]
        pub fn path(&self) -> PathBuf {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(self.file_name)
        }

        /// The file's name, for messages and generated comments.
        #[must_use]
        pub const fn file_name(&self) -> &'static str {
            self.file_name
        }

        /// The entries compiled into this build.
        fn entries(&self) -> Vec<&'static str> {
            entries_in(self.compiled)
        }
    }

    /// The full golden word list that `generate_golden_words` writes and
    /// `validate_golden_words` checks.
    pub const GOLDEN_WORD_FILE: GoldenList = golden_list!("golden_words.txt");
    /// The featured word subset that `audit_golden_words` writes.
    pub const GOLDEN_WORD_FEATURED_FILE: GoldenList = golden_list!("golden_words_featured.txt");
    /// The minimal word subset that `audit_golden_words` writes.
    pub const GOLDEN_WORD_MINIMAL_FILE: GoldenList = golden_list!("golden_words_minimal.txt");
    const GOLDEN_MAIN_TIER_FILE: GoldenList = golden_list!("golden_main_tiers.txt");
    const GOLDEN_MOR_TIER_FILE: GoldenList = golden_list!("golden_mor_tiers.txt");
    const GOLDEN_GRA_TIER_FILE: GoldenList = golden_list!("golden_gra_tiers.txt");
    const GOLDEN_PHO_TIER_FILE: GoldenList = golden_list!("golden_pho_tiers.txt");
    const GOLDEN_SIN_TIER_FILE: GoldenList = golden_list!("golden_sin_tiers.txt");
    const GOLDEN_WOR_TIER_FILE: GoldenList = golden_list!("golden_wor_tiers.txt");
    const GOLDEN_COM_TIER_FILE: GoldenList = golden_list!("golden_com_tiers.txt");

    /// The entries of one golden list: every line that is not blank and not a
    /// comment.
    ///
    /// One reader for ten lists. The three-line filter had been written out
    /// ten times, once per loader, so "which lines are entries" had ten sites
    /// and could be changed at nine of them.
    ///
    /// `pub(crate)`, unlike the loaders it serves: they are called from this
    /// crate's `tests/` targets, which are separate crates, and this is not. The gate in
    /// [`crate::golden_word_validity`] would have been the eleventh; it calls
    /// this instead, which is what makes "the gate judges the same lines the
    /// loaders return" a fact rather than a coincidence.
    #[must_use]
    pub(crate) fn entries_in(list: &str) -> Vec<&str> {
        list.lines()
            .filter(|line| !is_blank_or_comment(line))
            .collect()
    }

    /// Load the canonical word list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT words. Run
    /// `cargo run -p talkbank-parser-tests --bin generate-golden-words -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    ///
    /// For expensive cross-parser equivalence tests, use `golden_words_featured()` instead.
    pub fn golden_words() -> Vec<&'static str> {
        GOLDEN_WORD_FILE.entries()
    }

    /// Load the MINIMAL word list for fast core tests (<1 second).
    ///
    /// This is the smallest possible test set, a subset of `golden_words()`:
    /// - EXACTLY ONE representative per unique feature signature that is not
    ///   plain text
    /// - one representative for each of at most three plain-text signatures
    ///
    /// Use this for:
    /// - Fast CI tests (runs in <1 second)
    /// - Core feature regression detection
    /// - TDD feedback loop
    ///
    /// For more comprehensive testing, use `golden_words_featured()`.
    /// For full corpus validation, use `golden_words()`.
    ///
    /// Regenerate with:
    /// `cargo run -p talkbank-parser-tests --bin audit_golden_words`
    pub fn golden_words_minimal() -> Vec<&'static str> {
        GOLDEN_WORD_MINIMAL_FILE.entries()
    }

    /// Load the curated featured word list for cross-parser equivalence testing.
    ///
    /// This is a subset of `golden_words.txt` with:
    /// - 1-3 representatives per unique feature signature that is not plain
    ///   text
    /// - at most 5 plain text representatives
    ///
    /// Use this for expensive cross-parser equivalence tests where testing every
    /// word would be wasteful: the plain-text words, much of the full list,
    /// exercise identical code paths.
    ///
    /// Use `golden_words_minimal()` for fast core tests.
    /// Use `golden_words()` for cheap round-trip sanity tests.
    ///
    /// Regenerate with:
    /// `cargo run -p talkbank-parser-tests --bin audit_golden_words`
    pub fn golden_words_featured() -> Vec<&'static str> {
        GOLDEN_WORD_FEATURED_FILE.entries()
    }

    /// Load the canonical main tier list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT main tiers. Run
    /// `cargo run -p talkbank-parser-tests --bin generate-golden-main-tiers -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    pub fn golden_main_tiers() -> Vec<&'static str> {
        GOLDEN_MAIN_TIER_FILE.entries()
    }

    /// Load the canonical %mor tier list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT %mor tiers. Run
    /// `cargo run -p talkbank-parser-tests --bin generate-golden-mor-tiers -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    pub fn golden_mor_tiers() -> Vec<&'static str> {
        GOLDEN_MOR_TIER_FILE.entries()
    }

    /// Load the canonical %gra tier list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT %gra tiers. Run
    /// `cargo run -p talkbank-parser-tests --bin generate-golden-gra-tiers -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    pub fn golden_gra_tiers() -> Vec<&'static str> {
        GOLDEN_GRA_TIER_FILE.entries()
    }

    /// Load the canonical %pho tier list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT %pho tiers. Run
    /// `cargo run -p talkbank-parser-tests --bin generate-golden-pho-tiers -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    pub fn golden_pho_tiers() -> Vec<&'static str> {
        GOLDEN_PHO_TIER_FILE.entries()
    }

    /// Load the canonical %sin tier list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT %sin tiers. Run
    /// `cargo run -p talkbank-parser-tests --bin generate_golden_sin_tiers -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    pub fn golden_sin_tiers() -> Vec<&'static str> {
        GOLDEN_SIN_TIER_FILE.entries()
    }

    /// Load the canonical %wor tier list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT %wor tiers. Run
    /// `cargo run -p talkbank-parser-tests --bin generate_golden_wor_tiers -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    pub fn golden_wor_tiers() -> Vec<&'static str> {
        GOLDEN_WOR_TIER_FILE.entries()
    }

    /// Load the canonical %com tier list used by golden tests.
    ///
    /// This file is generated from the reference corpus so it represents
    /// known-good CHAT %com tiers. Run
    /// `cargo run -p talkbank-parser-tests --bin generate_golden_com_tiers -- --corpus-root corpus/reference`
    /// after editing the reference corpus to regenerate the list.
    pub fn golden_com_tiers() -> Vec<&'static str> {
        GOLDEN_COM_TIER_FILE.entries()
    }

    /// Returns whether blank or comment.
    ///
    /// Private again. It was made `pub` so the golden-word GATE, which reads
    /// the list off the tree rather than from the compiled-in copy, could drop
    /// exactly the lines the loaders drop; the gate then wrote the filter out
    /// for itself, which is the eleventh copy of a three-line loop and the
    /// second spelling of "which lines are entries". [`entries_in`] is what
    /// both use now, so the predicate has one caller and needs no audience.
    fn is_blank_or_comment(line: &str) -> bool {
        for ch in line.chars() {
            if ch.is_whitespace() {
                continue;
            }
            return ch == '#';
        }
        true
    }

    /// Run the shared golden word round-trip test.
    pub fn run_word_roundtrip(parser: &TreeSitterParser) {
        let words = golden_words();
        for word in words {
            let sink = ErrorCollector::new();
            let parsed = parser.parse_word(word, 0, &sink);

            assert!(
                sink.is_empty(),
                "unexpected errors parsing `{}`: {:?}",
                word,
                sink.to_vec()
            );

            assert!(
                matches!(parsed, ParseOutcome::Parsed(_)),
                "parser rejected word `{}` despite no sink errors",
                word
            );
            let ParseOutcome::Parsed(parsed) = parsed else {
                continue;
            };

            let mut serialized = String::new();
            assert!(
                parsed.write_chat(&mut serialized).is_ok(),
                "failed to serialize word `{}`",
                word
            );
            assert_eq!(serialized, word, "word roundtrip changed representation");
        }
    }
}
