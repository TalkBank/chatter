#![cfg_attr(docsrs, feature(doc_cfg, doc_auto_cfg))]
#![deny(missing_docs)]
//! Procedural derive macros for the TalkBank CHAT data model.
//!
//! This crate centralizes derive-time code generation so model crates can keep
//! runtime implementations small and consistent. It eliminates boilerplate that
//! would otherwise need manual maintenance across the dozens of AST types in
//! `talkbank_model`.
//!
//! # Provided macros
//!
//! | Macro | Trait generated | Purpose |
//! |-------|----------------|---------|
//! | `#[derive(SemanticEq)]` | `SemanticEq` + `SemanticDiff` | Compare AST nodes ignoring spans and metadata |
//! | `#[derive(SpanShift)]` | `SpanShift` | Translate document spans through a checked map |
//! | `#[derive(ValidationTagged)]` | `ValidationTagged` | Map enum variants to `ValidationTag::{Clean,Warning,Error}` |
//! | `#[error_code_enum]` | (attribute) | Generate exact code parsing, ordered enumeration, enforcement and serde glue |
//!
//! # Contract with consuming crates
//!
//! Generated impls target paths under `crate::model` and `talkbank_model`.
//! This is intentional for the TalkBank workspace, where the derives are used
//! by `talkbank-model` and sibling crates with that shared layout.
//!
//! # Examples
//!
//! ## `SemanticEq` -- ignore span fields in equality checks
//!
//! The tree-sitter and direct parsers produce different byte spans for the same
//! input. `SemanticEq` lets equivalence tests compare only the linguistic content:
//!
//! ```ignore
//! use talkbank_derive::SemanticEq;
//!
//! #[derive(SemanticEq)]
//! struct Word {
//!     pub text: String,
//!     pub category: Option<WordCategory>,
//!     #[semantic_eq(skip)]
//!     pub span: Span,  // ignored during comparison
//! }
//!
//! // Also generates `SemanticDiff` for structured diff output:
//! // word_a.semantic_diff(&word_b) -> Vec<Difference>
//! ```
//!
//! ## `SpanShift` -- adjust spans after source edits
//!
//! When an edit inserts or removes bytes from a CHAT file, all spans after
//! the edit point must be shifted. `SpanShift` recurses into nested fields:
//!
//! ```ignore
//! use talkbank_derive::SpanShift;
//!
//! #[derive(SpanShift)]
//! struct Utterance {
//!     pub span: Span,
//!     pub words: Vec<Word>,        // recursively shifted
//!     pub dependent_tiers: Vec<DependentTier>,
//!     #[span_shift(skip)]
//!     pub cached_hash: u64,        // not shifted
//! }
//! ```
//!
//! ## `ValidationTagged` -- classify enum variants for validation
//!
//! Validation code often needs to know whether a resolved enum state is
//! clean, a warning, or an error. The derive uses naming conventions with
//! explicit overrides:
//!
//! ```ignore
//! use talkbank_derive::ValidationTagged;
//!
//! #[derive(ValidationTagged)]
//! enum LanguageResolution {
//!     Single(LanguageCode),           // -> Clean (default)
//!     Multiple(Vec<LanguageCode>),    // -> Clean (default)
//!     Ambiguous(Vec<LanguageCode>),   // -> Clean (default)
//!     #[validation_tag(error)]
//!     Unresolved,                     // -> Error (explicit override)
//! }
//!
//! // Convention-based detection also works:
//! #[derive(ValidationTagged)]
//! enum ParseState {
//!     Clean,              // -> Clean (default)
//!     ParseError,         // -> Error (suffix "Error")
//!     DeferredWarning,    // -> Warning (suffix "Warning")
//! }
//! ```
//!
//! ## `error_code_enum` -- error code string/serde/display glue
//!
//! Annotate each variant with `#[code("E###")]` to get serde rename
//! attributes, `as_str()`, `parse_exact()`, `Display`, and `documentation_url()`
//! from a single source of truth:
//!
//! ```rust
//! use talkbank_derive::error_code_enum;
//!
//! #[error_code_enum]
//! pub enum ErrorCode {
//!     #[code("E001")]
//!     InternalError,
//!     #[code("E101")]
//!     InvalidLineFormat,
//!     #[code("E201")]
//!     MissingBeginHeader,
//!     #[code("E999")]
//!     UnknownError,
//! }
//!
//! // Generated methods:
//! // ErrorCode::InternalError.as_str()           -> "E001"
//! // ErrorCode::parse_exact("E101")              -> Some(ErrorCode::InvalidLineFormat)
//! // format!("{}", ErrorCode::MissingBeginHeader) -> "E201"
//! // The page in the repository at this release's tag:
//! // <repository>/blob/v<version>/docs/errors/E001.md
//! assert!(ErrorCode::InternalError.documentation_url().ends_with("/docs/errors/E001.md"));
//! ```
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use proc_macro::TokenStream;
use quote::quote;
use syn::{DeriveInput, parse_macro_input};

mod bindings;
mod error_code_enum;
mod field_plan;
mod helpers;
mod metadata;
mod model_docs;
mod registry;
mod semantic_diff;
mod semantic_eq;
mod span_shift;
mod validation_tagged;

/// Derive macro for the `SemanticEq` trait (defined in `talkbank_model::model`).
///
/// Generates a field-by-field semantic equality check. By default all fields are
/// compared. Mark fields with `#[semantic_eq(skip)]` to exclude them -- typically
/// `span`, `parse_health`, or other runtime metadata that differs between parsers.
/// The field-only control accepts exactly one `skip` identifier; malformed,
/// duplicate or misplaced annotations are compile errors.
///
/// Also emits the companion `SemanticDiff` implementation so both equality and
/// structured diffing stay in lock-step. `SemanticDiff` produces a `Vec<Difference>`
/// describing which fields diverged, useful for diagnosing parser equivalence failures.
///
/// Works on structs and enums. For enums, variants are compared by discriminant
/// first, then by payload fields.
///
/// # Attributes
///
/// - `#[semantic_eq(skip)]` -- exclude a field from comparison (and from diff output).
///
/// # Example
///
/// ```ignore
/// use talkbank_derive::SemanticEq;
///
/// #[derive(SemanticEq)]
/// struct Word {
///     pub text: String,
///     pub category: Option<WordCategory>,
///     #[semantic_eq(skip)]
///     pub span: Span,              // ignored: differs between parsers
///     #[semantic_eq(skip)]
///     pub parse_health: ParseHealth, // ignored: runtime metadata
/// }
///
/// let a = Word { text: "hello".into(), category: None, span: Span::new(0, 5), .. };
/// let b = Word { text: "hello".into(), category: None, span: Span::new(10, 15), .. };
/// assert!(a.semantic_eq(&b)); // spans differ but semantic content matches
/// ```
#[proc_macro_derive(SemanticEq, attributes(semantic_eq))]
pub fn derive_semantic_eq(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let input = match field_plan::InputPlan::<field_plan::Semantic>::admit(input) {
        Ok(input) => input,
        Err(error) => return error.to_compile_error().into(),
    };

    let semantic_eq_impl = semantic_eq::impl_semantic_eq(&input);
    let semantic_diff_impl = semantic_diff::impl_semantic_diff(&input);

    let expanded = quote! {
        #semantic_eq_impl
        #semantic_diff_impl
    };

    TokenStream::from(expanded)
}

/// Derive macro for the `SpanShift` trait (defined in `talkbank_model`).
///
/// Generates the in-place `shift_spans`, which recursively applies a
/// fallible span translation to every participating field where it lies:
/// nothing is moved or rebuilt, and skipped fields are not touched. Callers
/// reach it only through the trait's consuming `try_map_spans`, which returns
/// no partial model on failure. It does not require `Clone`.
/// Fragment rebasing uses it, so out-of-source spans cannot be clamped into
/// success; any other span movement is a closure over the same map.
///
/// Use `#[span_shift(skip)]` to exclude fields that should not be shifted
/// (e.g., cached hashes, indices into external data).
/// The field-only control accepts exactly one `skip` identifier; malformed,
/// duplicate or misplaced annotations are compile errors.
///
/// Works on structs and enums. For container types (`Vec<T>`, `Option<T>`),
/// the generated code recurses into each element.
/// Inferred type-parameter bounds come from participating field types;
/// a parameter used only in skipped fields needs no `SpanShift` implementation.
/// Opaque type macros conservatively retain bounds on all type parameters.
///
/// # Attributes
///
/// - `#[span_shift(skip)]` -- exclude a field from span shifting.
///
/// # Example
///
/// ```ignore
/// use talkbank_derive::SpanShift;
///
/// #[derive(SpanShift)]
/// struct Utterance {
///     pub span: Span,
///     pub words: Vec<Word>,          // recursively shifted
///     pub dependent_tiers: Vec<DependentTier>,
///     #[span_shift(skip)]
///     pub cached_hash: u64,          // not shifted
/// }
///
/// // Every span 10 bytes later:
/// let moved = utterance.try_map_spans(&mut |span| {
///     Ok::<_, std::convert::Infallible>(Span::new(span.start() + 10, span.end() + 10))
/// });
/// ```
#[proc_macro_derive(SpanShift, attributes(span_shift))]
pub fn derive_span_shift(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let input = match field_plan::InputPlan::<field_plan::Shift>::admit(input) {
        Ok(input) => input,
        Err(error) => return error.to_compile_error().into(),
    };
    let expanded = span_shift::impl_span_shift(&input);
    TokenStream::from(expanded)
}

/// Derive macro for the `ValidationTagged` trait (defined in `talkbank_model::model`).
///
/// Generates `fn validation_tag(&self) -> ValidationTag` for enums, mapping each
/// variant to one of `ValidationTag::Clean`, `ValidationTag::Warning`, or
/// `ValidationTag::Error`. Validation code uses this to decide whether a resolved
/// state needs an error/warning diagnostic.
/// `validation_tag` is variant-only; malformed, duplicate or misplaced
/// annotations are compile errors. Payloads acquire no additional trait bounds.
///
/// # Resolution order
///
/// 1. **Explicit annotation** -- `#[validation_tag(error)]`, `#[validation_tag(warning)]`,
///    or `#[validation_tag(clean)]` on the variant.
/// 2. **Naming convention** -- variants whose name ends in `Error` map to
///    `ValidationTag::Error`; those ending in `Warning` map to `ValidationTag::Warning`.
/// 3. **Default** -- `ValidationTag::Clean`.
///
/// # Example
///
/// ```ignore
/// use talkbank_derive::ValidationTagged;
///
/// #[derive(ValidationTagged)]
/// enum LanguageResolution {
///     Single(LanguageCode),           // -> Clean (default)
///     Multiple(Vec<LanguageCode>),    // -> Clean (default)
///     #[validation_tag(error)]
///     Unresolved,                     // -> Error (explicit)
/// }
///
/// #[derive(ValidationTagged)]
/// enum ParseState {
///     Clean,              // -> Clean (default)
///     ParseError,         // -> Error (suffix "Error")
///     DeferredWarning,    // -> Warning (suffix "Warning")
///     #[validation_tag(error)]
///     ExplicitProblem,    // -> Error (explicit override)
/// }
///
/// assert!(ParseState::ParseError.is_validation_error());
/// assert!(ParseState::DeferredWarning.is_validation_warning());
/// assert!(!ParseState::Clean.is_validation_error());
/// ```
#[proc_macro_derive(ValidationTagged, attributes(validation_tag))]
pub fn derive_validation_tagged(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let admitted = match validation_tagged::TaggedEnum::admit(input) {
        Ok(admitted) => admitted,
        Err(error) => return error.to_compile_error().into(),
    };
    let expanded = validation_tagged::emit_tagged_enum(&admitted);
    TokenStream::from(expanded)
}

/// Attribute macro for error code enum generation.
///
/// Annotate an enum with `#[error_code_enum]` and mark each variant with
/// `#[code("E###")]`. The macro generates:
///
/// - **`#[serde(rename = "E###")]`** on each variant for JSON/TOML serialization.
/// - **`fn as_str(&self) -> &'static str`** -- returns the code string (e.g., `"E001"`).
/// - **`fn parse_exact(code: &str) -> Option<Self>`** -- parses a code string,
///   refusing one that names no variant. There is deliberately no coercing form.
/// - **`impl Display`** -- formats as the code string.
/// - **`check_status()`** -- returns a variant of the generated `<Enum>CheckStatus` type.
/// - **`const DOCUMENTATION_BASE: &str`** and **`fn documentation_url(&self) -> String`**
///   -- the code's page, `<DOCUMENTATION_BASE><code>.md`, in the public repository.
///
/// This eliminates the fragile double-maintenance pattern where code strings,
/// serde renames, and display impls must be kept in sync manually.
///
/// This macro accepts no arguments and supports unit variants without generic
/// parameters, where clauses or explicit discriminants. Each variant needs one
/// `code` string and at most one `status(planned)` or `status(opt_in)` annotation.
/// Absence means Active; malformed or duplicate metadata is a compile error.
/// Codes must ascend by their existing parsed prefix/numeric key, and the enum
/// must contain `UnknownError`. Code spelling is never normalized.
///
/// Variant `cfg` and nested `cfg_attr` predicates also govern generated match
/// arms and array lengths. Rust evaluates them for the consuming target; the
/// macro does not guess target features from its host. Code/status metadata
/// and ordering are checked across all declarations seen by the macro, before
/// configuration filtering. `UnknownError` must remain enabled:
///
/// ```compile_fail
/// use talkbank_derive::error_code_enum;
/// #[error_code_enum]
/// enum MissingSentinel {
///     #[code("E001")]
///     Known,
///     #[cfg(any())]
///     #[code("E999")]
///     UnknownError,
/// }
/// ```
///
/// # Example
///
/// ```rust
/// use talkbank_derive::error_code_enum;
///
/// #[error_code_enum]
/// pub enum ErrorCode {
///     /// Internal error (unexpected condition).
///     #[code("E001")]
///     InternalError,
///     /// Invalid line format.
///     #[code("E101")]
///     InvalidLineFormat,
///     /// Missing @Begin header.
///     #[code("E201")]
///     MissingBeginHeader,
///     /// Known sentinel variant, not a coercing string constructor.
///     #[code("E999")]
///     UnknownError,
/// }
///
/// // Generated API:
/// assert_eq!(ErrorCode::InternalError.as_str(), "E001");
/// assert_eq!(ErrorCode::parse_exact("E201"), Some(ErrorCode::MissingBeginHeader));
/// assert_eq!(format!("{}", ErrorCode::InvalidLineFormat), "E101");
/// ```
#[proc_macro_attribute]
pub fn error_code_enum(attr: TokenStream, item: TokenStream) -> TokenStream {
    let admitted = registry::RegistrySyntax::parse(attr.into(), item.into())
        .and_then(registry::RegistrySyntax::admit)
        .and_then(registry::AdmittedVariants::order)
        .and_then(registry::OrderedVariants::complete);
    let registry = match admitted {
        Ok(registry) => registry,
        Err(error) => return error.to_compile_error().into(),
    };
    let expanded = error_code_enum::emit_registry(&registry);
    TokenStream::from(expanded)
}

/// Mark a model definition as a CHAT construct or infrastructure.
///
/// Construct documentation names both an anchor from the pinned CHAT manual
/// and an admitted named node in the generated grammar. Successful admission
/// adds both references to the item's rustdoc.
///
/// ```
/// use talkbank_derive::chat_model;
///
/// #[chat_model(construct("Coding_Tier", "cod_dependent_tier"))]
/// struct CodingTier;
///
/// #[chat_model(infrastructure)]
/// struct ByteOffset(u32);
/// ```
///
/// A removed or misspelled anchor cannot compile:
///
/// ```compile_fail
/// use talkbank_derive::chat_model;
///
/// #[chat_model(construct("Coding_Tier_No_Longer_Present", "cod_dependent_tier"))]
/// struct CodingTier;
/// ```
///
/// A missing grammar node also refuses compilation:
///
/// ```compile_fail
/// use talkbank_derive::chat_model;
///
/// #[chat_model(construct("Coding_Tier", "no_such_coding_node"))]
/// struct CodingTier;
/// ```
#[proc_macro_attribute]
pub fn chat_model(attr: TokenStream, item: TokenStream) -> TokenStream {
    match model_docs::expand(attr.into(), item.into()) {
        Ok(definition) => definition.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Compiles this crate's README so its examples cannot rot.
///
/// `#[cfg(doctest)]`, so the README is not duplicated into the rendered crate
/// docs; it exists only to make `cargo test --doc` typecheck every ```rust
/// block in it. Until 2026-08-27 no crate here did this and every README
/// example in the workspace was unchecked prose; see `talkbank-transform` for
/// the one that was already wrong.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
