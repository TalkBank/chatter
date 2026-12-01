//! The cache-compatibility version folded into every cache row.
//!
//! # The seam this guards
//!
//! A cached pass/fail verdict is only reusable if the *validation rules* that
//! produced it are still in force. The cache's `version` column historically
//! held only the `talkbank-cache` crate's package version, which does NOT
//! change when validation rules change (rules live in `talkbank-model`). That
//! let stale "Valid" verdicts outlive the addition of a rule like E370, so
//! `chatter validate` returned a wrong "Valid" while a fresh validation
//! rejected the file.
//!
//! [`RulesVersion`] is the typed value stored in the `version` column. The
//! [`RulesVersion::current`] constructor combines the crate package version
//! with [`talkbank_model::validation_rules_fingerprint`], so any rule-set
//! change yields a different `RulesVersion`, which makes prior rows a cache
//! MISS (they remain on disk for selective re-testing under their old version,
//! but are never served to a query carrying the new version).
//!
//! `validation_rules_fingerprint` does NOT merely enumerate which error
//! codes exist: it also folds in a build-time hash of `talkbank-model`'s
//! entire `src/` tree, so a change to what a rule DOES (a predicate that
//! tightens or loosens, with no code added or removed) also produces a
//! different `RulesVersion`. That whole-tree hash deliberately
//! over-invalidates rather than trying to isolate exactly which files are
//! "validation-relevant"; see `talkbank-model`'s
//! `errors::codes::rules_fingerprint` module for why. The accepted tradeoff:
//! an occasional spurious cache miss costs seconds of re-validation, while a
//! stale verdict costs correctness, silently.
//!
//! # PARSE behaviour: the fourth dimension
//!
//! Rule behaviour alone is not enough: the grammar lives in a separate crate
//! (`tree-sitter-talkbank`), and this crate (`talkbank-cache`) deliberately
//! depends only on `talkbank-model`, not on the parser, so a grammar-level
//! fingerprint cannot be computed here without inverting that layering
//! (banned; see `talkbank-cache`'s own `AGENTS.md`/crate docs on the
//! dependency direction). A grammar change alters what parses, which alters
//! what validates, so a cached verdict from before a grammar change is not a
//! valid answer after one.
//!
//! [`RulesVersion::current_with_rule_selection`] closes this without inverting the
//! layering: it takes the parser fingerprint as a mandatory `&str`
//! parameter rather than deriving it internally. `talkbank-cache` never
//! reads or interprets that string; it only folds the bytes it is handed
//! into the composed version. The caller supplying it (the CLI, the desktop
//! app) already depends on both `talkbank-parser` (transitively or
//! directly) and `talkbank-cache`, which is exactly the seam
//! `crate::CachePool::with_directory` exists for. Making
//! the parameter mandatory, rather than optional or defaulted, is
//! deliberate: a caller cannot construct a production `RulesVersion` while
//! forgetting the parser dimension, because there is no overload that
//! allows it. See `talkbank_transform::parser_behavior_fingerprint` for how the value
//! itself is computed.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>

/// Cache-compatibility version stored in the `version` column of every cache
/// row, and matched on every read.
///
/// # Invariant
///
/// Two builds that share the same `talkbank-cache` package version AND the
/// same validation rule set produce equal `RulesVersion` values; any
/// difference in either dimension produces a different value. This is what
/// makes the cache self-invalidate across rule changes.
///
/// The wrapped string is opaque: callers must not parse or depend on its
/// internal shape. It is only ever compared for equality (inside SQL `WHERE
/// version = ?`), or, for callers that memoize one [`crate::CachePool`] per
/// active config (e.g. a long-lived app session), used as a map key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RulesVersion(String);

/// The `talkbank-cache` crate's package version. Bumping the crate (e.g. a
/// cache schema/serialization change) still invalidates the cache, independent
/// of the validation rules, so both dimensions are folded into the version.
const CACHE_CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Separator between the crate version and the rule-set fingerprint in the
/// composed version string. A `+` keeps the two dimensions visually distinct in
/// any diagnostic dump without colliding with hex fingerprint or semver
/// characters.
const VERSION_PART_SEPARATOR: &str = "+rules.";

/// The cache-key scheme, folded into every version. Rows are found by their
/// `path_hash`, so rows written under another key scheme can never be found
/// again; naming the scheme here gives them another version, and the
/// reachability prune retires them deliberately (one predecessor generation
/// is kept, as for any version change) instead of leaving them on disk,
/// unreachable, under the current version. Bump it whenever
/// `cache_utils::CacheKey`'s algorithm or encoding changes.
pub(crate) const KEY_SCHEME: &str = "+keys.blake3-components-1";

/// Separator preceding the caller-supplied parser/grammar fingerprint folded
/// in by [`RulesVersion::current_with_rule_selection`]. Placed immediately
/// after the rule-set fingerprint (before the rule-selection fragment appended
/// after it) because, unlike that fragment, the parser fingerprint is never
/// optional: every `current_with_rule_selection` call carries one.
const PARSER_PART_SEPARATOR: &str = "+parser.";

impl RulesVersion {
    /// Build the version for the rule set compiled into this binary,
    /// deliberately WITHOUT a parser/grammar dimension.
    ///
    /// Combines the cache crate's package version with the active validation
    /// rule-set fingerprint from `talkbank-model`. This baseline is useful for
    /// storage tests. Production validation uses [`Self::current_with_rule_selection`]
    /// with its required parser fingerprint; administrative callers instead
    /// inspect the directory ([`crate::CacheOnDisk::inspect`]) and reach a
    /// [`crate::MaintenanceCache`] from what they find, with no rule
    /// generation at all.
    #[must_use]
    pub fn current() -> Self {
        let fingerprint = talkbank_model::validation_rules_fingerprint();
        Self(format!(
            "{CACHE_CRATE_VERSION}{KEY_SCHEME}{VERSION_PART_SEPARATOR}{fingerprint}"
        ))
    }

    /// Build the version for the rule set compiled into this binary, further
    /// scoped to an active [`talkbank_model::RuleSelection`] AND an explicit
    /// PARSE-behaviour fingerprint.
    ///
    /// # Why the parameter is a `RuleSelection` and nothing wider
    ///
    /// A cache row records what validation FOUND, so the key must cover
    /// everything that can change what validation DOES, and nothing else.
    /// `RuleSelection`'s defining property is exactly that: every field in it
    /// changes what is computed (today, whether the opt-in cross-utterance linker
    /// rules run at all). Anything
    /// that merely changes what a reader is shown is a
    /// `talkbank_transform::SuppressedCodes`, and folding one of those in
    /// here is the v0.6.0 regression this signature exists to prevent: a
    /// `--suppress` list reached the key, so every distinct suppression set got
    /// its own private cache and a second pass over a 106,000-file corpus
    /// re-validated all of it from cold.
    ///
    /// That is enforced by the crate graph rather than by this comment.
    /// `talkbank-transform` depends on `talkbank-cache`, so this crate cannot
    /// name `SuppressedCodes` at all: a future attempt to fold a
    /// presentation setting into the key is a compile error about an
    /// unreachable type, not a passing test and a slowdown a user finds three
    /// releases later.
    ///
    /// The fragment itself is computed by
    /// [`talkbank_model::RuleSelection::cache_key_fragment`], not enumerated
    /// here: that method destructures the whole struct with no `..` rest
    /// pattern, so a field added to `RuleSelection` is a compile error there
    /// until someone folds it in. This crate cannot do that destructuring
    /// itself (the fields are private), and re-enumerating them here would
    /// recreate the "someone has to remember" failure mode that shipped two
    /// real gaps: a flag never folded in at all, and a second hand-rolled
    /// cache-key builder in the CLI that folded strict-linkers but not the
    /// suppression list.
    ///
    /// # `parser_fingerprint` is mandatory, not optional
    ///
    /// This crate cannot compute a parser fingerprint itself (see the module
    /// doc comment for why depending on the parser crate is banned), so the
    /// caller supplies one. It is a required positional parameter rather than
    /// an `Option` or a builder method with a `Default`, on purpose: a caller
    /// CANNOT build a production `RulesVersion` while forgetting the parser
    /// dimension, the exact defect this type exists to make unrepresentable.
    /// Production callers pass `talkbank_transform::parser_behavior_fingerprint` (or its
    /// re-export through `talkbank-transform`); this crate treats the string as
    /// opaque bytes to fold in, never parsing or interpreting it. Tests that
    /// only need to model rule-set changes, independent of parse behaviour,
    /// pass a fixed literal (see this module's own tests below).
    #[must_use]
    pub fn current_with_rule_selection(
        rules: &talkbank_model::RuleSelection,
        parser_fingerprint: &str,
    ) -> Self {
        let fingerprint = talkbank_model::validation_rules_fingerprint();
        Self(format!(
            "{CACHE_CRATE_VERSION}{KEY_SCHEME}{VERSION_PART_SEPARATOR}{fingerprint}\
             {PARSER_PART_SEPARATOR}{parser_fingerprint}{}",
            rules.cache_key_fragment()
        ))
    }

    /// Construct a `RulesVersion` from an explicit label, for tests that need
    /// to drive two distinct rule-set versions without recompiling against a
    /// different rule set.
    ///
    /// A test-support seam, not a production constructor: production code
    /// derives the version from the real rule set via [`Self::current`] or
    /// [`Self::current_with_rule_selection`]. It exists only with the
    /// `test-support` feature (or in this crate's unit tests), which no
    /// production build enables, so integration tests can stand up "before
    /// rule X" / "after rule X" caches and nothing else can.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn for_testing(label: &str) -> Self {
        Self(label.to_owned())
    }

    /// Adopt a version string read back out of the `version` column.
    ///
    /// The only values in that column were written by some build's composed
    /// version, so this is a round trip rather than a construction: it is how
    /// maintenance code (the reachability prune) names a version it found on
    /// disk without inventing one. Crate-internal on purpose; outside callers
    /// derive a version from a rule set, never from a string.
    pub(crate) const fn from_stored(stored: String) -> Self {
        Self(stored)
    }

    /// Borrow the underlying string for binding into a SQL parameter.
    ///
    /// Kept crate-internal: outside code has no business reading the raw
    /// version string, only comparing `RulesVersion` values.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::RuleSelection;

    /// A fixed stand-in parser/grammar fingerprint for tests that exercise the
    /// RULE-SELECTION dimension and want the parser dimension held constant.
    /// Real callers pass `talkbank_transform::parser_behavior_fingerprint`; this crate
    /// cannot depend on the parser crate (see the module doc comment), so tests
    /// here model the caller-supplied string with a literal.
    const TEST_PARSER_FINGERPRINT: &str = "grammar-fp-test";

    /// Both production versions name the key scheme, right after the crate
    /// version, so rows written under another `CacheKey` encoding carry
    /// another version and the reachability prune retires them. Without
    /// it, a key-scheme change would leave old rows on disk under the
    /// current version, unreachable and never pruned.
    /// Guards: Production cache generations include the complete crate and key-scheme prefix.
    /// Kind: boundary
    /// Not a type: `RulesVersion` privately carries a composed build/rule/key-scheme/parser identity
    ///   and receives typed effective `RuleSelection` values. Consumers retain that identity instead
    ///   of inferring policy from cached rows. Both actual version constructors must begin with the
    ///   explicit crate version, blake3-components scheme and rules separator.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_production_version_names_the_key_scheme() {
        let scheme_prefix = format!("{CACHE_CRATE_VERSION}{KEY_SCHEME}{VERSION_PART_SEPARATOR}");
        for version in [
            RulesVersion::current(),
            RulesVersion::current_with_rule_selection(
                &RuleSelection::new(),
                TEST_PARSER_FINGERPRINT,
            ),
        ] {
            assert!(
                version.as_str().starts_with(&scheme_prefix),
                "version {:?} should begin with {scheme_prefix:?}",
                version.as_str()
            );
        }
    }

    /// A default rule selection combined with a parser fingerprint is a
    /// DIFFERENT version from bare `current()`, which carries no parser
    /// dimension at all. The two constructors serve genuinely different callers
    /// (see each method's doc comment), not lenient/strict variants of one
    /// value.
    /// Guards: Parser-qualified validation generations differ from the storage-only baseline.
    /// Kind: boundary
    /// Not a type: `RulesVersion` privately carries a composed build/rule/key-scheme/parser identity
    ///   and receives typed effective `RuleSelection` values. Consumers retain that identity instead
    ///   of inferring policy from cached rows. The supplied default rules with test parser
    ///   fingerprint must produce a different identity from current storage-only rules.
    /// State: none
    /// Concurrency: none
    #[test]
    fn default_rule_selection_with_parser_fingerprint_differs_from_current() {
        let rules = RuleSelection::new();
        assert_ne!(
            RulesVersion::current_with_rule_selection(&rules, TEST_PARSER_FINGERPRINT),
            RulesVersion::current()
        );
    }

    /// Two versions built from the SAME rule selection but DIFFERENT parser
    /// fingerprints must not be equal. This is what lets the cache detect a
    /// grammar change: a grammar edit alters what parses, which alters what
    /// validates, even when the compiled-in rule set and the active rule
    /// selection are byte-identical.
    /// Guards: Parser-behavior changes invalidate the cache generation under fixed model rules.
    /// Kind: boundary
    /// Not a type: `RulesVersion` privately carries a composed build/rule/key-scheme/parser identity
    ///   and receives typed effective `RuleSelection` values. Consumers retain that identity instead
    ///   of inferring policy from cached rows. The actual grammar-fp-a and grammar-fp-b inputs must
    ///   produce different version strings for equal rule selection.
    /// State: none
    /// Concurrency: none
    #[test]
    fn distinct_parser_fingerprints_are_distinct_versions() {
        let rules = RuleSelection::new();
        let a = RulesVersion::current_with_rule_selection(&rules, "grammar-fp-a");
        let b = RulesVersion::current_with_rule_selection(&rules, "grammar-fp-b");
        assert_ne!(
            a, b,
            "a rule selection held constant across two different parser fingerprints \
             must not collide to the same cache key"
        );
    }

    /// Strict-linker mode runs checks a lenient run never reaches,
    /// so it must not share a cache row with one. The parser fingerprint is
    /// held constant to isolate the rule-selection dimension.
    /// Guards: Enabling strict linker validation changes the reusable verdict identity.
    /// Kind: boundary
    /// Not a type: `RulesVersion` privately carries a composed build/rule/key-scheme/parser identity
    ///   and receives typed effective `RuleSelection` values. Consumers retain that identity instead
    ///   of inferring policy from cached rows. The actual strict and default selections under one
    ///   parser fingerprint must produce distinct composed generations.
    /// State: none
    /// Concurrency: none
    #[test]
    fn strict_linkers_changes_the_version() {
        let lenient = RuleSelection::new();
        let strict = RuleSelection::new().with_strict_linkers();
        assert_ne!(
            RulesVersion::current_with_rule_selection(&strict, TEST_PARSER_FINGERPRINT),
            RulesVersion::current_with_rule_selection(&lenient, TEST_PARSER_FINGERPRINT)
        );
    }
}
