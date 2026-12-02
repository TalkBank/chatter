#!/usr/bin/env node

// Consume the same admitted character classes as the grammar and model.
const { emitGenerated } = require('./generated_output.js');
const { loadRegistry } = require('./registry.js');

// Unicode escapes avoid giving punctuation a second meaning in re2c syntax.
// loadRegistry has already admitted every member as a single Unicode scalar.
function scalars(...sets) {
  return [...new Set(sets.flat())]
    .sort((left, right) => left.codePointAt(0) - right.codePointAt(0))
    .map((character) => {
      const codepoint = character.codePointAt(0);
      return codepoint <= 0xffff
        ? `\\u${codepoint.toString(16).padStart(4, '0')}`
        : `\\U${codepoint.toString(16).padStart(8, '0')}`;
    }).join('');
}

function main() {
  const { repoRoot, categories: c } = loadRegistry();
  const markers = [...c.word_attached_symbols, ...c.paired_stretch_symbols];
  // NUL is the native lexer's physical end marker, not a CHAT character.
  const wordCommon = [...c.word_segment_forbidden_common_symbols, ...markers, '\0'];
  const eventCommon = [...c.event_segment_forbidden_common_symbols, ...markers, '\0'];
  const definitions = [
    `scope_label_char = [${scalars(c.scoped_marker_label_symbols)}];`,
    `ws_first = [^${scalars(c.word_segment_forbidden_start_symbols, wordCommon, c.word_segment_forbidden_start_extra_symbols)}];`,
    `ws_rest = [^${scalars(c.word_segment_forbidden_rest_symbols, wordCommon)}];`,
    `cp_alone = [${scalars(c.compound_part_forbidden_alone_symbols)}];`,
    `pho_word_char = [^${scalars(c.pho_word_forbidden_symbols, ['\0'])}];`,
    // The %mor classes hold NUL and the C0 controls themselves, so nothing is
    // added here: the lexer and the model refuse exactly the same set.
    `mor_lemma_first = [^${scalars(c.mor_lemma_forbidden_first_symbols)}];`,
    `mor_lemma_rest = [^${scalars(c.mor_lemma_forbidden_rest_symbols)}];`,
    // Positive: the part-of-speech characters and the separator.
    `mor_pos_char = [${scalars(c.mor_pos_symbols)}];`,
    `ev_char = [^${scalars(c.event_segment_forbidden_symbols, eventCommon)}];`,
    `w_ca_elem = [${scalars(c.word_attached_symbols)}];`,
    `w_ca_delim = [${scalars(c.paired_stretch_symbols)}];`,
  ];
  const content = '// Generated from spec/symbols/symbol_registry.json. Do not edit.\n'
    + '// Regenerate with just symbols-gen, then regenerate the native lexer.\n'
    + definitions.join('\n') + '\n';
  emitGenerated(repoRoot, process.argv.slice(2), [
    ['crates/talkbank-lexer-re2c/src/generated_symbol_sets.re', content],
  ]);
}

main();
