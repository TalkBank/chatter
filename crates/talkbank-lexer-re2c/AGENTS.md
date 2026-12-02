# AGENTS.md

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/crates/talkbank-lexer-re2c/AGENTS.md)

Read the [root guidance](../../AGENTS.md) first, then the re2c backend's
[guidance](../talkbank-parser-re2c/AGENTS.md): this crate is that backend's
first stage, and the backend's rules (conditions, rich tokens, locations,
error tokens, vendored-lexer currency) govern it. This file adds only the
crate boundary.

- This crate holds `lexer.re`, the includes generated from the spec
  registries, the vendored `re2rust` output, the input boundary, the typed
  start conditions and the `Token` types. It exists so the generated DFA
  compiles once and apart from the parser; nothing else belongs here.
- Token payload constructors stay `pub(crate)`: only the lexer's rules
  construct tokens. Never widen one so another crate can fabricate a token;
  a test outside this crate lexes source for the token it needs.
- This crate depends on no workspace crate, `talkbank-model` included. Tokens
  carry lexical facts in the lexer's own types (`ByteRange`, `GemMarker`,
  `ColonTab`, `LabelGap`, `WordPrefix`); what a token means to the model
  (spans, gem kinds, written separators, participant gaps, word categories,
  header routing, postcode lowering and the like) is the parser's decision
  and lives in `talkbank-parser-re2c` (`src/lexical.rs` for the lexical
  vocabulary). Never add a model import here.
- No platform code and no `unsafe` (`re2rust --no-unsafe`); the crate must
  keep compiling for `wasm32-unknown-unknown` (`just wasm-check`).
- `build.rs` passes this crate's source digest to the parser through `links`
  metadata; the parser's `SOURCE_FINGERPRINT` depends on it, so keep every
  input to the lexer under `src/`.
