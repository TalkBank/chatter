#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
allow_dirty=()
metadata_only=false

while [[ $# -gt 0 ]]; do
    case "$1" in
        --allow-dirty) allow_dirty=(--allow-dirty) ;;
        --metadata-only) metadata_only=true ;;
        *)
            echo "usage: $0 [--allow-dirty] [--metadata-only]" >&2
            exit 1
            ;;
    esac
    shift
done

first_wave=(
    talkbank-build
    tree-sitter-talkbank
    talkbank-derive
    talkbank-model
    talkbank-cache
    talkbank-parser
    talkbank-lexer-re2c
    talkbank-parser-re2c
    talkbank-transform
    send2clan
    talkbank-llm
    talkbank-lsp
    talkbank-chatter
)

echo "==> Checking first-wave crates.io publication metadata"
uv run --locked --project "$repo_root/scripts" python - "$repo_root" "$(IFS=,; echo "${first_wave[*]}")" <<'PY'
import json
import pathlib
import subprocess
import sys

repo_root = pathlib.Path(sys.argv[1])
first_wave = sys.argv[2].split(",")

metadata = json.loads(
    subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
        cwd=repo_root,
        text=True,
    )
)

packages = {package["name"]: package for package in metadata["packages"]}
workspace_names = set(packages)
held_back = sorted(workspace_names - set(first_wave))
errors: list[str] = []


def require(condition: bool, message: str) -> None:
    if not condition:
        errors.append(message)


required_fields = ("repository", "homepage", "keywords", "categories", "readme")

for package_name in first_wave:
    package = packages.get(package_name)
    require(package is not None, f"missing first-wave package {package_name}")
    if package is None:
        continue

    require(
        package.get("publish") != [],
        f"{package_name} is marked publish = false but is in the first-wave list",
    )

    for field in required_fields:
        value = package.get(field)
        require(bool(value), f"{package_name} is missing `{field}` metadata")
        if field == "readme" and value:
            readme_path = pathlib.Path(package["manifest_path"]).parent / value
            require(readme_path.is_file(), f"{package_name} readme path does not exist: {readme_path}")

    for dependency in package["dependencies"]:
        dep_name = dependency["name"]
        dep_path = dependency.get("path")
        dep_kind = dependency.get("kind")
        if dep_path and dep_kind in (None, "build") and dep_name in workspace_names:
            require(
                dep_name in first_wave,
                f"{package_name} has a runtime/build dependency on held-back/internal crate {dep_name}",
            )

# Dev-dependency-on-unpublished-crate hazard: `cargo publish` keeps a
# dev-dependency in the published manifest whenever it carries a version
# requirement, and the registry must then resolve it at publish time.
# For first-wave crates that edge can point at a sibling that is not on
# the registry yet (talkbank-derive dev-depends on talkbank-model, the
# intentional test-only cycle) or never will be (talkbank-parser
# dev-depends on talkbank-parser-tests), which fails the publish.
# Path-only dev-dependencies (no version; metadata reports req "*") are
# stripped from the published manifest, so they are the required shape
# for EVERY first-wave dev-dependency on a workspace crate.
for package_name in first_wave:
    package = packages.get(package_name)
    if package is None:
        continue
    for dependency in package["dependencies"]:
        if (
            dependency.get("kind") == "dev"
            and dependency.get("path")
            and dependency["name"] in workspace_names
        ):
            require(
                dependency["req"] == "*",
                f"{package_name} has a VERSIONED dev-dependency on workspace crate "
                f"{dependency['name']} (req {dependency['req']}); cargo publish keeps that "
                "edge in the published manifest and it cannot resolve at publish time. "
                "Declare it path-only (no version) in the crate manifest.",
            )

for package_name in held_back:
    package = packages[package_name]
    require(
        package.get("publish") == [],
        f"{package_name} is outside the first-wave publication set and must declare publish = false",
    )

first_wave_index = {name: index for index, name in enumerate(first_wave)}
for package_name in first_wave:
    package = packages.get(package_name)
    if package is None:
        continue
    for dependency in package["dependencies"]:
        dep_name = dependency["name"]
        dep_path = dependency.get("path")
        dep_kind = dependency.get("kind")
        if dep_path and dep_kind in (None, "build") and dep_name in first_wave_index:
            require(
                first_wave_index[dep_name] < first_wave_index[package_name],
                f"first-wave order is wrong: {package_name} appears before its runtime/build dependency {dep_name}",
            )

if errors:
    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    raise SystemExit(1)

print("First-wave order:")
for package_name in first_wave:
    print(f"  - {package_name}")

print("\nHold-back packages locked behind publish = false:")
for package_name in held_back:
    print(f"  - {package_name}")

print(
    "\nNote: talkbank-build and tree-sitter-talkbank can complete `cargo publish --dry-run` before the "
    "bootstrap crates exist on crates.io. The remaining first-wave crates are validated "
    "here via metadata/readme/runtime-dependency checks; their real registry-resolution "
    "smoke test happens as the wave is published in order."
)
PY

if [[ "$metadata_only" == true ]]; then
    exit 0
fi

echo
echo "==> Checking package contents for first-wave crates"
for package_name in "${first_wave[@]}"; do
    echo "  - ${package_name}"
    package_files="$(cargo package --list -p "${package_name}" --locked "${allow_dirty[@]}")"
    if [[ "$package_name" == talkbank-transform ]]; then
        if ! printf '%s\n' "$package_files" | grep -Fx 'schema/chat-file.schema.json' >/dev/null; then
            echo "error: talkbank-transform package omits its embedded CHAT schema" >&2
            exit 1
        fi
    fi
done

echo
echo "==> Running standalone crates.io dry-runs"
for package_name in talkbank-build tree-sitter-talkbank; do
    cargo publish --dry-run -p "$package_name" --locked "${allow_dirty[@]}"
done
