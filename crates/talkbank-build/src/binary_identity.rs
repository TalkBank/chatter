//! The identity of everything one binary is built from.
//!
//! A binary's build script calls [`BinaryIdentity::for_build_script`] and then
//! [`BinaryIdentity::emit`]. The stamp it embeds reads
//! `<package version>-source-<16 hex digits>`, and the digest covers:
//!
//! - every workspace crate the binary links, found by following `path`
//!   dependencies (direct, or through `workspace = true`) in the normal and
//!   build dependency tables, including target-specific ones, from the
//!   stamped package's own manifest;
//! - each such crate's package contents (see `PackageContents` below);
//! - the workspace root manifest (profiles, lints, shared dependency
//!   requirements) and `Cargo.lock` (the exact version and checksum of every
//!   registry and Git dependency);
//! - the compiler (`rustc -vV`), target triple, profile, optimization level,
//!   debug setting and the stamped package's enabled features.
//!
//! The stamp is a pure function of those inputs: no clock, no absolute path, no
//! Git state. Rebuilding unchanged inputs reproduces it, and moving the
//! checkout leaves it unchanged. Each input path is also emitted as a
//! `cargo:rerun-if-changed` directive, so Cargo reruns the build script, and
//! the stamp moves, whenever any of them changes.
//!
//! # Deliberate over-inclusion
//!
//! A crate cannot tell which of its non-Rust files its build reads, so a crate
//! without `package.include` contributes every file except its test, bench and
//! example targets. A documentation edit inside a linked crate therefore
//! changes the stamp. The cost of over-inclusion is a spurious difference; the
//! cost of under-inclusion is two different binaries sharing a stamp, which is
//! the defect this module exists to remove. Optional and target-specific path
//! dependencies count whether or not this build enables them, for the same
//! reason, and `Cargo.lock` counts whole, including entries this binary does
//! not use.
//!
//! # Not covered
//!
//! Settings Cargo does not pass to build scripts: the profile's name and its
//! `lto`, `codegen-units` and `panic` values, `RUSTFLAGS`, the linker and
//! Cargo configuration files. A build wrapper that always uses one invocation
//! makes these constant. The digest is FNV-1a: it tells honest builds apart and
//! is not a defense against a crafted collision or a substitute for an artifact
//! checksum.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, error, fmt, fs, io};

use toml::{Table, Value};

use crate::{Digest, SourceFingerprint, collect_files, relative_text};

/// The build-input identity of one binary, stamped by its build script.
///
/// Constructed only by [`BinaryIdentity::for_build_script`], which reads the
/// inputs it names. The set of paths Cargo must watch is computed in the same
/// pass as the digest and travels inside this value, so the two cannot drift.
#[derive(Debug)]
pub struct BinaryIdentity {
    /// The stamped package's version, from Cargo.
    version: String,
    /// Digest of the toolchain and every input file.
    fingerprint: SourceFingerprint,
    /// Absolute paths whose change must rerun the build script.
    watched: BTreeSet<PathBuf>,
}

impl BinaryIdentity {
    /// Compute the identity of the package whose build script is running.
    ///
    /// Reads Cargo's build-script environment (`CARGO_MANIFEST_DIR`,
    /// `CARGO_PKG_VERSION`, `RUSTC`, `TARGET`, `PROFILE`, `OPT_LEVEL`, `DEBUG`,
    /// `CARGO_FEATURE_*`) and runs `$RUSTC -vV`. Any missing variable,
    /// unreadable input, unsupported manifest or failed compiler query is an
    /// error, never a partial identity.
    ///
    /// # Errors
    ///
    /// Returns [`BinaryIdentityError`] when a build-script variable is missing,
    /// an input is unreadable, the manifest is unsupported or the compiler query
    /// fails.
    pub fn for_build_script() -> Result<Self, BinaryIdentityError> {
        let package = PathBuf::from(required_env("CARGO_MANIFEST_DIR")?);
        let version = required_env("CARGO_PKG_VERSION")?;
        let toolchain = Toolchain::from_build_script_env()?;
        Self::compute(&package, version, &toolchain)
    }

    /// Hash the toolchain and the input closure of the package at `package`.
    fn compute(
        package: &Path,
        version: String,
        toolchain: &Toolchain,
    ) -> Result<Self, BinaryIdentityError> {
        let closure = InputClosure::discover(package)?;
        let mut digest = Digest::new();
        toolchain.absorb_into(&mut digest);
        for (input, path) in &closure.files {
            let bytes = fs::read(path).map_err(|source| BinaryIdentityError::io(path, source))?;
            digest.absorb(input.0.as_bytes());
            digest.absorb(&bytes);
        }
        Ok(Self {
            version,
            fingerprint: digest.finish(),
            watched: closure.watched,
        })
    }

    /// Print the Cargo directives: one `rerun-if-changed` per input, then the
    /// stamp as the compile-time environment variable `variable`.
    ///
    /// Consumes the identity: the directives are the whole of its purpose, and
    /// printing them once is what makes the rerun set and the stamp agree.
    pub fn emit(self, variable: &str) {
        for path in &self.watched {
            println!("cargo:rerun-if-changed={}", path.display());
        }
        println!("cargo:rustc-env={variable}={self}");
    }
}

impl fmt::Display for BinaryIdentity {
    /// `<version>-source-<fingerprint>`. The `-source-` label is a stable
    /// format: deployment tooling recognises it and must not read the
    /// fingerprint as a Git commit.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-source-{}", self.version, self.fingerprint)
    }
}

/// Why an identity could not be computed. Every variant fails the build.
#[derive(Debug)]
pub enum BinaryIdentityError {
    /// A variable Cargo sets for build scripts is absent or not Unicode.
    Environment {
        /// The variable's name.
        name: &'static str,
        /// What reading it returned.
        source: env::VarError,
    },
    /// An input or manifest could not be read.
    Io {
        /// The path being read.
        path: PathBuf,
        /// The underlying failure.
        source: io::Error,
    },
    /// A manifest is outside the subset of Cargo's format this module admits.
    Manifest {
        /// The manifest's path.
        path: PathBuf,
        /// What is wrong with it.
        problem: ManifestProblem,
    },
    /// The workspace has no `Cargo.lock` beside its root manifest.
    MissingLockfile {
        /// Where the lockfile was expected.
        path: PathBuf,
    },
    /// A linked crate lies outside the directory inputs are named relative to.
    OutsideRoot {
        /// The anchoring root.
        root: PathBuf,
        /// The offending path.
        path: PathBuf,
    },
    /// `$RUSTC -vV` could not be run or did not succeed.
    Toolchain {
        /// What happened.
        detail: String,
    },
}

impl BinaryIdentityError {
    fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

impl fmt::Display for BinaryIdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Environment { name, source } => {
                write!(f, "build-script variable {name}: {source}")
            }
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Manifest { path, problem } => write!(f, "{}: {problem}", path.display()),
            Self::MissingLockfile { path } => {
                write!(
                    f,
                    "no lockfile at {}; build identity needs one",
                    path.display()
                )
            }
            Self::OutsideRoot { root, path } => write!(
                f,
                "{} is outside {}, the root build inputs are named against",
                path.display(),
                root.display()
            ),
            Self::Toolchain { detail } => write!(f, "compiler query failed: {detail}"),
        }
    }
}

impl error::Error for BinaryIdentityError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Environment { source, .. } => Some(source),
            Self::Io { source, .. } => Some(source),
            Self::Manifest { .. }
            | Self::MissingLockfile { .. }
            | Self::OutsideRoot { .. }
            | Self::Toolchain { .. } => None,
        }
    }
}

/// What is wrong with one manifest.
#[derive(Debug)]
pub enum ManifestProblem {
    /// Not valid TOML.
    Unparsable(String),
    /// A crate reached as a dependency has no `[package]` table.
    MissingPackage,
    /// The manifest inherits from a workspace, but no ancestor directory
    /// holds a manifest with a `[workspace]` table.
    NoWorkspaceRoot,
    /// `package.workspace` names the root explicitly; only Cargo's default
    /// ancestor search is supported.
    ExplicitWorkspacePath,
    /// `name = { workspace = true }` with no such entry in the root's
    /// `[workspace.dependencies]`.
    UndeclaredWorkspaceDependency(String),
    /// `workspace = true` in a package that is not a workspace member.
    WorkspaceDependencyOutsideWorkspace(String),
    /// A dependency entry or table of an unexpected shape.
    MalformedDependency(String),
    /// A package field of an unexpected type.
    MalformedField(&'static str),
    /// The pre-2024 `build_dependencies` spelling, which would otherwise be
    /// skipped and leave its crates out of the identity.
    ObsoleteTableName(&'static str),
    /// A `package.include` pattern other than a literal path or `dir/*`.
    UnsupportedIncludePattern(String),
    /// `package.exclude` without `package.include`.
    ExcludeWithoutInclude,
}

impl fmt::Display for ManifestProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unparsable(message) => write!(f, "not valid TOML: {message}"),
            Self::MissingPackage => f.write_str("no [package] table"),
            Self::NoWorkspaceRoot => {
                f.write_str("inherits from a workspace, but no ancestor declares [workspace]")
            }
            Self::ExplicitWorkspacePath => {
                f.write_str("package.workspace is not supported by build identity")
            }
            Self::UndeclaredWorkspaceDependency(name) => {
                write!(f, "{name} is not in [workspace.dependencies]")
            }
            Self::WorkspaceDependencyOutsideWorkspace(name) => {
                write!(f, "{name} uses workspace = true outside a workspace")
            }
            Self::MalformedDependency(name) => write!(f, "unexpected dependency entry {name}"),
            Self::MalformedField(field) => write!(f, "unexpected value for {field}"),
            Self::ObsoleteTableName(name) => write!(f, "obsolete table name {name}"),
            Self::UnsupportedIncludePattern(pattern) => write!(
                f,
                "package.include pattern {pattern:?} is not a literal path or `dir/*`"
            ),
            Self::ExcludeWithoutInclude => {
                f.write_str("package.exclude without package.include is not supported")
            }
        }
    }
}

/// The compiler and target settings Cargo hands a build script.
///
/// A change to any of these rebuilds or separately builds the build script, so
/// each one already reruns it; folding them in makes the stamp say so.
struct Toolchain {
    /// `rustc -vV`: release, commit hash, host and LLVM version.
    rustc: String,
    /// Target triple.
    target: String,
    /// `release` or `debug`.
    profile: String,
    /// Optimization level.
    opt_level: String,
    /// Debug-information setting.
    debug: String,
    /// Enabled features of the stamped package, sorted.
    features: Vec<String>,
}

impl Toolchain {
    fn from_build_script_env() -> Result<Self, BinaryIdentityError> {
        let compiler = required_env("RUSTC")?;
        let output = Command::new(&compiler)
            .arg("-vV")
            .output()
            .map_err(|error| BinaryIdentityError::Toolchain {
                detail: format!("{compiler} -vV: {error}"),
            })?;
        if !output.status.success() {
            return Err(BinaryIdentityError::Toolchain {
                detail: format!("{compiler} -vV exited with {}", output.status),
            });
        }
        let rustc =
            String::from_utf8(output.stdout).map_err(|error| BinaryIdentityError::Toolchain {
                detail: format!("{compiler} -vV output: {error}"),
            })?;
        // Feature variables are ASCII by construction; a name that is not
        // Unicode cannot be one.
        let mut features: Vec<String> = env::vars_os()
            .filter_map(|(name, _)| name.into_string().ok())
            .filter_map(|name| name.strip_prefix("CARGO_FEATURE_").map(str::to_owned))
            .collect();
        features.sort();
        Ok(Self {
            rustc,
            target: required_env("TARGET")?,
            profile: required_env("PROFILE")?,
            opt_level: required_env("OPT_LEVEL")?,
            debug: required_env("DEBUG")?,
            features,
        })
    }

    /// Fold every setting in under a label beginning with NUL. No input path
    /// can contain NUL, so a label never coincides with a file entry.
    fn absorb_into(&self, digest: &mut Digest) {
        for (label, value) in [
            ("\0rustc", &self.rustc),
            ("\0target", &self.target),
            ("\0profile", &self.profile),
            ("\0opt-level", &self.opt_level),
            ("\0debug", &self.debug),
        ] {
            digest.absorb(label.as_bytes());
            digest.absorb(value.as_bytes());
        }
        for feature in &self.features {
            digest.absorb(b"\0feature");
            digest.absorb(feature.as_bytes());
        }
    }
}

fn required_env(name: &'static str) -> Result<String, BinaryIdentityError> {
    env::var(name).map_err(|source| BinaryIdentityError::Environment { name, source })
}

/// A build input named relative to the closure's root, with `/` separators.
///
/// Built only by [`InputClosure::hash_file`] from an absolute path under the
/// root, so a machine-specific path cannot enter the digest.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct InputPath(String);

/// Where input paths are anchored, and how `workspace = true` resolves.
enum Anchor {
    /// The package is a workspace member, or the workspace root itself.
    Workspace {
        /// The directory holding the `[workspace]` manifest.
        root: PathBuf,
        /// Its `[workspace.dependencies]` table, empty when it declares none.
        dependencies: Table,
    },
    /// A package with no workspace, such as one extracted from a registry,
    /// whose published manifest has had its inheritance resolved.
    Standalone {
        /// The package directory.
        root: PathBuf,
    },
}

impl Anchor {
    /// Cargo's own search: the package itself if it declares `[workspace]`,
    /// otherwise the nearest ancestor that does, but only when the package
    /// inherits from a workspace. A published manifest never does, so a
    /// registry build never adopts an unrelated enclosing workspace.
    fn for_package(package: &Path, manifest: &Manifest) -> Result<Self, BinaryIdentityError> {
        if manifest.package()?.contains_key("workspace") {
            return Err(manifest.problem(ManifestProblem::ExplicitWorkspacePath));
        }
        if let Some(dependencies) = manifest.workspace_dependencies()? {
            return Ok(Self::Workspace {
                root: package.to_path_buf(),
                dependencies,
            });
        }
        if !inherits_from_workspace(&manifest.table) {
            return Ok(Self::Standalone {
                root: package.to_path_buf(),
            });
        }
        for ancestor in package.ancestors().skip(1) {
            if !ancestor.join("Cargo.toml").is_file() {
                continue;
            }
            if let Some(dependencies) = Manifest::read(ancestor)?.workspace_dependencies()? {
                return Ok(Self::Workspace {
                    root: ancestor.to_path_buf(),
                    dependencies,
                });
            }
        }
        Err(manifest.problem(ManifestProblem::NoWorkspaceRoot))
    }

    fn root(&self) -> &Path {
        match self {
            Self::Workspace { root, .. } | Self::Standalone { root } => root,
        }
    }

    /// The directory a `name = { workspace = true }` dependency points at, or
    /// `None` for a registry or Git dependency (identified by `Cargo.lock`).
    fn workspace_dependency(&self, name: &str) -> Result<Option<PathBuf>, ManifestProblem> {
        match self {
            Self::Workspace { root, dependencies } => match dependencies.get(name) {
                None => Err(ManifestProblem::UndeclaredWorkspaceDependency(
                    name.to_owned(),
                )),
                Some(Value::String(_)) => Ok(None),
                Some(Value::Table(entry)) => match entry.get("path") {
                    None => Ok(None),
                    Some(Value::String(path)) => Ok(Some(root.join(path))),
                    Some(_) => Err(ManifestProblem::MalformedDependency(name.to_owned())),
                },
                Some(_) => Err(ManifestProblem::MalformedDependency(name.to_owned())),
            },
            Self::Standalone { .. } => Err(ManifestProblem::WorkspaceDependencyOutsideWorkspace(
                name.to_owned(),
            )),
        }
    }
}

/// Whether any field anywhere uses `workspace = true` inheritance.
fn inherits_from_workspace(table: &Table) -> bool {
    table.iter().any(|(key, value)| match value {
        Value::Boolean(true) => key == "workspace",
        Value::Table(inner) => inherits_from_workspace(inner),
        Value::String(_)
        | Value::Integer(_)
        | Value::Float(_)
        | Value::Boolean(false)
        | Value::Datetime(_)
        | Value::Array(_) => false,
    })
}

/// One parsed `Cargo.toml`, remembering its path for error reports.
struct Manifest {
    path: PathBuf,
    table: Table,
}

impl Manifest {
    fn read(directory: &Path) -> Result<Self, BinaryIdentityError> {
        let path = directory.join("Cargo.toml");
        let text =
            fs::read_to_string(&path).map_err(|source| BinaryIdentityError::io(&path, source))?;
        match text.parse::<Table>() {
            Ok(table) => Ok(Self { path, table }),
            Err(error) => Err(BinaryIdentityError::Manifest {
                path,
                problem: ManifestProblem::Unparsable(error.to_string()),
            }),
        }
    }

    fn problem(&self, problem: ManifestProblem) -> BinaryIdentityError {
        BinaryIdentityError::Manifest {
            path: self.path.clone(),
            problem,
        }
    }

    fn package(&self) -> Result<&Table, BinaryIdentityError> {
        match self.table.get("package") {
            Some(Value::Table(package)) => Ok(package),
            Some(_) => Err(self.problem(ManifestProblem::MalformedField("package"))),
            None => Err(self.problem(ManifestProblem::MissingPackage)),
        }
    }

    /// `Some` (possibly empty) when this manifest declares `[workspace]`.
    fn workspace_dependencies(&self) -> Result<Option<Table>, BinaryIdentityError> {
        match self.table.get("workspace") {
            None => Ok(None),
            Some(Value::Table(workspace)) => match workspace.get("dependencies") {
                None => Ok(Some(Table::new())),
                Some(Value::Table(dependencies)) => Ok(Some(dependencies.clone())),
                Some(_) => {
                    Err(self.problem(ManifestProblem::MalformedField("workspace.dependencies")))
                }
            },
            Some(_) => Err(self.problem(ManifestProblem::MalformedField("workspace"))),
        }
    }

    /// Which of this crate's files are build inputs.
    fn contents(&self) -> Result<PackageContents, BinaryIdentityError> {
        let package = self.package()?;
        let build = match package.get("build") {
            Some(Value::Boolean(false)) => BuildScript::Disabled,
            None | Some(Value::Boolean(true)) => BuildScript::Conventional,
            Some(Value::String(path)) => BuildScript::Declared(path.clone()),
            Some(_) => return Err(self.problem(ManifestProblem::MalformedField("package.build"))),
        };
        match (package.get("include"), package.get("exclude")) {
            (Some(Value::Array(items)), _) => {
                let mut patterns = Vec::with_capacity(items.len());
                for item in items {
                    let Value::String(text) = item else {
                        return Err(
                            self.problem(ManifestProblem::MalformedField("package.include"))
                        );
                    };
                    let pattern = IncludePattern::parse(text).ok_or_else(|| {
                        self.problem(ManifestProblem::UnsupportedIncludePattern(text.clone()))
                    })?;
                    patterns.push(pattern);
                }
                Ok(PackageContents::Declared { patterns, build })
            }
            (Some(_), _) => Err(self.problem(ManifestProblem::MalformedField("package.include"))),
            (None, Some(_)) => Err(self.problem(ManifestProblem::ExcludeWithoutInclude)),
            (None, None) => Ok(PackageContents::Conventional),
        }
    }

    /// Directories of every `path` dependency in the normal and build tables,
    /// target-specific tables included. Dev-dependencies never link into the
    /// binary and are skipped.
    fn path_dependencies(
        &self,
        directory: &Path,
        anchor: &Anchor,
    ) -> Result<Vec<PathBuf>, BinaryIdentityError> {
        let mut scopes = vec![&self.table];
        match self.table.get("target") {
            None => {}
            Some(Value::Table(targets)) => {
                for target in targets.values() {
                    let Value::Table(target) = target else {
                        return Err(self.problem(ManifestProblem::MalformedField("target")));
                    };
                    scopes.push(target);
                }
            }
            Some(_) => return Err(self.problem(ManifestProblem::MalformedField("target"))),
        }
        let mut found = Vec::new();
        for scope in scopes {
            if scope.contains_key("build_dependencies") {
                return Err(self.problem(ManifestProblem::ObsoleteTableName("build_dependencies")));
            }
            for kind in ["dependencies", "build-dependencies"] {
                let entries = match scope.get(kind) {
                    None => continue,
                    Some(Value::Table(entries)) => entries,
                    Some(_) => {
                        return Err(
                            self.problem(ManifestProblem::MalformedDependency(kind.to_owned()))
                        );
                    }
                };
                for (name, entry) in entries {
                    if let Some(path) = self.dependency_directory(name, entry, directory, anchor)? {
                        found.push(path);
                    }
                }
            }
        }
        Ok(found)
    }

    /// `None` for a registry or Git dependency: `Cargo.lock` identifies those.
    fn dependency_directory(
        &self,
        name: &str,
        entry: &Value,
        directory: &Path,
        anchor: &Anchor,
    ) -> Result<Option<PathBuf>, BinaryIdentityError> {
        let malformed = || self.problem(ManifestProblem::MalformedDependency(name.to_owned()));
        match entry {
            Value::String(_) => Ok(None),
            Value::Table(entry) => match (entry.get("workspace"), entry.get("path")) {
                (Some(Value::Boolean(true)), None) => anchor
                    .workspace_dependency(name)
                    .map_err(|problem| self.problem(problem)),
                (None, Some(Value::String(path))) => Ok(Some(directory.join(path))),
                (None, None) => Ok(None),
                _ => Err(malformed()),
            },
            Value::Integer(_)
            | Value::Float(_)
            | Value::Boolean(_)
            | Value::Datetime(_)
            | Value::Array(_) => Err(malformed()),
        }
    }
}

/// Which files of a crate are its build inputs.
enum PackageContents {
    /// The manifest lists them in `package.include`, the same list that
    /// decides what the crate publishes, plus the manifest and build script.
    Declared {
        patterns: Vec<IncludePattern>,
        build: BuildScript,
    },
    /// No list: every file in the crate directory except the `tests`,
    /// `benches`, `examples` and `target` directories and hidden entries at
    /// its top level. Those directories hold targets that never link into a
    /// library or binary, or build output.
    Conventional,
}

/// Top-level directories a conventional crate never links into a library or
/// binary: Cargo's auto-discovered test, bench and example targets, and build
/// output.
const UNLINKED_DIRECTORIES: [&str; 4] = ["tests", "benches", "examples", "target"];

/// Where a declared-contents crate's build script is.
enum BuildScript {
    /// `build.rs` at the crate root, if present.
    Conventional,
    /// `package.build = false`.
    Disabled,
    /// `package.build = "<path>"`.
    Declared(String),
}

/// The admitted subset of Cargo's gitignore-style include patterns.
enum IncludePattern {
    /// A literal file or directory, relative to the crate.
    Literal(String),
    /// `dir/*` or `dir/**`: everything under `dir`.
    Tree(String),
}

impl IncludePattern {
    /// `None` for any other shape, which the caller reports rather than
    /// guesses at: a misread pattern would silently drop inputs.
    fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('/').unwrap_or(text);
        let (body, tree) = match text.strip_suffix("/**") {
            Some(body) => (body, true),
            None => match text.strip_suffix("/*") {
                Some(body) => (body, true),
                None => (text, false),
            },
        };
        let literal = !body.is_empty()
            && !body.contains(['*', '?', '[', ']', '!', '\\'])
            && body
                .split('/')
                .all(|component| !matches!(component, "" | "." | ".."));
        match (literal, tree) {
            (false, _) => None,
            (true, true) => Some(Self::Tree(body.to_owned())),
            (true, false) => Some(Self::Literal(body.to_owned())),
        }
    }
}

/// Every input file of one binary, and every path Cargo must watch for it.
struct InputClosure {
    /// Canonical root that input paths are named against.
    root: PathBuf,
    /// Relative name to absolute path, sorted by name.
    files: BTreeMap<InputPath, PathBuf>,
    /// Absolute files and directories to emit as `rerun-if-changed`.
    watched: BTreeSet<PathBuf>,
}

impl InputClosure {
    /// Walk the path-dependency graph from `package`, admitting each crate once.
    fn discover(package: &Path) -> Result<Self, BinaryIdentityError> {
        let package = canonical(package)?;
        let manifest = Manifest::read(&package)?;
        let anchor = Anchor::for_package(&package, &manifest)?;
        let mut closure = Self {
            root: anchor.root().to_path_buf(),
            files: BTreeMap::new(),
            watched: BTreeSet::new(),
        };
        closure.admit_workspace_files(&anchor)?;
        let mut visited = BTreeSet::from([package.clone()]);
        let mut pending = VecDeque::from([(package, manifest)]);
        while let Some((directory, manifest)) = pending.pop_front() {
            closure.admit_crate(&directory, &manifest)?;
            for dependency in manifest.path_dependencies(&directory, &anchor)? {
                let dependency = canonical(&dependency)?;
                if visited.insert(dependency.clone()) {
                    let dependency_manifest = Manifest::read(&dependency)?;
                    pending.push_back((dependency, dependency_manifest));
                }
            }
        }
        Ok(closure)
    }

    /// The lockfile, and the root manifest when it is a workspace's.
    fn admit_workspace_files(&mut self, anchor: &Anchor) -> Result<(), BinaryIdentityError> {
        let root = anchor.root();
        match anchor {
            Anchor::Workspace { .. } => self.admit_file(&root.join("Cargo.toml"))?,
            // A standalone package's manifest is admitted with its crate.
            Anchor::Standalone { .. } => {}
        }
        let lockfile = root.join("Cargo.lock");
        if !lockfile.is_file() {
            return Err(BinaryIdentityError::MissingLockfile { path: lockfile });
        }
        self.admit_file(&lockfile)
    }

    fn admit_crate(
        &mut self,
        directory: &Path,
        manifest: &Manifest,
    ) -> Result<(), BinaryIdentityError> {
        match manifest.contents()? {
            PackageContents::Declared { patterns, build } => {
                self.admit_file(&manifest.path)?;
                let build = match build {
                    BuildScript::Conventional => Some("build.rs".to_owned()),
                    BuildScript::Disabled => None,
                    BuildScript::Declared(path) => Some(path),
                };
                // A pattern or build script that matches nothing contributes
                // nothing, exactly as it publishes nothing.
                for (relative, tree) in
                    build
                        .into_iter()
                        .map(|path| (path, false))
                        .chain(patterns.into_iter().map(|pattern| match pattern {
                            IncludePattern::Literal(path) => (path, false),
                            IncludePattern::Tree(path) => (path, true),
                        }))
                {
                    let path = directory.join(relative);
                    match (fs::symlink_metadata(&path), tree) {
                        (Err(error), _) if error.kind() == io::ErrorKind::NotFound => {}
                        (Err(error), _) => return Err(BinaryIdentityError::io(&path, error)),
                        (Ok(metadata), _) if metadata.is_dir() => self.admit_tree(&path)?,
                        // `dir/*` naming a file matches nothing under it.
                        (Ok(_), true) => {}
                        (Ok(_), false) => self.admit_file(&path)?,
                    }
                }
                Ok(())
            }
            PackageContents::Conventional => {
                let entries = fs::read_dir(directory)
                    .map_err(|error| BinaryIdentityError::io(directory, error))?;
                for entry in entries {
                    let entry = entry.map_err(|error| BinaryIdentityError::io(directory, error))?;
                    let path = entry.path();
                    let kind = entry
                        .file_type()
                        .map_err(|error| BinaryIdentityError::io(&path, error))?;
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if name.starts_with('.') {
                        continue;
                    }
                    if kind.is_dir() {
                        if !UNLINKED_DIRECTORIES.contains(&name.as_ref()) {
                            self.admit_tree(&path)?;
                        }
                    } else {
                        // `admit_file` rejects anything that is not a
                        // regular file, symbolic links included.
                        self.admit_file(&path)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// Admit one file and watch it individually.
    fn admit_file(&mut self, path: &Path) -> Result<(), BinaryIdentityError> {
        self.hash_file(path)?;
        self.watched.insert(path.to_path_buf());
        Ok(())
    }

    /// Add one regular file under the root to the digest, without a watch of
    /// its own: a single file, or a member of a watched tree.
    fn hash_file(&mut self, path: &Path) -> Result<(), BinaryIdentityError> {
        let metadata =
            fs::symlink_metadata(path).map_err(|error| BinaryIdentityError::io(path, error))?;
        if !metadata.is_file() {
            return Err(BinaryIdentityError::io(
                path,
                io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"),
            ));
        }
        if !path.starts_with(&self.root) {
            return Err(BinaryIdentityError::OutsideRoot {
                root: self.root.clone(),
                path: path.to_path_buf(),
            });
        }
        let name = InputPath(
            relative_text(&self.root, path)
                .map_err(|error| BinaryIdentityError::io(path, error))?,
        );
        self.files.insert(name, path.to_path_buf());
        Ok(())
    }

    /// Admit every file under `directory` and watch the directory once.
    fn admit_tree(&mut self, directory: &Path) -> Result<(), BinaryIdentityError> {
        let mut files = Vec::new();
        collect_files(directory, &mut files)
            .map_err(|error| BinaryIdentityError::io(directory, error))?;
        for file in files {
            self.hash_file(&file)?;
        }
        // One directory directive: Cargo rescans it recursively, so edits,
        // additions and removals anywhere under it are all noticed.
        self.watched.insert(directory.to_path_buf());
        Ok(())
    }
}

fn canonical(path: &Path) -> Result<PathBuf, BinaryIdentityError> {
    dunce::canonicalize(path).map_err(|error| BinaryIdentityError::io(path, error))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn error::Error>>;

    fn toolchain() -> Toolchain {
        Toolchain {
            rustc: "rustc 1.0.0 (0000000 2000-01-01)\nhost: test\n".to_owned(),
            target: "test-target".to_owned(),
            profile: "release".to_owned(),
            opt_level: "3".to_owned(),
            debug: "false".to_owned(),
            features: Vec::new(),
        }
    }

    fn write(root: &Path, relative: &str, text: &str) -> io::Result<()> {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text)
    }

    /// A workspace whose `app` links `lib` (through `[workspace.dependencies]`)
    /// and builds with `grammar` (declared contents), and whose `other` is a
    /// dev-dependency only.
    fn workspace(root: &Path) -> io::Result<()> {
        write(
            root,
            "Cargo.toml",
            "[workspace]\nmembers = [\"app\", \"lib\", \"grammar\", \"other\"]\n\
             [workspace.package]\nversion = \"1.2.3\"\n\
             [workspace.dependencies]\nlib = { path = \"lib\" }\n\
             grammar = { path = \"grammar\", version = \"0.1.0\" }\nserde = \"1\"\n",
        )?;
        write(root, "Cargo.lock", "version = 4\n")?;
        write(
            root,
            "app/Cargo.toml",
            "[package]\nname = \"app\"\nversion.workspace = true\n\
             [dependencies]\nlib = { workspace = true }\nserde = { workspace = true }\n\
             [build-dependencies]\ngrammar = { workspace = true }\n\
             [dev-dependencies]\nother = { path = \"../other\" }\n",
        )?;
        write(root, "app/build.rs", "fn main() {}\n")?;
        write(root, "app/src/main.rs", "fn main() {}\n")?;
        write(root, "app/tests/cli.rs", "#[test] fn cli() {}\n")?;
        write(root, "lib/Cargo.toml", "[package]\nname = \"lib\"\n")?;
        write(root, "lib/src/lib.rs", "pub fn f() {}\n")?;
        write(root, "lib/data/table.json", "[]\n")?;
        write(root, "lib/benches/b.rs", "fn main() {}\n")?;
        write(root, "lib/.hidden", "editor state\n")?;
        write(
            root,
            "grammar/Cargo.toml",
            "[package]\nname = \"grammar\"\nbuild = \"bindings/build.rs\"\n\
             include = [\"bindings/*\", \"src/*\", \"/LICENSE\"]\n",
        )?;
        write(root, "grammar/bindings/build.rs", "fn main() {}\n")?;
        write(root, "grammar/src/parser.c", "int parse(void);\n")?;
        write(root, "grammar/LICENSE", "license\n")?;
        write(
            root,
            "grammar/node_modules/pkg/index.js",
            "module.exports = 1;\n",
        )?;
        write(root, "other/Cargo.toml", "[package]\nname = \"other\"\n")?;
        write(root, "other/src/lib.rs", "pub fn g() {}\n")
    }

    fn stamp(root: &Path) -> Result<String, BinaryIdentityError> {
        BinaryIdentity::compute(&root.join("app"), "1.2.3".to_owned(), &toolchain())
            .map(|identity| identity.to_string())
    }

    // Test concurrency talkbank-build-binary-identity-isolation: all filesystem roots are unique
    // and retained until hashing completes. Tests inject captured Toolchain values and never alter
    // Cargo environment or invoke a compiler subprocess.

    // Test state talkbank-build-binary-identity-state: each source contract owns temporary Cargo-
    // shaped directories and files because actual discovery reading mutation and watch selection
    // are observed. Toolchain decision rows use pure Digest values and one focused source
    // integration.

    /// Guards: Equivalent owned source trees retain a relocatable versioned stamp shape.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits linked manifests sources and declared data before
    ///   `BinaryIdentity` computes the actual source stamp. Toolchain field hashing uses pure typed
    ///   values, retaining one real source-adapter comparison. The two actual temporary workspaces
    ///   must produce equal stamps with the explicit version-source prefix and sixteen hexadecimal
    ///   fingerprint characters.
    /// State: [talkbank-build-binary-identity-state]
    /// Concurrency: [talkbank-build-binary-identity-isolation]
    #[test]
    fn stamp_is_deterministic_relocatable_and_clock_free() -> TestResult {
        let first = tempfile::tempdir()?;
        let second = tempfile::tempdir()?;
        workspace(first.path())?;
        workspace(second.path())?;
        let stamp_text = stamp(first.path())?;
        assert_eq!(stamp_text, stamp(second.path())?);
        let fingerprint = stamp_text
            .strip_prefix("1.2.3-source-")
            .ok_or("stamp keeps its version and source label")?;
        assert_eq!(fingerprint.len(), 16);
        assert!(fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()));
        Ok(())
    }

    /// Guards: Linked manifest lock source build grammar and declared data edits change the binary
    ///   identity.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits linked manifests sources and declared data before
    ///   `BinaryIdentity` computes the actual source stamp. Toolchain field hashing uses pure typed
    ///   values, retaining one real source-adapter comparison. Every actual listed file mutation
    ///   and restoration must change then restore its stamp, and adding a source file must change
    ///   it.
    /// State: [talkbank-build-binary-identity-state]
    /// Concurrency: [talkbank-build-binary-identity-isolation]
    #[test]
    fn every_linked_input_moves_the_stamp_and_restoring_it_returns() -> TestResult {
        let root = tempfile::tempdir()?;
        workspace(root.path())?;
        let before = stamp(root.path())?;
        for relative in [
            "Cargo.toml",
            "Cargo.lock",
            "app/Cargo.toml",
            "app/build.rs",
            "app/src/main.rs",
            "lib/Cargo.toml",
            "lib/src/lib.rs",
            "lib/data/table.json",
            "grammar/Cargo.toml",
            "grammar/bindings/build.rs",
            "grammar/src/parser.c",
            "grammar/LICENSE",
        ] {
            let path = root.path().join(relative);
            let original = fs::read_to_string(&path)?;
            fs::write(&path, format!("{original}# edited\n"))?;
            assert_ne!(
                before,
                stamp(root.path())?,
                "{relative} must move the stamp"
            );
            fs::write(&path, original)?;
            assert_eq!(
                before,
                stamp(root.path())?,
                "restoring {relative} must restore it"
            );
        }
        write(root.path(), "lib/src/new.rs", "pub fn h() {}\n")?;
        assert_ne!(before, stamp(root.path())?, "an added source file moves it");
        Ok(())
    }

    /// Guards: Unlinked tests benches hidden vendor and unrelated-crate files do not affect the
    ///   binary stamp.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits linked manifests sources and declared data before
    ///   `BinaryIdentity` computes the actual source stamp. Toolchain field hashing uses pure typed
    ///   values, retaining one real source-adapter comparison. Actual mutations of the six excluded
    ///   paths must retain the original source identity.
    /// State: [talkbank-build-binary-identity-state]
    /// Concurrency: [talkbank-build-binary-identity-isolation]
    #[test]
    fn unlinked_files_leave_the_stamp_alone() -> TestResult {
        let root = tempfile::tempdir()?;
        workspace(root.path())?;
        let before = stamp(root.path())?;
        for relative in [
            "app/tests/cli.rs",
            "lib/benches/b.rs",
            "lib/.hidden",
            "grammar/node_modules/pkg/index.js",
            "other/src/lib.rs",
            "other/Cargo.toml",
        ] {
            let path = root.path().join(relative);
            let original = fs::read_to_string(&path)?;
            fs::write(&path, format!("{original}# edited\n"))?;
            assert_eq!(
                before,
                stamp(root.path())?,
                "{relative} must not move the stamp"
            );
        }
        Ok(())
    }

    /// Guards: Each captured toolchain dimension contributes to binary identity.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits linked manifests sources and declared data before
    ///   `BinaryIdentity` computes the actual source stamp. Toolchain field hashing uses pure typed
    ///   values, retaining one real source-adapter comparison. Pure compiler target profile
    ///   optimization debug and feature mutations must change their absorbed fingerprint, and one
    ///   real target mutation must change the actual source stamp.
    /// State: [talkbank-build-binary-identity-state]
    /// Concurrency: [talkbank-build-binary-identity-isolation]
    #[test]
    fn toolchain_settings_move_the_stamp() -> TestResult {
        let root = tempfile::tempdir()?;
        workspace(root.path())?;
        let package = root.path().join("app");
        let fingerprint = |toolchain: &Toolchain| {
            let mut digest = Digest::new();
            toolchain.absorb_into(&mut digest);
            digest.finish()
        };
        let before_fields = fingerprint(&toolchain());
        let before = stamp(root.path())?;
        let variants: [fn(&mut Toolchain); 6] = [
            |t| t.rustc.push_str("LLVM version: 99\n"),
            |t| t.target = "other-target".to_owned(),
            |t| t.profile = "debug".to_owned(),
            |t| t.opt_level = "0".to_owned(),
            |t| t.debug = "true".to_owned(),
            |t| t.features.push("EXTRA".to_owned()),
        ];
        for change in variants {
            let mut changed = toolchain();
            change(&mut changed);
            assert_ne!(before_fields, fingerprint(&changed));
        }
        // One real source adapter connects the pure field matrix to the stamp.
        let mut changed = toolchain();
        changed.target = "other-target".to_owned();
        let identity = BinaryIdentity::compute(&package, "1.2.3".to_owned(), &changed)?;
        assert_ne!(before, identity.to_string());
        Ok(())
    }

    /// Guards: Build-script watch receipts retain the linked dependency closure.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits linked manifests sources and declared data before
    ///   `BinaryIdentity` computes the actual source stamp. Toolchain field hashing uses pure typed
    ///   values, retaining one real source-adapter comparison. The actual admitted workspace must
    ///   watch lock manifests linked sources data and grammar while excluding tests unrelated
    ///   crates and vendored nodes.
    /// State: [talkbank-build-binary-identity-state]
    /// Concurrency: [talkbank-build-binary-identity-isolation]
    #[test]
    fn watched_paths_cover_linked_inputs_only() -> TestResult {
        let root = tempfile::tempdir()?;
        workspace(root.path())?;
        let identity =
            BinaryIdentity::compute(&root.path().join("app"), "1.2.3".to_owned(), &toolchain())?;
        let canonical_root = dunce::canonicalize(root.path())?;
        for relative in [
            "Cargo.lock",
            "Cargo.toml",
            "lib/src",
            "lib/data",
            "grammar/src",
            "app/build.rs",
        ] {
            assert!(
                identity.watched.contains(&canonical_root.join(relative)),
                "{relative} must be watched"
            );
        }
        for relative in ["app/tests", "other/src", "grammar/node_modules"] {
            assert!(!identity.watched.contains(&canonical_root.join(relative)));
        }
        Ok(())
    }

    /// Guards: A standalone Cargo package acquires its own complete source identity.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits linked manifests sources and declared data before
    ///   `BinaryIdentity` computes the actual source stamp. Toolchain field hashing uses pure typed
    ///   values, retaining one real source-adapter comparison. The actual package manifest lock and
    ///   main source must produce its versioned source stamp without a workspace wrapper.
    /// State: [talkbank-build-binary-identity-state]
    /// Concurrency: [talkbank-build-binary-identity-isolation]
    #[test]
    fn a_standalone_package_is_its_own_root() -> TestResult {
        let root = tempfile::tempdir()?;
        write(
            root.path(),
            "Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"1.2.3\"\n[dependencies]\nserde = \"1\"\n",
        )?;
        write(root.path(), "Cargo.lock", "version = 4\n")?;
        write(root.path(), "src/main.rs", "fn main() {}\n")?;
        let identity = BinaryIdentity::compute(root.path(), "1.2.3".to_owned(), &toolchain())?;
        assert!(identity.to_string().starts_with("1.2.3-source-"));
        Ok(())
    }

    /// Guards: Incomplete or unsupported build shapes refuse identity computation.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits linked manifests sources and declared data before
    ///   `BinaryIdentity` computes the actual source stamp. Toolchain field hashing uses pure typed
    ///   values, retaining one real source-adapter comparison. The actual missing lock unsupported
    ///   include undeclared workspace dependency and orphan inherited package must retain their
    ///   specific typed admission failures.
    /// State: [talkbank-build-binary-identity-state]
    /// Concurrency: [talkbank-build-binary-identity-isolation]
    #[test]
    fn unadmitted_shapes_fail_instead_of_dropping_inputs() -> TestResult {
        let missing_lock = tempfile::tempdir()?;
        workspace(missing_lock.path())?;
        fs::remove_file(missing_lock.path().join("Cargo.lock"))?;
        assert!(matches!(
            stamp(missing_lock.path()),
            Err(BinaryIdentityError::MissingLockfile { .. })
        ));

        let glob = tempfile::tempdir()?;
        workspace(glob.path())?;
        write(
            glob.path(),
            "grammar/Cargo.toml",
            "[package]\nname = \"grammar\"\ninclude = [\"src/**/*.c\"]\n",
        )?;
        assert!(matches!(
            stamp(glob.path()),
            Err(BinaryIdentityError::Manifest {
                problem: ManifestProblem::UnsupportedIncludePattern(_),
                ..
            })
        ));

        let undeclared = tempfile::tempdir()?;
        workspace(undeclared.path())?;
        let app = undeclared.path().join("app/Cargo.toml");
        let text = fs::read_to_string(&app)?;
        fs::write(
            &app,
            text.replace(
                "serde = { workspace = true }",
                "absent = { workspace = true }",
            ),
        )?;
        assert!(matches!(
            stamp(undeclared.path()),
            Err(BinaryIdentityError::Manifest {
                problem: ManifestProblem::UndeclaredWorkspaceDependency(_),
                ..
            })
        ));

        let orphan = tempfile::tempdir()?;
        write(
            orphan.path(),
            "app/Cargo.toml",
            "[package]\nname = \"app\"\nversion.workspace = true\n",
        )?;
        write(orphan.path(), "app/Cargo.lock", "version = 4\n")?;
        assert!(matches!(
            BinaryIdentity::compute(&orphan.path().join("app"), "1".to_owned(), &toolchain()),
            Err(BinaryIdentityError::Manifest {
                problem: ManifestProblem::NoWorkspaceRoot,
                ..
            })
        ));
        Ok(())
    }

    /// Guards: Binary-source include admission accepts supported literal/tree shapes and refuses
    ///   ambiguous patterns.
    /// Kind: boundary
    /// Not a type: `InputClosure` privately admits the linked Cargo workspace and explicit include
    ///   patterns. Digest consumes labeled inputs into a finished fingerprint, while `BinaryIdentity`
    ///   retains the resulting stamp and its watched-input receipt. The actual LICENSE src-star
    ///   queries-double-star spellings must select their closed variants while glob negation parent
    ///   empty and bracket patterns refuse.
    /// State: none
    /// Concurrency: none
    #[test]
    fn include_patterns_admit_literals_and_trees_only() {
        assert!(
            matches!(IncludePattern::parse("/LICENSE"), Some(IncludePattern::Literal(p)) if p == "LICENSE")
        );
        assert!(
            matches!(IncludePattern::parse("src/*"), Some(IncludePattern::Tree(p)) if p == "src")
        );
        assert!(
            matches!(IncludePattern::parse("queries/**"), Some(IncludePattern::Tree(p)) if p == "queries")
        );
        for rejected in [
            "*.rs", "src/*.c", "!src", "../src", "src//x", "", "/", "a/[b]",
        ] {
            assert!(IncludePattern::parse(rejected).is_none(), "{rejected:?}");
        }
    }
}
