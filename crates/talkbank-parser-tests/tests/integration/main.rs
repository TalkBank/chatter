//! Single integration-test binary for this crate.
//!
//! Every module here was previously its own `tests/*.rs`, and so its own
//! executable. Cargo links and launches each test target separately, so
//! that shape made both link time and process-launch cost scale with the
//! NUMBER OF TEST FILES rather than with the amount of testing. One binary
//! per crate keeps `cargo test` cheap no matter how it is invoked, with no
//! flags to remember and no way to accidentally launch a hundred programs.
//!
//! Add a test file by dropping it in this directory and declaring it below.

// Test assertions deliberately panic on violated expectations; production
// crates retain the workspace panic-family denial.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable
)]

// Test state committed-source-bytes: committed reference CHAT or authored specs supply the
// immutable source bytes. Parsers, typed edits and findings are owned by the individual test.

/// The cache identity of the default validation configuration: what the
/// test caches below report, since every run they are bound to validates
/// under the default rules and parser. A test that changed either would be
/// refused where its run is bound, not served these caches' verdicts.
fn default_run_identity() -> &'static talkbank_cache::CacheIdentity {
    static IDENTITY: std::sync::LazyLock<talkbank_cache::CacheIdentity> =
        std::sync::LazyLock::new(|| {
            talkbank_transform::ValidationConfig::default().cache_identity()
        });
    &IDENTITY
}

mod alignment_location_from_source;
mod alignment_units_from_source;
mod async_corpus;
mod bracketed_contents_from_source;
mod ca_symbols_from_registry;
mod ca_word_marks_from_source;
#[path = "../../../talkbank-cache/tests/integration/shim.rs"]
mod cache_shim;
mod chat_corpus;
mod check_mapping_audit;
mod check_validity_parity;
mod closed_newtype_consumer_view;
mod config_path_check_parity;
mod content_structure_public_view;
mod coverage_source;
mod cross_utterance_from_source;
mod declared_speakers;
mod dependent_content_range_corpus;
mod dependent_tier_recovery_codes_from_source;
mod empty_dependent_tier_from_source;
mod error_node_coverage;
mod example_specification;
mod examples_against_check;
mod file_alignment_from_source;
mod fragment_backend_agreement;
mod fragment_corpus;
mod fragment_tier_api;
mod gates;
mod gem_headers_from_source;
mod generated;
mod generated_views_conformance;
mod generated_views_current;
mod golden_tiers_validation;
mod golden_words_validation;
mod gra_alignment_from_source;
mod gra_structure_from_source;
mod header_body_recovery_from_source;
mod header_metadata_corpus;
mod header_values_from_source;
mod headers_only_validation;
mod incremental_corpus;
mod item_mutation_differential;
mod language_declaration_wire;
mod main_tier_methods_from_source;
mod mark_and_ending_matrix;
mod mor_tier_from_source;
mod offset_tests;
mod overlap_regions_from_source;
mod overlap_relation_from_source;
mod parse_chat_file_terminates;
mod parse_error_corpus;
mod phon_rc3_conformance;
mod pre_begin_headers_from_source;
mod property_tests;
mod public_error_types;
mod retrace_diagnostics_from_source;
mod roundtrip_reference_corpus;
mod scoped_markers_from_source;
mod semantic_diff_from_source;
mod sin_alignment_from_source;
mod source_capture;
mod strict_parse_admission;
mod temporal_from_source;
mod terminator_presence_from_source;
mod text_tier_missing_content;
mod tier_health_agreement;
mod trailing_separator_from_source;
mod transform_corpus;
mod two_parsers;
mod unknown_annotation_hosts;
mod utterance_balance_from_source;
mod utterance_containment;
mod utterance_metadata_from_source;
mod validation_error_corpus;
mod walk_from_source;
mod wor_terminator_alignment;
mod wor_timing_from_source;
mod word_language_from_source;
mod word_parts_from_source;
mod word_structure_from_source;
mod word_validation_from_source;
