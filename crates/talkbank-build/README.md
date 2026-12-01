# talkbank-build

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/crates/talkbank-build/README.md)

Small build support for deterministic fingerprints. Its one dependency is
`toml`, which reads the manifests of a binary's linked crates. It needs no Git
metadata or runtime dependency, and it works the same from an extracted
package. It offers two fingerprints, and both use the same digest.

## `SourceFingerprint::read_tree`

This is a crate's fingerprint of its own source, for cache invalidation. It
returns an opaque digest only after every file under one directory has been
read. Paths are sorted and relative to the selected directory, so relocating
identical bytes leaves the digest unchanged. Filesystem errors and symbolic
links fail the build rather than admit a partial fingerprint. Comments and
test-only source edits deliberately invalidate too.

## `BinaryIdentity`

This is a binary's build-input identity, which the build script stamps into
the executable:

```rust,ignore
fn main() -> Result<(), Box<dyn std::error::Error>> {
    talkbank_build::BinaryIdentity::for_build_script()?.emit("BUILD_HASH");
    Ok(())
}
```

The stamp is `<version>-source-<16 hex digits>`. Starting from the package's
manifest, `BinaryIdentity` follows every `path` dependency in the normal and
build tables, directly or through `workspace = true`, and target-specific
tables count too. Dev-dependencies never link and are skipped. For each crate
it reached, it hashes the package contents:

- a crate with `package.include` contributes the files that list matches,
  plus its manifest and build script;
- any other crate contributes every file except the top-level `tests`,
  `benches`, `examples` and `target` directories and hidden entries.

It also hashes the workspace root manifest, `Cargo.lock`, `rustc -vV`, the
target, profile, optimization level, debug setting and the package's enabled
features. All paths are workspace-relative. There is no clock, so identical
inputs reproduce the stamp exactly. Every input is emitted as
`cargo:rerun-if-changed`, so a change anywhere in the closure reruns the
script and moves the stamp.

Over-inclusion is deliberate. A documentation file in a linked crate counts,
and so do optional dependencies whether or not they are enabled. A spurious
difference is safe; two binaries sharing a stamp is not. Include patterns
other than a literal path or `dir/*` are refused, as is `package.exclude`
without `package.include`, because misreading either would silently drop
inputs.

A package with no workspace inheritance is its own root. A published
manifest is like this, so a registry build covers that package and its
packaged `Cargo.lock`.

## Limits

The digest is FNV-1a, which tells honest builds apart. It is not
cryptographic attestation. Neither fingerprint covers settings that Cargo does
not pass to build scripts: the profile's name and its `lto`, `codegen-units`
and `panic` values, `RUSTFLAGS`, the linker, or Cargo configuration files. The
caller must supply a stable tree, because enumeration followed by reads is not
an atomic filesystem snapshot. A successful digest is not a release or
provenance certificate, and it is not an executable checksum: installation may
re-sign the binary.
