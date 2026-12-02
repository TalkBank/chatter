#!/usr/bin/env node

// Emits the grammar's character-class constants from the symbol registry.
//
// Regex character classes need their own escaping, which is why this generator
// keeps `escapeRegexClassSymbol` rather than sharing the Rust literal escaper:
// a regex class escapes `[`, `]` and `^`, and a Rust literal does not.

const { emitGenerated } = require('./generated_output.js');
const { loadRegistry } = require('./registry.js');

// Every value reaching this has already been proved a single Unicode scalar by
// `loadRegistry`, which validates each character class as it builds the view. An
// earlier cut re-checked it here, which is a validity check reachable twice and
// was additionally a private copy of a predicate the shared module owns.
function escapeRegexClassSymbol(value) {
  const cp = value.codePointAt(0);

  switch (value) {
    case '\\':
      return '\\\\';
    case '[':
    case ']':
    case '^':
    case '-':
      return `\\${value}`;
    case '\t':
      return '\\t';
    case '\n':
      return '\\n';
    case '\r':
      return '\\r';
    default:
      if (cp < 0x20 || cp === 0x7f || cp === 0x2028 || cp === 0x2029) {
        return `\\u${cp.toString(16).padStart(4, '0')}`;
      }
      return value;
  }
}

function renderRawTemplateLiteral(text) {
  return text
    .replaceAll('`', '\\`')
    .replaceAll('${', '\\${');
}

function renderGeneratedFile(categories) {
  const pairedStretch = categories.paired_stretch_symbols.join('');
  const wordAttached = categories.word_attached_symbols.join('');
  // Every symbol in the registry, both roles. Forbidden inside a
  // `word_segment`, which is a statement about them all being structural
  // MARKERS, not about where their notation came from.
  const allMarkers = pairedStretch + wordAttached;

  const wordSegmentForbiddenStartBase = categories.word_segment_forbidden_start_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const wordSegmentForbiddenRestBase = categories.word_segment_forbidden_rest_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const wordSegmentForbiddenCommon = categories.word_segment_forbidden_common_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const wordSegmentForbiddenStartExtra = categories.word_segment_forbidden_start_extra_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const compoundPartForbiddenAlone = categories.compound_part_forbidden_alone_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const phoWordForbidden = categories.pho_word_forbidden_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const morLemmaForbiddenRest = categories.mor_lemma_forbidden_rest_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const morLemmaForbiddenFirst = categories.mor_lemma_forbidden_first_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const morPosSymbols = categories.mor_pos_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const eventSegmentForbiddenBase = categories.event_segment_forbidden_symbols
    .map(escapeRegexClassSymbol)
    .join('');
  const eventSegmentForbiddenCommon = categories.event_segment_forbidden_common_symbols
    .map(escapeRegexClassSymbol)
    .join('');

  return `/**
 * Generated file from spec/symbols/symbol_registry.json
 *
 * DO NOT EDIT MANUALLY.
 * To regenerate:
 *   just symbols-gen
 */

export const PAIRED_STRETCH_SYMBOLS = String.raw\`${renderRawTemplateLiteral(pairedStretch)}\`;
export const WORD_ATTACHED_SYMBOLS = String.raw\`${renderRawTemplateLiteral(wordAttached)}\`;
export const ALL_MARKER_SYMBOLS = String.raw\`${renderRawTemplateLiteral(allMarkers)}\`;

export const WORD_SEGMENT_FORBIDDEN_START_BASE = ${JSON.stringify(wordSegmentForbiddenStartBase)};
export const WORD_SEGMENT_FORBIDDEN_REST_BASE = ${JSON.stringify(wordSegmentForbiddenRestBase)};
export const WORD_SEGMENT_FORBIDDEN_COMMON = ${JSON.stringify(wordSegmentForbiddenCommon)};
export const WORD_SEGMENT_FORBIDDEN_START_EXTRA = ${JSON.stringify(wordSegmentForbiddenStartExtra)};
export const COMPOUND_PART_FORBIDDEN_ALONE = ${JSON.stringify(compoundPartForbiddenAlone)};
export const PHO_WORD_FORBIDDEN = ${JSON.stringify(phoWordForbidden)};
export const MOR_LEMMA_FORBIDDEN_REST = ${JSON.stringify(morLemmaForbiddenRest)};
export const MOR_LEMMA_FORBIDDEN_FIRST = ${JSON.stringify(morLemmaForbiddenFirst)};
export const MOR_POS_SYMBOLS = ${JSON.stringify(morPosSymbols)};

export const SCOPED_MARKER_LABEL_SYMBOLS = ${JSON.stringify(categories.scoped_marker_label_symbols.map(escapeRegexClassSymbol).join(''))};
export const EVENT_SEGMENT_FORBIDDEN_BASE = ${JSON.stringify(eventSegmentForbiddenBase)};
export const EVENT_SEGMENT_FORBIDDEN_COMMON = ${JSON.stringify(eventSegmentForbiddenCommon)};
`;
}

function main() {
  const { repoRoot, categories } = loadRegistry();
  emitGenerated(repoRoot, process.argv.slice(2), [
    ['grammar/src/generated_symbol_sets.js', renderGeneratedFile(categories)],
  ]);
}

main();
