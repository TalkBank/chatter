"""Run one Cargo test target and require the selected tests to execute."""

import argparse
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from measure_authored_coverage import TestRunLog, run


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package")
    parser.add_argument("name", help="test name or libtest filter")
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("--lib", action="store_true", help="select library unit tests")
    target.add_argument("--bin", metavar="TARGET", help="select a binary's unit tests")
    target.add_argument(
        "--test", metavar="TARGET", help="select an integration test target"
    )
    parser.add_argument(
        "--exact", action="store_true", help="match the complete test name"
    )
    parser.add_argument(
        "--minimum", type=int, default=1, help="minimum number of passing tests"
    )
    args = parser.parse_args()
    if not args.name or args.name.startswith("-") or args.minimum < 1:
        parser.error("provide a test filter and a positive minimum")

    command = ["cargo", "test", "--locked", "--package", args.package]
    if args.lib:
        command.append("--lib")
    elif args.bin is not None:
        command.extend(("--bin", args.bin))
    else:
        command.extend(("--test", args.test))
    command.extend(["--", args.name])
    if args.exact:
        command.append("--exact")

    try:
        with TemporaryDirectory(prefix="chatter-focused-tests-") as folder:
            log_path = Path(folder) / "cargo.log"
            try:
                with log_path.open("x", encoding="utf-8") as log:
                    run(command, os.environ.copy(), log)
            finally:
                print(log_path.read_text(encoding="utf-8"), end="")
            TestRunLog.read(log_path).require_minimums((args.minimum,))
    except subprocess.CalledProcessError as error:
        parser.exit(1, f"focused Cargo test failed with status {error.returncode}\n")
    except (OSError, RuntimeError) as error:
        parser.exit(1, f"focused Cargo test failed: {error}\n")


if __name__ == "__main__":
    main()
