/**
 * Generated file from spec/symbols/symbol_registry.json
 *
 * DO NOT EDIT MANUALLY.
 * To regenerate:
 *   just symbols-gen
 */

export const PAIRED_STRETCH_SYMBOLS = String.raw`⁇§⁎°↫∆∇∬∮▁▔◉☺♋⍥`;
export const WORD_ATTACHED_SYMBOLS = String.raw`⁑↑↓↻≠∙∾⤆⤇⍨`;
export const ALL_MARKER_SYMBOLS = String.raw`⁇§⁎°↫∆∇∬∮▁▔◉☺♋⍥⁑↑↓↻≠∙∾⤆⤇⍨`;

export const WORD_SEGMENT_FORBIDDEN_START_BASE = ",;:!?.()\\[\\]{}⌈⌉⌊⌋〔〕\\\\\\^ˈˌ←→↖↗↘↙⇗⇘<>≈≋";
export const WORD_SEGMENT_FORBIDDEN_REST_BASE = ",;:!?.()\\[\\]{}⌈⌉⌊⌋〔〕\\\\\\^ˈˌ←→↖↗↘↙⇗⇘<>≈≋";
export const WORD_SEGMENT_FORBIDDEN_COMMON = "\\u0015\\u0001\\u0002\\u0003\\u0004\\u0007\\u0008\\t\\n\\r ‹›\"“”‘’„@*&%‡+=~_∞≡$";
export const WORD_SEGMENT_FORBIDDEN_START_EXTRA = "0";
export const COMPOUND_PART_FORBIDDEN_ALONE = "/";
export const PHO_WORD_FORBIDDEN = " \\t\\r\\n‹›\\u0015";
export const MOR_LEMMA_FORBIDDEN_REST = ".?|+~\\-\\t\\n\\u000b\\u000c\\r              \\u2028\\u2029  　﻿\\u0000\\u0001\\u0002\\u0003\\u0004\\u0005\\u0006\\u0007\\u0008\\u000e\\u000f\\u0010\\u0011\\u0012\\u0013\\u0014\\u0015\\u0016\\u0017\\u0018\\u0019\\u001a\\u001b\\u001c\\u001d\\u001e\\u001f";
export const MOR_LEMMA_FORBIDDEN_FIRST = ".?|+~\\-\\t\\n\\u000b\\u000c\\r              \\u2028\\u2029  　﻿\\u0000\\u0001\\u0002\\u0003\\u0004\\u0005\\u0006\\u0007\\u0008\\u000e\\u000f\\u0010\\u0011\\u0012\\u0013\\u0014\\u0015\\u0016\\u0017\\u0018\\u0019\\u001a\\u001b\\u001c\\u001d\\u001e\\u001f!,$#@%=&\\[\\]<>()“”";
export const MOR_POS_SYMBOLS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789:";

export const SCOPED_MARKER_LABEL_SYMBOLS = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789@%_\\-";
export const EVENT_SEGMENT_FORBIDDEN_BASE = "&,;!?.()\\[\\]⌈⌉⌊⌋〔〕\\\\←→↖↗↘↙⇗⇘<>≈≋";
export const EVENT_SEGMENT_FORBIDDEN_COMMON = "\\u0015\\u0001\\u0002\\u0003\\u0004\\u0007\\u0008\\t\\n\\r ‹›\"“”@*%+~∞≡";
