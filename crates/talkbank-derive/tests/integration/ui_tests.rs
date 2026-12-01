/// Every derive macro's compile-failure message, pinned against a fixture.
///
/// Surviving category: behaviour a signature cannot describe. What a proc macro
/// emits when it REJECTS its input is not in any type, and these are the only
/// tests that read it.
///
/// Ignored unless the `ui-tests` feature is on, because trybuild spawns a real
/// cargo build per fixture and costs about 16 seconds, over half of the whole
/// workspace's test execution. `just test-all` and CI turn it on; the inner
/// loop does not pay for it. Marked with `cfg_attr` rather than moved to its
/// own `[[test]]` target with `required-features`, because this crate keeps
/// ONE integration binary so tests stay selectable by name filter.
#[cfg_attr(
    not(feature = "ui-tests"),
    ignore = "trybuild spawns a cargo build per fixture (~16 s); enable with --features ui-tests"
)]
/// Guards: Compiler diagnostics reject malformed macro inputs and accept supported consumer
///   declarations.
/// Kind: contract
/// Not a type: Typed admitted plans exclude invalid syntax from emitters and compiler fixtures
///   exercise the rejection edge. Actual rustc expansion must preserve diagnostic locality hygiene
///   and pass/fail results for the fixture Rust tokens.
/// State: Trybuild uses real rustc and Cargo subprocesses plus generated files to observe
///   compilation and diagnostics, the claim unavailable from token-only doubles.
/// Concurrency: The single UI harness owns its trybuild case population. Qualification runs one
///   Cargo command for this workspace and retains its output.
#[test]
fn ui() {
    let t = trybuild::TestCases::new();
    t.pass("tests/ui/pass_*.rs");
    t.compile_fail("tests/ui/fail_*.rs");
}
