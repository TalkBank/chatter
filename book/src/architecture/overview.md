# Architecture Overview

**Status:** Current
**Last modified:** {{git-dates:page}}

Chatter brings the CHAT specification examples, grammar, shared Rust model,
parsers, validation and user applications together. The tree-sitter parser is
the default; the independent re2c backend is also part of the 1.0 compatibility
work. Neither implementation defines correctness merely by accepting an input.

## Source, generation and runtime

There is no single fully generated path from prose specification to application.
Authored specs, symbol/error registries, grammar rules and handwritten semantic
validation have different owners. Generated artifacts connect them and must stay
in sync; they do not prove that every rule or construct has been covered.

The following flow shows the principal artifact boundaries, not Cargo imports:

```mermaid
flowchart TD
    S["spec/: examples and registries"] -->|"registered generators"| A["Tests, fixtures, error docs and registry artifacts"]
    G["grammar/grammar.js: grammar rules"] -->|"upstream Tree-sitter<br/>(tree-sitter-version)"| C["Generated C parser, grammar.json<br/>and node-types.json"]
    C -->|"pinned traversal generator<br/>(tsgu-revision)"| T["Typed CST views over the vendored runtime"]
    C --> P["talkbank-parser"]
    T --> P
    P --> M["talkbank-model: owned CHAT, validation and serialization"]
    R["talkbank-parser-re2c: native lexer and combinators"] --> M
    M --> W["Applications and transform workflows"]
    A -->|"finite contract checks"| W
```

The [Spec System](spec-system.md) owns the generated-artifact inventory;
[Grammar Workflow](../contributing/grammar-workflow.md) owns regeneration.
Some grammar regions are generated from registries; handwritten grammar rules
remain an explicit source, not an output reconstructed from every spec example.

Ordinary source builds consume committed generated artifacts. Regenerating
them needs both pinned producers: the upstream Tree-sitter CLI at the release
in `tree-sitter-version`, named by `TREE_SITTER_STOCK_CLI`, and the traversal
generator at `tsgu-revision`, named by `TSGU_DIR`, with the access described
in the grammar workflow. A successful ordinary build is not
proof of independent generator bootstrap, registry installation or release
qualification.

## Runtime boundaries

- `talkbank-model` owns the shared model, parser traits, validation, alignment,
  diagnostics and serialization contracts.
- `talkbank-parser` lowers tree-sitter syntax into that model.
  `talkbank-parser-re2c` uses its own native lexer/combinators and lowers into
  the same model type. Shared type does not imply identical recovery values.
  Its generated lexer and tokens are the separate `talkbank-lexer-re2c`, which
  only the re2c parser depends on, and which depends on no workspace crate:
  its tokens carry lexical facts, and the parser maps them to the model.
- `talkbank-transform` owns higher-level parsing/validation/conversion,
  transformation and runner workflows. Its default `validation-runner`
  feature adds the shared cache and channel dependencies.
- The CLI and desktop consume transform workflows. The CLI also uses the
  Tree-sitter parser directly and owns a separate SQL receipt store for
  pseudonymization; that store is not the validation cache. The LSP directly
  uses the Tree-sitter backend, model and grammar services, plus transform
  rewrite, rename and splice APIs with default features disabled. It does not
  depend on the transform runner or SQLite cache.
- `talkbank-llm` adapts the transform judgment-provider interface to HTTP for
  explicitly requested model-assisted work. Ordinary CHAT parsing/validation
  does not require a model service.

`just deps-check` enforces direct-parent boundaries in `deny.toml`, treating
unused wrapper warnings as failures. These allowlists cover the whole workspace,
the spec crates included. Parser backends remain peers in normal
code; cross-backend parity helpers and cache test support have dev-only
exceptions checked by `xtask check-dependencies` against Cargo manifest
metadata. That command also checks the separately selected LSP normal graph,
including transform features, so workspace feature unification cannot hide an
accidental runner dependency. Failed Cargo commands are errors, never evidence
that a dependency is absent.

Source-only backend matrices, including the scoped-annotation host policy,
live in `talkbank-parser-tests`. The CLI exercises backend selection and
rendered diagnostics through subprocesses. Its dependency graph reaches the
independent parser through `talkbank-transform`.

These are dependency ownership rules, not a network sandbox. The model adapter
owns `ureq`; CLI and desktop updater dependencies also use networking. The
workspace tracks current stable Rust and does not maintain older-compiler
compatibility.

These selected **normal dependency** edges come from the package manifests;
arrows point from consumer to dependency. Build/dev dependencies and other
direct edges are deliberately omitted.

```mermaid
flowchart TD
    CLI["talkbank-chatter package / chatter executable"] --> X["talkbank-transform"]
    D["chatter-desktop"] --> X
    CLI --> H["talkbank-llm"]
    H --> X
    X --> P["talkbank-parser"]
    X --> R["talkbank-parser-re2c"]
    R --> LX["talkbank-lexer-re2c"]
    X -.->|"validation-runner feature"| C["talkbank-cache"]
    X --> M["talkbank-model"]
    C --> M
    P --> M
    R --> M
    LA["chatter-languages"] --> LL["talkbank-language-audit"]
    LA --> X
    LL --> X
    L["talkbank-lsp"] --> P
    L --> M
    L --> G["tree-sitter-talkbank"]
    L -->|"default features disabled"| X
    P --> G
```

See [Crate Reference](crate-reference.md) for package names, locations and
support tooling. Dependency availability is not a promise that every package
or platform has completed publication acceptance.

## Choosing the next reference

- [Repository Architecture and Boundaries](repo-architecture.md): directory
  ownership, workspaces and which manifest to use.
- [Parser Backends](parser-backends.md): identical models and the same
  verdict, without demanding identical diagnostics or recovery.
- [Parser/Model Contracts](parser-model-contracts.md), [Parsing](parsing.md)
  and [Memory and Ownership](memory-and-ownership.md): admission, source
  revision and lifetime boundaries.
- [CHAT Model](chat-model/chat-model.md), [Alignment](alignment.md) and
  [Validation](errors-and-validation/validation.md): runtime semantics.
- [Documentation Architecture](../contributing/documentation-architecture.md):
  where handwritten and generated documentation belongs.
