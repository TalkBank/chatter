#!/usr/bin/env node

// Emits the Rust character-set constants from the symbol registry.
//
// The emission order is `Object.keys(registry.categories)`, which registry.js
// builds. An earlier cut restated that order here as a const, so the order was
// asserted in two files that had to agree, which is the mirror this registry
// exists to delete.

const { emitGenerated } = require('./generated_output.js');
const { loadRegistry, rustLiteral, rustCharPattern, rustfmt } = require('./registry.js');

// Characters are admitted Unicode scalars before reaching this emitter.
function jsonSchemaClassBody(symbols) {
  return symbols.map(character => {
    const codepoint = character.codePointAt(0);
    return codepoint <= 0xffff ? `\\u${codepoint.toString(16).padStart(4, '0')}` : character;
  }).join('');
}

function renderRust(categories) {
  const rows = Object.entries(categories).map(
    ([key, values]) =>
      `pub const ${key.toUpperCase()}: &[&str] = &[${values.map(rustLiteral).join(', ')}];`,
  );
  const restForbidden = [...new Set([
    ...categories.word_segment_forbidden_rest_symbols,
    ...categories.word_segment_forbidden_common_symbols,
    ...categories.word_attached_symbols,
    ...categories.paired_stretch_symbols,
  ])];
  // The first character of a segment also refuses the start-only class
  // (\`0\`, the omission prefix), as grammar.js's WORD_SEGMENT_FIRST_RE and
  // lexer.re's \`ws_first\` do.
  const startForbidden = [...new Set([
    ...categories.word_segment_forbidden_start_symbols,
    ...categories.word_segment_forbidden_start_extra_symbols,
    ...categories.word_segment_forbidden_common_symbols,
    ...categories.word_attached_symbols,
    ...categories.paired_stretch_symbols,
  ])];
  rows.push(`/// Registry character-class membership for the first character of a word
/// segment: the class both parsers begin every segment with, which also
/// refuses the omission prefix \`0\`.
#[inline]
#[must_use]
pub const fn is_word_segment_start_char(character: char) -> bool {
    !matches!(character, ${startForbidden.map(rustCharPattern).join(' | ')})
}`);
  rows.push(`/// Registry character-class membership for continuation of a word segment.
/// Source validity and nonempty segment admission belong to the parser.
#[inline]
#[must_use]
pub const fn is_word_segment_rest_char(character: char) -> bool {
    !matches!(character, ${restForbidden.map(rustCharPattern).join(' | ')})
}`);
  // The same class as a JSON Schema character class, so the schema for word
  // text states exactly what \`is_word_segment_rest_char\` refuses.
  rows.push(`/// JSON Schema pattern for a character word text may not hold: the
/// complement of [\`is_word_segment_rest_char\`].
pub const WORD_SEGMENT_FORBIDDEN_PATTERN: &str = ${rustLiteral(`[${jsonSchemaClassBody(restForbidden)}]`)};`);
  // Text beginning with a character only a segment's first position refuses
  // (the omission prefix), so the schema states what
  // \`is_word_segment_start_char\` adds to the class above.
  rows.push(`/// JSON Schema pattern for word text beginning with a character a word
/// segment may hold only after its first: what [\`is_word_segment_start_char\`]
/// refuses beyond [\`WORD_SEGMENT_FORBIDDEN_PATTERN\`].
pub const WORD_SEGMENT_FORBIDDEN_START_PATTERN: &str = ${rustLiteral(`^[${jsonSchemaClassBody(categories.word_segment_forbidden_start_extra_symbols)}]`)};`);
  const eventForbidden = [...new Set([
    ...categories.event_segment_forbidden_symbols,
    ...categories.event_segment_forbidden_common_symbols,
    ...categories.word_attached_symbols,
    ...categories.paired_stretch_symbols,
    '\0',
  ])];
  rows.push(`/// Registry character-class membership for an event description.
/// NUL is reserved for physical end of input by the native lexer.
#[inline]
#[must_use]
pub const fn is_event_segment_char(character: char) -> bool {
    !matches!(character, ${eventForbidden.map(rustCharPattern).join(' | ')})
}`);
  // JSON Schema searches this class anywhere in the payload, avoiding the
  // special before-final-newline meaning of a regex end anchor.
  const forbiddenPattern = `[${jsonSchemaClassBody(eventForbidden)}]`;
  rows.push(`/// JSON Schema pattern for forbidden event-description characters.
pub const EVENT_SEGMENT_FORBIDDEN_PATTERN: &str = ${rustLiteral(forbiddenPattern)};`);
  rows.push(`/// Registry membership for a character no %pho or %mod word may hold:
/// the characters that divide the tier into words and groups.
#[inline]
#[must_use]
pub const fn is_pho_word_forbidden(character: char) -> bool {
    matches!(character, ${categories.pho_word_forbidden_symbols.map(rustCharPattern).join(' | ')})
}`);
  rows.push(`/// Registry membership for a character a %mor lemma may hold after its
/// first: everything but the tier's structural delimiters and whitespace.
#[inline]
#[must_use]
pub const fn is_mor_lemma_rest_char(character: char) -> bool {
    !matches!(character, ${categories.mor_lemma_forbidden_rest_symbols.map(rustCharPattern).join(' | ')})
}`);
  rows.push(`/// Registry membership for the first character of a %mor lemma, which also
/// excludes the CHAT markers a lemma may hold only after its first character.
#[inline]
#[must_use]
pub const fn is_mor_lemma_first_char(character: char) -> bool {
    !matches!(character, ${categories.mor_lemma_forbidden_first_symbols.map(rustCharPattern).join(' | ')})
}`);
  // A part of speech is ASCII (registry.js refuses anything else), so its
  // admission is a byte test, usable in a const fn.
  const byteLiteral = (symbol) => `b'${symbol === "'" ? "\\'" : symbol === '\\' ? '\\\\' : symbol}'`;
  rows.push(`/// Registry membership for a byte of a %mor part of speech's part:
/// an ASCII letter or digit. The separator is [\`MOR_POS_SEPARATOR\`].
#[inline]
#[must_use]
pub const fn is_mor_pos_part_byte(byte: u8) -> bool {
    matches!(byte, ${categories.mor_pos_part_symbols.map(byteLiteral).join(' | ')})
}`);
  rows.push(`/// The separator between a %mor part of speech's head and each subcategory.
pub const MOR_POS_SEPARATOR: char = '${categories.mor_pos_separator_symbols[0]}';`);
  // JSON Schema patterns, so a schema admits exactly what deserialization
  // admits. A part of speech: nonempty parts joined by single separators.
  const posPart = `[${jsonSchemaClassBody(categories.mor_pos_part_symbols)}]+`;
  const posSeparator = jsonSchemaClassBody(categories.mor_pos_separator_symbols);
  rows.push(`/// JSON Schema pattern for a whole %mor part of speech.
pub const MOR_POS_PATTERN: &str = ${rustLiteral(`^${posPart}(?:${posSeparator}${posPart})*$`)};`);
  // A stem: an admitted first character, then later characters, with a comma
  // only between two nonempty parts. The comma is the lemma's
  // part separator, a structural rule of MorStem, not a registry class.
  const stemRest = `[^${jsonSchemaClassBody([...categories.mor_lemma_forbidden_rest_symbols, ','])}]`;
  const stemFirst = `[^${jsonSchemaClassBody(categories.mor_lemma_forbidden_first_symbols)}]`;
  rows.push(`/// JSON Schema pattern for a whole %mor stem.
pub const MOR_STEM_PATTERN: &str = ${rustLiteral(`^${stemFirst}${stemRest}*(?:,${stemRest}+)*$`)};`);
  const scopeSymbols = categories.scoped_marker_label_symbols;
  rows.push(`/// Character admission shared by long-event and nonvocal labels.
#[inline]
#[must_use]
pub const fn is_scoped_marker_label_char(character: char) -> bool {
    matches!(character, ${scopeSymbols.map(rustCharPattern).join(' | ')})
}`);
  const scopeForbidden = `[^${jsonSchemaClassBody(scopeSymbols)}]`;
  rows.push(`/// JSON Schema pattern detecting any non-label character.
pub const SCOPED_MARKER_LABEL_FORBIDDEN_PATTERN: &str = ${rustLiteral(scopeForbidden)};`);
  // Phon 1.0 draft (commit c9fc8966) section 1 and definitions D2/D3. Keep the lexical
  // categories separate: linking ties and tone numbers carry syllable codes,
  // while the seven bare marks do not. Alignment removes all three classes.
  for (const [name, category] of [
    ['is_phon_bare_mark', 'phon_bare_marks'],
    ['is_phon_linking_tie', 'phon_linking_ties'],
    ['is_phon_tone_number', 'phon_tone_numbers'],
    ['is_phon_group_delimiter', 'phon_group_delimiters'],
  ]) {
    rows.push(`/// Phon specification character-class membership from the symbol registry.
#[inline]
#[must_use]
pub const fn ${name}(character: char) -> bool {
    matches!(character, ${categories[category].map(rustCharPattern).join(' | ')})
}`);
  }
  const alignmentMarks = [
    ...categories.phon_bare_marks,
    ...categories.phon_linking_ties,
    ...categories.phon_tone_numbers,
  ];
  rows.push(`/// Marks removed by Phon definition D3, excluding the separate D2 group delimiters.
#[inline]
#[must_use]
pub const fn is_phon_alignment_mark(character: char) -> bool {
    matches!(character, ${alignmentMarks.map(rustCharPattern).join(' | ')})
}`);
  const phonRoles = [
    ['Consonant', categories.phon_consonants],
    ['OtherBase', [...categories.phon_vowels, ...categories.phon_glides, ...categories.phon_cover_symbols]],
    ['Prefix', categories.phon_prefix_diacritics],
    ['Suffix', categories.phon_suffix_diacritics],
    ['Combining', categories.phon_combining_diacritics],
    ['Reversal', categories.phon_role_reversal],
    ['Length', categories.phon_length_marks],
    ['Ligature', categories.phon_ligatures],
    ['Tone', categories.phon_tone_numbers],
    ['Stress', categories.phon_stress_marks],
    ['SyllableBoundary', categories.phon_syllable_boundaries],
    ['IntraWordPause', categories.phon_intra_word_pauses],
    // D8 step 9: the compound-word marker and the intonation-group marks stand
    // only between two phones, so they are a role apart from the linking ties.
    ['JoiningMark', categories.phon_other_marks],
    ['LinkingTie', categories.phon_linking_ties],
  ];
  const owned = new Set();
  for (const [role, characters] of phonRoles) {
    for (const character of characters) {
      if (owned.has(character)) throw new Error(`duplicate Phon role for ${character} (${role})`);
      owned.add(character);
    }
  }
  rows.push(`/// Roles assigned by Phon specification 1.0 draft at commit c9fc8966, Appendix D.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhonCharacterRole {
${phonRoles.map(([role]) => `    /// Registry-owned \`${role}\` character class.\n    ${role},`).join('\n')}
}

/// Admit a character of a Phon source part. Group and pause delimiters are
/// handled by their enclosing productions, not accepted as phone characters.
#[must_use]
pub const fn phon_character_role(character: char) -> Option<PhonCharacterRole> {
    match character {
${phonRoles.map(([role, characters]) => `        ${characters.map(rustCharPattern).join(' | ')} => Some(PhonCharacterRole::${role}),`).join('\n')}
        _ => None,
    }
}`);
  return rustfmt(
    `// @generated by spec/symbols/generate_rust_symbol_sets.js\n// DO NOT EDIT MANUALLY.\n\n${rows.join('\n')}\n`,
  );
}

function main() {
  const { repoRoot, categories } = loadRegistry();
  const content = renderRust(categories);
  emitGenerated(repoRoot, process.argv.slice(2), [
    ['crates/talkbank-model/src/generated/symbol_sets.rs', content],
    ['spec/tools/src/generated/symbol_sets.rs', content],
  ]);
}

main();
