"""Contracts for the platform allowlist check: what counts as code, and the ratchet."""

import unittest
from pathlib import PurePosixPath

from check_platform_allowlist import (
    Allowlist,
    AllowlistError,
    OffenceKind,
    file_offences,
    judge,
)

PATH = PurePosixPath("crates/x/src/lib.rs")


def kinds(source: str) -> list[OffenceKind]:
    return [offence.kind for offence in file_offences(PATH, source)]


class OffenceDetectionTests(unittest.TestCase):
    def test_comments_and_literals_are_not_code(self) -> None:
        """
        Guards: Text naming cfg(windows), unsafe or extern "C" inside comments, strings, raw
          strings and char literals is not an offence, while lifetimes stay code.
        Kind: boundary
        Not a type: the input is raw Rust source bytes from the repository; the lexer that
          separates code from comments and literals is the property under test.
        State: none
        Concurrency: none
        """
        source = (
            "// cfg(windows) unsafe\n"
            "/* outer /* nested unsafe */ still comment cfg(unix) */\n"
            'const A: &str = "unsafe { } cfg(unix) extern \\"C\\"";\n'
            'const B: &str = r#"cfg(windows) "unsafe" "#;\n'
            "const C: char = '\"';\n"
            "fn keep<'a>(x: &'a str) -> &'a str { x }\n"
            "#[cfg(test)] mod t {}\n"
            '#[cfg(target_arch = "wasm32")] mod w {}\n'
        )
        self.assertEqual(kinds(source), [])

    def test_platform_cfg_unsafe_and_ffi_are_found_on_their_lines(self) -> None:
        """
        Guards: Each forbidden construct is reported on its own line, including a negated
          platform predicate, cfg! and cfg_attr, an unsafe block and an extern ABI block.
        Kind: boundary
        Not a type: the input is raw Rust source; the patterns are the policy being enforced.
        State: none
        Concurrency: none
        """
        source = (
            "#[cfg(not(windows))]\n"
            "fn a() {}\n"
            "fn b() -> bool { cfg!(target_os = \"linux\") }\n"
            '#[cfg_attr(unix, path = "u.rs")]\n'
            "fn c() { unsafe { d() } }\n"
            'unsafe extern "C" { fn d(); }\n'
        )
        found = [(o.line, o.kind) for o in file_offences(PATH, source)]
        self.assertEqual(
            found,
            [
                (1, OffenceKind.PLATFORM_CFG),
                (3, OffenceKind.PLATFORM_CFG),
                (4, OffenceKind.PLATFORM_CFG),
                (5, OffenceKind.UNSAFE),
                (6, OffenceKind.FFI),
                (6, OffenceKind.UNSAFE),
            ],
        )


class RatchetTests(unittest.TestCase):
    def test_unlisted_offences_and_stale_entries_both_fail(self) -> None:
        """
        Guards: An offence outside every entry is reported, and an entry under which nothing
          offends is reported as stale, so the list can only shrink.
        Kind: policy
        Not a type: whether a listed file still offends depends on the repository's current
          source, which only a measurement can observe.
        State: none
        Concurrency: none
        """
        allowlist = Allowlist.parse(
            "crates/bridge/  # native bridge\n"
            "crates/a/src/old.rs  # removed debt\n"
        )
        offences = file_offences(PurePosixPath("crates/bridge/src/ffi.rs"), "unsafe fn f() {}")
        offences += file_offences(PurePosixPath("crates/a/src/new.rs"), "#[cfg(unix)] fn g() {}")
        verdict = judge(allowlist, offences)
        self.assertEqual([str(o.path) for o in verdict.unlisted], ["crates/a/src/new.rs"])
        self.assertEqual([e.render() for e in verdict.stale], ["crates/a/src/old.rs"])

    def test_malformed_allowlists_are_refused(self) -> None:
        """
        Guards: An entry without a reason, a duplicate, a host-separator path and a file
          already covered by a directory entry are each refused at admission.
        Kind: boundary
        Not a type: the allowlist is hand-edited text; Allowlist.parse is its only admission.
        State: none
        Concurrency: none
        """
        for text in (
            "crates/a.rs\n",
            "crates/a.rs  #\n",
            "crates/a.rs  # one\ncrates/a.rs  # two\n",
            "crates\\a.rs  # host separator\n",
            "crates/b/  # dir\ncrates/b/c.rs  # file\n",
        ):
            with self.subTest(text=text), self.assertRaises(AllowlistError):
                Allowlist.parse(text)


if __name__ == "__main__":
    unittest.main()
