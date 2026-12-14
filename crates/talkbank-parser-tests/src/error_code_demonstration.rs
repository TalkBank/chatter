//! Every error code is demonstrated by a spec example, or says why it cannot be.
//!
//! # The question this answers
//!
//! `chatter validate` is the authority on whether a byte sequence is valid
//! CHAT. An error code is a rule that authority enforces. So for each code
//! there is one question worth gating: has anybody shown it firing on a real
//! file?
//!
//! Every example of the specification is a real `.cha` file under
//! `spec/rules/`, `spec/notation/` or `spec/gallery/`, and its page's claim
//! table says what Chatter must report for it. The example harness
//! (`example_specification`) runs `chatter validate`'s runner over every file
//! with both parsers and fails when Tree-sitter does not report a claimed
//! code at its claimed place. So a claim the harness holds is the evidence:
//! a code some held claim names has been demonstrated end to end. A code no
//! held claim names has not, whatever its rule page asserts in prose.
//!
//! # Why the claims, and not an observation snapshot
//!
//! This gate read a generated snapshot of what fired on each example of the
//! old `spec/errors/*.md` pages until those pages were retired on
//! 2026-11-25. The claim tables are the one owner of "what fires on each
//! example" now: a person writes each claim and the harness checks it, so a
//! second, generated record would be a copy that can only drift. What the
//! snapshot held beyond the claims was diagnostics the harness tolerates at a
//! claimed place (error recovery's cascades); nobody decides those, and a
//! code that fires only that way has not been shown to fire for its own
//! reason.
//!
//! # The excusal, and the check that keeps it honest
//!
//! Three registry statuses legitimately have no example: `not_implemented`,
//! `deprecated`, and `unreachable_from_chat`, whose own documentation names
//! this exact situation ("Rule IS implemented, but no CHAT input can trigger
//! it"). An earlier draft of this check invented a parallel frontmatter key
//! before reading far enough to find that, which would have made two owners for
//! one fact.
//!
//! A status is therefore what drops a code out of the count, so a WRONG one is
//! a rule that ships with nothing asking for its example, and that is the
//! masking direction. The claims answer it: a code an example is held to FIRE is
//! implemented, reachable and not deprecated, whatever the registry says. That
//! is R1 below, a hard failure with no baseline, and it found E320 the day it
//! was written.
//!
//! # It was a Python script until 2026-09-08
//!
//! Same argument as `fabricated_ast`, and `test_hygiene`'s module doc makes it
//! in full: a check under `scripts/` reads the filesystem directly so no probe
//! can plant into it, and it needs hand-written wiring to run at all. As a
//! [`Gate`] it reads through a tree a probe can change, and its three rules
//! have probes instead of a hand-rolled test file.

use std::collections::{BTreeMap, BTreeSet};

use talkbank_spec_vocabulary::registry::{CodeRegistry, REGISTRY_PATH, RuntimeStatus};

use crate::example_claims::known_failures::{KNOWN_FAILURES, KnownFailures};
use crate::example_claims::{Area, every_example};
use crate::gate::tree::RelPath;
use crate::gate::{Gate, Outcome, ProbeSuite, ReadTree, Tier, UnprovenRule, listing, report};
use talkbank_model::ErrorCode;

/// Where the rule pages live, one directory per code.
const RULES: &str = Area::Rules.root();

/// Implemented diagnostic identities no held claim demonstrates.
///
/// Checked in both directions. Changes require producer/spec adjudication, not
/// an automatic baseline update. Absence here proves neither dead code nor a
/// missing validity rule: fragment, model and other-backend boundaries differ.
/// E309/E319 belong to experimental-backend paths. E321 is demonstrated by
/// the unparseable final turn in its spec. E324 left this list on
/// 2026-10-19: a stray character before a dependent tier prefix reaches it
/// from a whole file.
// September 28 correction: this is an explicit residual inventory of diagnostic
// identities NOT demonstrated by a whole-file example, not a list
// of missing CHAT validity rules. The E202/E207/E231/E301/E404/E505/E602/
// E759 specs retain independently checked rejection/subsumption claims.
// E760 left this list on 2026-11-26, retired into E702 (one fault, two codes).
// E509 left this list on 2026-10-31, retired into E553 (empty header content).
// Model, fragment and experimental-backend producers may still use these codes;
// do not distort the primary parser to recreate their historical specificity.
// E302's former EOF witness now reports E376/E342 without a fragment reparse.
// E208 is retired and therefore leaves this implemented-code inventory.
// E331 joined on 2026-11-25 and left on 2026-11-28: three files cut off in a
// last line with no `@End` (spec/rules/E502/) claim it, where Tree-sitter's
// recovery still names an unexpected node.
// E207 left on 2026-12-10, when unknown bracketed codes became a grammar
// node the main-tier pass refuses with it.
const UNDEMONSTRATED: &[&str] = &[
    "E202", "E231", "E301", "E302", "E309", "E319", "E404", "E505", "E602",
];

/// Codes the registry calls `not_implemented` whose variant production code
/// still NAMES.
///
/// A RATCHET. This list may only SHRINK, and there are exactly two ways off
/// it: find an input that reaches the code, which makes the status false and
/// R1 or R2 takes over; or remove the last production site, which is what a
/// retirement looks like.
///
/// # Why this list has to exist
///
/// `not_implemented` excuses a code from R1, R2 and R3 alike, so it is the one
/// status under which a code can be wrong indefinitely and nothing measures
/// it. That is not hypothetical: thirteen codes were corrected out of it in the
/// week this list was written, eight because the example runner had no way to
/// ask for their opt-in rules and five because a `status_note` had tried a
/// handful of shapes and concluded that none can work. Every one had a
/// production emit site the whole time.
///
/// A production site is not proof the code fires: the site can be dominated,
/// or gated by a precondition nothing supplies. It IS a contradiction to
/// explain, and the explanation is what each entry below carries.
///
/// What each remaining code needs, as of 2026-09-08. All thirteen were
/// investigated that week; none is waiting for somebody to try harder.
///
/// - `E003`: reachable only through an EMPTY `SinToken`, which no parser can
///   build (both construct it through the fallible `SinToken::new` and drop
///   the error). Its only route is `serde`, and the in-tree test that pins it
///   builds one that way. A candidate for `unreachable_from_chat` once
///   somebody rules on whether the JSON boundary counts as CHAT.
/// - `E729`, `E731`: no production site CONSTRUCTS these; what the filter sees
///   is a `pub const` alias in `errors/codes/temporal.rs`, which is production
///   and does name the variant. They are CLAN CHECK 84 and 133, real rules
///   nobody has implemented, so the status is honest and the work is to
///   implement or adjudicate them.
///
///   `E101` was in this list for one run and the gate's other direction threw
///   it out, which is the check earning its place on the day it was written: a
///   hand-made survey of the same question had counted it as named because a
///   variant list in an LSP TEST mentions it, and the production filter here
///   does not read test files. E101 has no production site at all and is fully
///   covered by E326 for every stray line shape tried.
/// - `E304`, `E322`: emit sites in `parse_prefix`, both reached only for a
///   `main_tier` node with an absent or zero-width speaker or colon, which the
///   grammar cannot produce: damaged prefixes become a document-level ERROR
///   and E301 or E316 wins first. (`E323` left this list when the required-CST
///   admission removed its last production site.)
/// - `E364`, `E365`: emit sites exist and every route to them
///   is blocked by an earlier diagnostic. Each was traced to the dominating
///   code that week.
/// - `E310`: reachable, but not through `chatter validate`. It needs a
///   document past the 32-bit coordinate space, which the whole-file guard now
///   refuses before any parse; `a_document_past_the_coordinate_space_is_refused`
///   in `talkbank-model` is its out-of-corpus test. Correcting the status is
///   the next action and wants a ruling on what `implemented` means for a code
///   whose only route is a four-gibibyte file.
const UNIMPLEMENTED_BUT_NAMED: &[&str] = &[
    "E003", "E304", "E310", "E322", "E364", "E365", "E729", "E731",
];

/// Every implemented error code is demonstrated, or excused by a status the
/// claim does not disprove.
pub struct ErrorCodeDemonstrationGate;

impl Gate for ErrorCodeDemonstrationGate {
    fn name(&self) -> &'static str {
        "error codes are demonstrated"
    }

    fn check(&self, tree: ReadTree) -> Outcome {
        // `Presence`, not a bool called `missing` that holds the opposite. The
        // first draft did exactly that, correct by one `!`; a boolean has lost
        // the question it answers, and an inversion here declares the gate
        // unavailable when its inputs ARE present, which prints as a green skip
        // in the inner loop.
        for (input, presence) in [
            (RULES, Presence::of(tree.dir_exists(RULES))),
            (REGISTRY_PATH, Presence::of(tree.file_exists(REGISTRY_PATH))),
            (
                KNOWN_FAILURES,
                Presence::of(tree.file_exists(KNOWN_FAILURES)),
            ),
        ] {
            match presence {
                Presence::Present => {}
                Presence::Absent => {
                    return Outcome::unavailable(
                        format!(
                            "{input} is not in this checkout; a sparse or filtered clone omits it"
                        ),
                        Tier::PrePush,
                    );
                }
            }
        }

        let evidence = match Evidence::read(&tree) {
            Ok(evidence) => evidence,
            Err(failure) => return Outcome::failed(failure),
        };

        // R1: a status the claims disprove. No baseline: there is no honest
        // reason for this set to be non-empty, and what it can catch is bounded
        // by the claims rather than by anyone's effort.
        let falsified: Vec<String> = evidence
            .status
            .iter()
            .filter(|(code, status)| {
                status.excuses_demonstration() && evidence.fired.contains(*code)
            })
            .map(|(code, status)| {
                format!("{code} is registered {status:?} and a spec example is held to emit it")
            })
            .collect();
        if !falsified.is_empty() {
            return Outcome::failed(listing(
                "FAIL: a code's registry status says it does not fire, and a claim\n\
                 the example harness holds names it. The status excuses the code\n\
                 from this gate, so a wrong one is a rule that ships with nothing\n\
                 asking for its example. Correct the status in\n\
                 spec/codes/error-codes.toml:",
                &falsified,
            ));
        }

        // R2: the undemonstrated set, both directions.
        let now = evidence.undemonstrated();
        let recorded = match recorded_codes("UNDEMONSTRATED", UNDEMONSTRATED) {
            Ok(recorded) => recorded,
            Err(failure) => return Outcome::failed(failure),
        };
        let appeared: Vec<ErrorCode> = now.difference(&recorded).copied().collect();
        let closed: Vec<ErrorCode> = recorded.difference(&now).copied().collect();
        if !appeared.is_empty() || !closed.is_empty() {
            return Outcome::failed(report([
                listing(
                    "FAIL: error code(s) the registry calls `implemented` that no spec\n\
                     example demonstrates. An unexercised rule is one nobody has shown\n\
                     firing on a real file, which is the only evidence that matters for\n\
                     a validity authority. Either write an example that triggers it, or,\n\
                     if you find no CHAT input can, correct its status in\n\
                     spec/codes/error-codes.toml, which already has a word for that:",
                    &appeared,
                ),
                listing(
                    "FAIL: these are now accounted for, so remove them from\n\
                     UNDEMONSTRATED in this commit. A ratchet that is not tightened when\n\
                     it is earned stops being one:",
                    &closed,
                ),
            ]));
        }

        // R4: the self-fulfilling excuse, both directions.
        //
        // R1 catches a `not_implemented` code the CLAIMS disprove, which
        // needs an example, which a `not_implemented` code does not have. So
        // the only mechanical signal left is that production code NAMES the
        // variant, and this is the one rule that reads it.
        let named_now: BTreeSet<ErrorCode> = evidence
            .status
            .iter()
            .filter(|(code, status)| {
                **status == RuntimeStatus::NotImplemented && evidence.applied.contains(*code)
            })
            .map(|(code, _)| *code)
            .collect();
        let excused = match recorded_codes("UNIMPLEMENTED_BUT_NAMED", UNIMPLEMENTED_BUT_NAMED) {
            Ok(excused) => excused,
            Err(failure) => return Outcome::failed(failure),
        };
        let unexplained: Vec<ErrorCode> = named_now.difference(&excused).copied().collect();
        let stale: Vec<ErrorCode> = excused.difference(&named_now).copied().collect();
        if !unexplained.is_empty() || !stale.is_empty() {
            return Outcome::failed(report([
                listing(
                    "FAIL: code(s) the registry calls `not_implemented` whose variant\n\
                     production code names. That status excuses a code from every other\n\
                     rule here, so it is the one place a wrong answer can sit forever.\n\
                     A production site is not proof the code fires, but it is a\n\
                     contradiction that owes an explanation: find an input, or add the\n\
                     code to UNIMPLEMENTED_BUT_NAMED saying what blocks it:",
                    &unexplained,
                ),
                listing(
                    "FAIL: these are excused as `not_implemented` with a production site\n\
                     and no longer have one, or are no longer `not_implemented`. Remove\n\
                     them from UNIMPLEMENTED_BUT_NAMED in this commit; a ratchet that is\n\
                     not tightened when it is earned stops being one:",
                    &stale,
                ),
            ]));
        }

        // R3: the split, which is the actionable half of a clean run.
        let (unapplied, missing_example): (Vec<ErrorCode>, Vec<ErrorCode>) = now
            .iter()
            .partition(|code| !evidence.applied.contains(*code));
        tree.clean(format!(
            "{} registered codes, {} undemonstrated, at the baseline\n     \
             {} that no PRODUCTION file names, so nothing applies the rule: {}\n     \
             {} that production code names, so what is missing is the example: {}\n     \
             {} more called `not_implemented` while production names them, each \
             with a stated blocker",
            ErrorCode::iter().count(),
            now.len(),
            unapplied.len(),
            join(&unapplied),
            missing_example.len(),
            join(&missing_example),
            UNIMPLEMENTED_BUT_NAMED.len(),
        ))
    }

    fn probes(&self) -> ProbeSuite {
        ProbeSuite::must_fail(
            "a code whose status the claims disprove",
            "and a spec example is held to emit it",
            |edit| {
                // E243's own page claims it. Calling it not implemented is the
                // exact lie R1 exists to refuse, and the one it found on the
                // day it was written.
                let registry = edit.read(REGISTRY_PATH)?;
                let at = registry
                    .find("code = \"E243\"")
                    .ok_or_else(|| crate::gate::PlantFailed::new("E243 is not in the registry"))?;
                let status = registry[at..]
                    .find("status = ")
                    .map(|offset| at + offset)
                    .ok_or_else(|| {
                        crate::gate::PlantFailed::new("E243's entry declares no status")
                    })?;
                let end = match registry[status..].find('\n') {
                    Some(offset) => status + offset,
                    // A registry whose last line IS the status, with no
                    // trailing newline. Written out rather than defaulted:
                    // that is a different file, not a value to invent.
                    None => registry.len(),
                };
                let mut planted = String::with_capacity(registry.len());
                planted.push_str(&registry[..status]);
                planted.push_str("status = \"not_implemented\"");
                planted.push_str(&registry[end..]);
                edit.write(REGISTRY_PATH, planted);
                Ok(())
            },
        )
        .refusing(
            "an implemented code nothing demonstrates any more",
            // A fragment that lies on ONE line of the heading: the `\n\`
            // continuations mean a guess at where the text wraps is a guess,
            // and a probe that names text the report does not contain fails
            // for the wrong reason.
            "An unexercised rule is one nobody has shown",
            |edit| {
                // E212 is claimed only by its own page, by one row. Dropping
                // that claim leaves the page (so E212 is still declared) and
                // nothing held to fire it.
                edit.replace_once(
                    "spec/rules/E212/README.md",
                    "E209 line 7; E212 line 7",
                    "E209 line 7",
                )
            },
        )
        .refusing(
            "a page whose files and rows disagree is not counted from its table",
            "has no row; every example file needs a claim",
            |edit| {
                // The admission the harness applies: an example file the
                // table does not claim. This gate once parsed tables on a
                // route of its own and counted such a page anyway.
                edit.write(
                    "spec/rules/E212/probe-unclaimed.cha",
                    "@UTF8\n@Begin\n@End\n",
                );
                Ok(())
            },
        )
        .refusing(
            "a production site appears for a code called `not_implemented`",
            "whose variant",
            |edit| {
                // E101 is `not_implemented` and NO production file names
                // `ErrorCode::InvalidLineFormat`; the baseline records that,
                // because R4's other direction threw E101 out of it on the day
                // it was written. Giving it a production site is therefore the
                // only plant that reaches R4 without tripping something else.
                //
                // The two rules above it both shadow the obvious plants.
                // Flipping a code's status to `not_implemented` trips R1 when
                // a claim names it, and dropping the claims so R1 stays quiet
                // trips R2. R4's own territory is exactly a code no claim
                // names and no example shows, which is the state that made the
                // excuse
                // self-fulfilling.
                edit.write(
                    "crates/talkbank-model/src/probe_emit_site.rs",
                    "//! Planted by a probe.\nfn plant() -> ErrorCode { ErrorCode::InvalidLineFormat }\n",
                );
                Ok(())
            },
        )
        .refusing(
            "the crates tree cannot be ENUMERATED, so the split is a floor",
            "cannot enumerate the crates tree",
            |edit| {
                edit.fail_walk_under("crates");
                Ok(())
            },
        )
        .refusing(
            "a production file cannot be read, so the split is a floor",
            "a file could not be read",
            |edit| {
                edit.write_bytes(
                    "crates/talkbank-model/src/probe_unreadable.rs",
                    vec![0xFF, 0xFE],
                );
                Ok(())
            },
        )
        .declining(
            "the known-failures file is not in this checkout",
            KNOWN_FAILURES,
            Tier::PrePush,
            |edit| {
                edit.remove_file(KNOWN_FAILURES);
                Ok(())
            },
        )
        .declining(
            "the rule pages are not in this checkout at all",
            RULES,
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

/// Whether an input this gate needs is in the tree.
///
/// Two names rather than a bool, because they are two operator situations and a
/// bool has lost the question it answers.
#[derive(Clone, Copy)]
enum Presence {
    Present,
    Absent,
}

impl Presence {
    /// The one place a `bool` from the tree becomes the question it answers.
    fn of(exists: bool) -> Self {
        match exists {
            true => Self::Present,
            false => Self::Absent,
        }
    }
}

/// Everything the three rules are decided from, read once.
///
/// Every code the compiled `ErrorCode` declares is in scope: the sibling
/// gate (`error codes have spec files`) already requires a rule page for
/// each, so this gate does not re-derive the declared set from pages.
struct Evidence {
    /// Codes some claim the example harness holds names.
    fired: BTreeSet<ErrorCode>,
    /// Each code's registry status.
    status: BTreeMap<ErrorCode, RuntimeStatus>,
    /// Codes some non-generated, non-test production file NAMES by variant.
    applied: BTreeSet<ErrorCode>,
}

impl Evidence {
    /// Read the inputs, refusing any that cannot be parsed.
    ///
    /// # Errors
    ///
    /// When a file is unreadable or malformed. Never a partial answer: a set
    /// difference over a short set reports codes as undemonstrated that simply
    /// were not read.
    fn read(tree: &ReadTree) -> Result<Self, String> {
        let registry_text = RelPath::parse(REGISTRY_PATH)
            .map_err(crate::gate::TreeError::from)
            .and_then(|path| tree.read_text(&path))
            .map_err(|err| format!("FAIL: cannot read the code registry: {err}"))?;
        let registry = CodeRegistry::parse(&registry_text)
            .map_err(|err| format!("FAIL: the code registry does not parse: {err}"))?;

        // Every claim the harness holds contributes its codes to `fired`.
        let fired = fired_codes(tree, &registry)?;

        // Keyed by the compiled code: a registry entry the compiled enum does
        // not have means the generated sources are stale, which this gate
        // cannot judge around.
        let status = registry
            .runtime_entries()
            .map(|entry| {
                ErrorCode::parse_exact(entry.code().as_str())
                    .map(|code| (code, entry.status()))
                    .ok_or_else(|| {
                        format!(
                            "FAIL: the registry holds {} and the compiled ErrorCode does not; \
                             run `just spec-gen` and rebuild",
                            entry.code()
                        )
                    })
            })
            .collect::<Result<_, String>>()?;

        let applied = applied_codes(tree, &registry)?;

        Ok(Self {
            fired,
            status,
            applied,
        })
    }

    /// Registered codes demonstrated by nothing and excused by nothing.
    fn undemonstrated(&self) -> BTreeSet<ErrorCode> {
        ErrorCode::iter()
            .copied()
            .filter(|code| !self.fired.contains(code))
            .filter(|code| {
                !self
                    .status
                    .get(code)
                    .is_some_and(|status| status.excuses_demonstration())
            })
            .collect()
    }
}

/// A compiled ratchet's entries as codes, refusing one that is not a code:
/// a typo there would otherwise never match anything and read as closed.
fn recorded_codes(list: &str, entries: &[&str]) -> Result<BTreeSet<ErrorCode>, String> {
    entries
        .iter()
        .map(|entry| {
            ErrorCode::parse_exact(entry).ok_or_else(|| {
                format!("FAIL: {list} records {entry}, which is not a registered code")
            })
        })
        .collect()
}

/// The codes every held claim names: each claim row of every admitted
/// example page contributes its decided codes.
///
/// The pages are admitted by [`every_example`] over the gate's own tree,
/// the same admission the example harness's population goes through: a page
/// whose rows and files disagree, or whose transcript names do not match its
/// rows, fails here as it fails there, instead of being counted from its
/// table alone.
///
/// A claim counts as firing evidence only because the example harness fails
/// when Tree-sitter does not report the claimed code at the claimed place. An
/// example listed as a Tree-sitter known failure is exactly the case where it
/// does not, so its claims are not evidence. (A re2c-only entry does not
/// matter here: Tree-sitter is still held to the claim.)
///
/// # Errors
///
/// When a page or the known-failures file cannot be read or admitted, or a
/// page is misplaced or for an unregistered code.
fn fired_codes(tree: &ReadTree, registry: &CodeRegistry) -> Result<BTreeSet<ErrorCode>, String> {
    let known_text = RelPath::parse(KNOWN_FAILURES)
        .map_err(crate::gate::TreeError::from)
        .and_then(|path| tree.read_text(&path))
        .map_err(|err| format!("FAIL: cannot read {KNOWN_FAILURES}: {err}"))?;
    let known =
        KnownFailures::parse(KNOWN_FAILURES, &known_text).map_err(|why| format!("FAIL: {why}"))?;
    let examples = every_example(tree, std::path::Path::new("spec"), registry)
        .map_err(|why| format!("FAIL: {why}"))?;
    Ok(examples
        .iter()
        .filter(|example| !known.lists(example.name(), talkbank_model::ParserKind::TreeSitter))
        .flat_map(|example| {
            example
                .example()
                .claim()
                .decided()
                .map(|decided| decided.code)
        })
        .collect())
}

/// Codes whose `ErrorCode` VARIANT a production file names.
///
/// Production code names a rule by its variant, never by its number, so the
/// number is the wrong thing to look for; and the number is exactly what a
/// maintainer writes in a comment beside code that does something else. Getting
/// this from prose put three codes in the wrong bucket and two more in the
/// other wrong bucket, and the bucket is the actionable half of a clean run.
///
/// # Errors
///
/// When the walk or a read fails, for the reason [`Evidence::read`] gives.
fn applied_codes(tree: &ReadTree, registry: &CodeRegistry) -> Result<BTreeSet<ErrorCode>, String> {
    let files = tree
        .files_under("crates")
        .map_err(|err| format!("FAIL: cannot enumerate the crates tree: {err}"))?;
    let mut applied = BTreeSet::new();
    for path in files {
        if !path.extension_is("rs") {
            continue;
        }
        let as_str = path.as_str();
        // By CRATE, not by a path substring. `crates/talkbank-parser-tests/src`
        // does not contain `/tests/`, so 50 files of gate and harness code were
        // scanned as production and seven codes were counted APPLIED on the
        // strength of a CHECK-parity table in this very crate. That is the
        // defect `applied_codes` was written to fix, reintroduced one level up
        // by a heuristic.
        if as_str.starts_with("crates/talkbank-parser-tests/")
            || as_str.contains("/generated/")
            || as_str.contains("/tests/")
            || as_str.contains("/target/")
        {
            continue;
        }
        let name = path.file_name();
        // `ends_with("tests.rs")` also excludes `contests.rs`; a boundary is
        // what makes it a suffix of the NAME rather than of the word.
        if name.starts_with("generated_") || name == "tests.rs" || name.ends_with("_tests.rs") {
            continue;
        }
        let text = tree
            .read_text(&path)
            .map_err(|err| format!("FAIL: a file could not be read: {err}"))?;
        // Cut at the first inline test module, so a code named only by a unit
        // test in a production file is not an emit site, and blank the rest so
        // a comment or a string naming a variant is not a use of it.
        // `split_once`, not `split(..).next().unwrap_or_default()`: `split`
        // always yields a first piece, so that fallback stood for a state that
        // does not exist, in the spelling this project bans on sight.
        let head = text
            .split_once("#[cfg(test)]")
            .map_or(text.as_ref(), |(before, _)| before);
        let code_only = crate::test_hygiene::blank_literals(head);
        for entry in registry.runtime_entries() {
            let needle = format!("ErrorCode::{}", entry.variant());
            if code_only.contains(&needle)
                && let Some(code) = ErrorCode::parse_exact(entry.code().as_str())
            {
                applied.insert(code);
            }
        }
    }
    Ok(applied)
}

/// A space-separated list, or `none`, never a bare blank line.
fn join(codes: &[ErrorCode]) -> String {
    match codes.is_empty() {
        true => "none".to_owned(),
        false => codes
            .iter()
            .map(|code| code.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// What no plant of this gate reaches.
static UNPROVEN: &[UnprovenRule] = &[
    UnprovenRule::new(
        "the SPLIT in the clean summary, which no verdict reads",
        "R3 is reported, never compared, so no plant of `check` can make it \
         wrong in a way this gate notices. It is the actionable half of a clean \
         run and it is derived rather than recorded, which is the reason it is \
         computed at all.",
    ),
    UnprovenRule::new(
        "ALIASED or STARRED imports: `use ErrorCode::*` then a bare variant",
        "The scan names `ErrorCode::<Variant>` as it is written at the call \
         site. No such module exists today, and following an import is a Rust \
         parser rather than a scan.",
    ),
    UnprovenRule::new(
        "the STALE direction of either compiled ratchet",
        "`UNDEMONSTRATED` and `UNIMPLEMENTED_BUT_NAMED` are `const` arrays \
         compiled into this gate, so a plant that edits their source in the \
         overlay changes nothing the running check reads. Both directions are \
         implemented and the tightening one is exercised by real commits \
         rather than by a probe. Measured, not assumed: a probe that added an \
         entry to the second list reported INERT, which is how this limit was \
         found. Reaching it would mean the baselines living in a file the tree \
         can hand over, and a data file nobody has to justify in review is a \
         worse ratchet than a compiled one somebody must edit.",
    ),
    UnprovenRule::new(
        "BLOCK COMMENTS, which `blank_literals` does not handle",
        "A variant named inside `/* ... */` counts as an emit site. Same limit \
         three sibling gates declare, and a plant of that shape would be a \
         false positive of the scanner rather than of the rule.",
    ),
];
