// -*- text -*-
// CHAT lexer, mechanically translated from grammar.js
// Source of truth: grammar/grammar.js (this repo)

/*!conditions:re2c*/

use crate::token::Token;

/// A span of source code.
pub type LexerSpan = std::ops::Range<usize>;

/// State for our lexer.
pub struct Lexer<'a> {
    /// Bounded caller input; a real NUL remains an input byte.
    input: LexerInput<'a>,

    /// Used by generated lexer for conditions.
    /// Set via Lexer::new(input, condition) for multiple entry points.
    /// E.g., start in MOR_CONTENT to parse a %mor tier in isolation.
    condition: usize,

    /// Used by generated lexer while lexing.
    cursor: usize,

    /// Used by generated lexer while lexing.
    marker: usize,

    /*!stags:re2c format = "/** An intermediate tag for lexer. */\n@@: usize,\n"; */
    /*!svars:re2c format = "/** A tag for semantic actions. */\n@@: usize,\n"; */
}

impl<'a> Lexer<'a> {
    /// Create a lexer starting in the given condition.
    /// Only supported entry points can construct a lexer; its source and
    /// internal DFA coordinates remain private for the entire iteration.
    /// ```compile_fail
    /// let _ = talkbank_lexer_re2c::lexer::Lexer::new("", usize::MAX);
    /// ```
    pub fn new(source: &'a str, condition: StartCondition) -> Self {
        let cursor = 0;
        let marker = 0;
        Self {
            input: LexerInput::new(source),
            cursor,
            marker,
            condition: condition.state(),
            /*!stags:re2c format = "@@: NONE,"; */
            /*!svars:re2c format = "@@: NONE,"; */
        }
    }
}

impl<'a> Lexer<'a> {
    /// A lexer over the same input, at `cursor`, in the same condition.
    fn probe_at(&self, cursor: usize) -> Self {
        Self {
            input: self.input,
            cursor,
            marker: cursor,
            condition: self.condition,
            /*!stags:re2c format = "@@: NONE,"; */
            /*!svars:re2c format = "@@: NONE,"; */
        }
    }

    /// Where a word ending at `end` ends once it takes the `+` run after it.
    ///
    /// A word takes each `+` that this lexer reads, at that position, as a
    /// bare compound marker (`hey+ .`, `a+/ b .`): a join with no part,
    /// which validation reports as E233. It never takes a `+` that begins a
    /// longer token (`tower+/.`, `hey++`): that token is lexed next, as
    /// Tree-sitter lexes it. Asking the lexer itself, rather than listing
    /// the `+` terminators and linkers again here, is what keeps this the
    /// twin of grammar.js's word-final `_compound_markers`: both take a `+`
    /// exactly when the longest token at it is the `+` alone.
    fn trailing_compound_markers(&self, mut end: usize) -> usize {
        while self.input.text().as_bytes().get(end) == Some(&b'+') {
            match self.probe_at(end).next() {
                Some((Token::CompoundMarker(_), span)) if span.end == end + 1 => end = span.end,
                Some(_) | None => break,
            }
        }
        end
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = (Token<'a>, LexerSpan);

    /// Return the next token with its span.
    ///
    /// No tracing span or event here: this runs once per token, and with the
    /// `log` feature of `tracing` even a disabled span did measurable work
    /// (3% of a whole re2c parse, December 2026). Diagnostic context belongs
    /// around a whole lexing call, never inside the per-token loop.
    fn next(&mut self) -> Option<Self::Item> {
        let yyinput = self.input.text();
        let start = self.cursor;

        macro_rules! emit {
            ($variant:ident) => {
                {
                    let end = self.cursor;
                    return Some((Token::$variant(&yyinput[start..end]), start..end));
                }
            };
        }

        /// A rich word whose rule tagged its body end (`t2`) and its optional
        /// form marker (`t3`..`t4`), language suffix (`t5`..`t6`) and POS tag
        /// (`t7`..`t8`). The rule states its prefix and where its body starts
        /// (after the prefix, or at the token start for an unprefixed word).
        macro_rules! emit_word {
            ($prefix:expr, $body_start:expr) => {{
                // A word with no suffix takes the bare `+` run after it.
                if self.t2 == self.cursor {
                    self.cursor = self.trailing_compound_markers(self.cursor);
                    self.t2 = self.cursor;
                }
                let end = self.cursor;
                let raw_text = &yyinput[start..end];
                let body = &yyinput[$body_start..self.t2];
                let form_marker = if self.t3 != NONE && self.t4 != NONE { Some(&yyinput[self.t3..self.t4]) } else { None };
                let lang_suffix = if self.t6 != NONE {
                    Some(if self.t5 != NONE {
                        crate::token::WordLanguagePayload::Codes(&yyinput[self.t5..self.t6])
                    } else {
                        crate::token::WordLanguagePayload::Shortcut
                    })
                } else { None };
                let pos_tag = if self.t7 != NONE && self.t8 != NONE { Some(&yyinput[self.t7..self.t8]) } else { None };
                return Some((Token::Word { raw_text, prefix: $prefix, body, form_marker, lang_suffix, pos_tag }, start..end));
            }};
        }

        /// A rich word with a malformed `@` suffix: its rule tagged the body
        /// (`t1`..`t2`), the suffix text (`t3`..`t4`) and an optional POS tag.
        macro_rules! emit_malformed_suffix_word {
            ($prefix:expr) => {{
                let end = self.cursor;
                let raw_text = &yyinput[start..end];
                let body = &yyinput[self.t1..self.t2];
                let form_marker = Some(&yyinput[self.t3..self.t4]);
                let pos_tag = if self.t7 != NONE && self.t8 != NONE { Some(&yyinput[self.t7..self.t8]) } else { None };
                return Some((Token::Word { raw_text, prefix: $prefix, body, form_marker, lang_suffix: None, pos_tag }, start..end));
            }};
        }

        /// A separator on its own (`HeaderSep`, `TierSep`): every rule using
        /// this matches `sep`, so `self.colon` is where its colon is. The
        /// token owns any spaces and tabs after the tab; content starts after
        /// them and carries no duplicated separator text.
        macro_rules! emit_prefix {
            ($variant:ident) => {{
                let end = self.cursor;
                let prefix = crate::token::PrefixToken::separated(yyinput, start, self.colon);
                return Some((Token::$variant(prefix), start..end));
            }};
        }

        /// A known header whose rule matched `sep`: its colon is at
        /// `self.colon`.
        macro_rules! emit_header_prefix {
            ($kind:ident) => {{
                let end = self.cursor;
                let admitted = crate::token::HeaderPrefixToken::separated(
                    yyinput, start, self.colon, crate::token::LexedHeader::$kind,
                );
                return Some((Token::HeaderPrefix(admitted), start..end));
            }};
        }

        /// A gem marker whose rule matched `sep`: its colon is at
        /// `self.colon`.
        macro_rules! emit_gem_prefix {
            ($kind:ident) => {{
                let end = self.cursor;
                let admitted = crate::token::HeaderPrefixToken::gem(
                    yyinput, start, self.colon, crate::token::GemMarker::$kind,
                );
                return Some((Token::HeaderPrefix(admitted), start..end));
            }};
        }

        /// A gem marker written bare, with no colon.
        macro_rules! emit_bare_gem_prefix {
            ($kind:ident) => {{
                let end = self.cursor;
                let admitted = crate::token::HeaderPrefixToken::bare_gem(
                    &yyinput[start..end], crate::token::GemMarker::$kind,
                );
                return Some((Token::HeaderPrefix(admitted), start..end));
            }};
        }

        /// The catch-all header name; its separator, if any, is the next token.
        macro_rules! emit_unknown_header_prefix {
            () => {{
                let end = self.cursor;
                let matched = &yyinput[start..end];
                let admitted = crate::token::HeaderPrefixToken::unknown(matched);
                return Some((Token::HeaderPrefix(admitted), start..end));
            }};
        }

        macro_rules! emit_dependent_prefix {
            ($kind:ident) => {{
                let end = self.cursor;
                let prefix = crate::token::PrefixToken::separated(yyinput, start, self.colon);
                let admitted = crate::token::DependentPrefixToken::from_lexed(
                    prefix, crate::token::DependentBodyKind::$kind,
                );
                return Some((Token::TierPrefix(admitted), start..end));
            }};
        }

        /// A speaker-qualified header; its rule matches the speaker code
        /// between `self.t1` and `self.t2`, then `sep`, whose colon is at
        /// `self.colon`.
        macro_rules! emit_prefix_speaker {
            ($variant:ident) => {{
                let end = self.cursor;
                // The rule's label ends in `of`, so a speaker tag right
                // after a non-whitespace byte means no gap was written.
                let gap = if matches!(yyinput.as_bytes().get(self.t1.wrapping_sub(1)), Some(b' ' | b'\t')) {
                    crate::token::LabelGap::Whitespace
                } else {
                    crate::token::LabelGap::Glued(crate::token::ByteRange::new(self.t1, self.t2))
                };
                let prefix = crate::token::SeparatedPrefixToken::from_lexed(
                    yyinput, self.t1, self.colon, gap,
                );
                return Some((Token::$variant(prefix), start..end));
            }};
        }

        /// Emit token whose content is the tag-extracted slice t1..cursor.
        /// The LexerSpan still covers the full match (start..end).
        macro_rules! emit_t1 {
            ($variant:ident) => {{
                let end = self.cursor;
                let token = crate::token::Extracted::from_lexed(
                    &yyinput[self.t1..end], &yyinput[start..end],
                );
                return Some((Token::$variant(token), start..end));
            }};
        }

        /// Emit token whose content is the tag-extracted slice t1..t2.
        /// Whitespace is stripped from both ends (CHAT convention: field
        /// content never has semantically meaningful leading/trailing spaces).
        /// The LexerSpan still covers the full match (start..end).
        macro_rules! emit_t1t2 {
            ($variant:ident) => {{
                let end = self.cursor;
                let token = crate::token::Extracted::from_lexed(
                    yyinput[self.t1..self.t2].trim(), &yyinput[start..end],
                );
                return Some((Token::$variant(token), start..end));
            }};
        }

        // re2rust emits a hard fault for a corrupt numeric DFA state.
        #[allow(clippy::panic, reason = "generated re2rust state-dispatch fault")]
        {
    /*!re2c
        re2c:tags = 1;
        re2c:yyfill:enable = 0;
        re2c:YYCTYPE = "u8";
        re2c:eof = 0;
        re2c:YYPEEK = "self.input.symbol(self.cursor).lookahead()";
        re2c:YYLESSTHAN = "self.input.symbol(self.cursor).is_end()";
        re2c:YYSKIP = "self.cursor += 1;";
        re2c:YYBACKUP = "self.marker = self.cursor;";
        re2c:YYRESTORE = "self.cursor = self.marker;";
        re2c:YYSTAGP = "self.@@{tag} = self.cursor;";
        re2c:YYSTAGN = "self.@@{tag} = NONE;";
        re2c:YYCOPYSTAG = "self.@@{lhs} = self.@@{rhs};";
        re2c:YYSHIFTSTAG  = "self.@@{tag} = (self.@@{tag} as isize + @@{shift}) as usize;";
        re2c:YYGETCONDITION = "self.condition";
        re2c:YYSETCONDITION = "self.condition = @@;";

        // ═══════════════════════════════════════════════════════
        //
        // NOTE: re2c reports "2nd degree of nondeterminism" for tags t2-t4
        // in the Word rules (~lines 726-749) and TYPES_CONTENT (~line 416).
        // These use tagged sub-match extraction with optional groups and
        // alternations (optional form marker `@f`, optional lang suffix
        // `@s:eng`, comma-separated type fields). re2c's DFA cannot
        // statically resolve which path sets the tag. At runtime, re2c
        // correctly resolves the tags via leftmost-longest matching.
        // Validated on all 99,907 CHAT files with zero errors.
        // Restructuring to avoid this would require multi-pass lexing or
        // intermediate states, adding complexity with no correctness benefit.
        // Suppressed via -Wno-nondeterministic-tags in build.rs.
        //
        // ═══════════════════════════════════════════════════════
        // NAMED DEFINITIONS, Word character classes
        //
        // Translated from grammar.js WORD_SEGMENT_FORBIDDEN_FIRST/REST.
        // ws_first: first char of a word_segment (excludes 0 and all structural chars)
        // ws_rest:  rest chars (allows 0, excludes backslash)
        // These define valid word TEXT characters. Other word-internal
        // constructs (shortenings, lengthening, CA markers, etc.) are
        // separate alternatives in the word body pattern.
        // ═══════════════════════════════════════════════════════

        // Event segment character: same as ws_first but allows colon (:)
        // for compound events like &=clears:throat.
        // Translated from grammar.js EVENT_SEGMENT_FORBIDDEN.
        // Event description chars: characters allowed after &= in event markers.
        // TODO: pending CHAT-spec adjudication on whether & should be allowed (for &=&=squeals).
        // Currently & is excluded, matching the original re2c lexer. TreeSitter's
        // grammar allows & in event_segment but this may be an oversight.
        // grammar.js's `EVENT_SEGMENT_FORBIDDEN` permits `^`, `{`, `}`, and `$`
        // inside event_segment; earlier this rule forbade all four, splitting
        // otherwise-whole events such as `&=reads:boardLas^_Palmas`
        // (shaddend.cha, found by the 2026-04-30 parity oracle) into
        // separate event + word tokens. Aligned to grammar.js, only the
        // chars that grammar.js itself forbids are excluded here.
        // Canonical event/word character classes and word-attached markers.
        // One registry owns their exclusions, including segment-initial versus
        // later characters. No fallback may broaden these classes.
        !include "generated_symbol_sets.re";

        // A header or tier separator: the colon, its required tab, and any
        // extra spaces and tabs after it, which are trimmed (ruling of
        // 2026-11-18). One definition for every header and tier rule, as
        // grammar.js's `header_sep`/`tier_sep` is one production. The tag
        // `colon` records where the colon is, so every rule that matches
        // `sep` hands its token constructor the separator's position instead
        // of the token searching its text for it.
        sep = @colon ":\t" [ \t]*;

        // The close of a bracketed annotation: padding before `]` is extra
        // whitespace, trimmed (ruling of 2026-11-18). grammar.js closes the
        // same annotations with `right_bracket` or `padded_right_bracket`, and
        // a code-switch span with its one-token twin, `code_switch_close`.
        bracket_close = " "* "]";

        // The text of a bracketed annotation, trimmed: it neither starts nor
        // ends with whitespace, so padding on either side is never content.
        ann_text = [^\x00\]\r\n \t] ([^\x00\]\r\n]* [^\x00\]\r\n \t])?;

        // Word text segment: first char + zero or more rest chars
        w_text = ws_first ws_rest*;

        // Shortening: (text) where text is a word_segment inside parens.
        // The interior is w_text, faithful to grammar.js
        // `shortening: seq('(', $.word_segment, ')')`. The previous
        // catch-all interior ([^\x00 \t\r\n)]+) wrongly absorbed pauses
        // glued to a word end (`hello(.)`) into the word as a
        // "shortening", diverging from the tree-sitter parser (which
        // lexes word + pause) and masking CHECK-57/E751 (found
        // 2026-07-09 via the CHECK_057 parity fixture).
        // A shortening's body may also hold `_` (`(a_b)c`), as grammar.js's
        // `shortening` does; the word-body scanner splits the body at each `_`
        // into the same linkage item a `_` is outside a shortening.
        w_short_text = (ws_first | "_") (ws_rest | "_")*;
        w_short = "(" w_short_text ")";

        // Stress markers
        w_stress = [\u02C8\u02CC];

        // Overlap points with optional digit
        w_overlap = [\u2308\u2309\u230A\u230B] [1-9]?;

        // Underline markers
        w_ul_begin = "\u0002\u0001";
        w_ul_end = "\u0002\u0002";

        // A word body "atom": any single construct that can appear in word body
        // (everything that ISN'T a compound marker, which needs special handling)
        w_atom = w_text | w_short | ":"+ | w_stress | w_overlap | "^" | "~" | "_"
               | w_ca_elem | w_ca_delim | w_ul_begin | w_ul_end;

        // Word body: text-initial or marker-initial, then continuation
        // Text-initial: starts with text, shortening, or stress
        // Marker-initial: starts with marker(s) then text (grammar.js: marker_start pattern)
        w_text_start = (w_text | w_short | w_stress);
        // A digit right after an overlap marker is that marker's index
        // (`⌈2`), never the start of the word's text: otherwise `⌈⌈2`, an
        // unindexed overlap and overlap 2 opening at one point, lexed as one
        // word `⌈⌈2` with no spoken text (E209), while Tree-sitter reads the
        // two overlap points (ruled well formed 2026-11-18).
        w_text_after_overlap = (ws_first \ [1-9]) ws_rest*;
        // `_` may lead a word (`_Tramp`), as in grammar.js's marker-initial
        // body; validation reports its empty first part (E233).
        w_marker_other = w_ca_elem | w_ca_delim | w_ul_begin | "^" | "_";
        w_marker_start = (w_overlap | w_marker_other)*
                         ( w_marker_other (w_text | w_short | w_stress)
                         | w_overlap (w_text_after_overlap | w_short | w_stress) );
        w_body_start = w_text_start | w_marker_start;

        // Continuation: atom, or a RUN of compound markers followed by an atom.
        //
        // Inside the body, `+` is only consumed when an atom follows, which is
        // what stops a word absorbing the `+` that begins a linker (`hello+<`)
        // or a `+...` terminator. A word-final run with no part (`hey+`) is
        // taken by the word rule's action instead (`trailing_compound_markers`),
        // which asks this lexer whether the `+` begins a longer token. The run is what allows an EMPTY compound part: `un++do`
        // is one word by the grammar, and the validator reports E233 "empty
        // part in compound word" for it. With a single `+` here the word ended
        // at `un`, the `++` matched the LinkerQuickUptake rule, and re2c
        // reported E766 "linker after utterance content" on a construct that
        // contains no linker at all.
        //
        // What follows a compound `+` is also restricted: never a part made
        // only of `cp_alone` characters (`/`, from the symbol registry's
        // compound_part_forbidden_alone_symbols). `+/.`, `+//.`, `+/?` and
        // `+//?` are terminators, and `/` is word text, so without this a
        // word glued to one (`tower+/.`) absorbed `+/` as a compound part.
        // With it the word ends before the `+`, the terminator is lexed next,
        // and shared validation reports the glue (E776). Every other
        // character that can begin a `+` terminator or linker (`.`, `!`, `"`,
        // `<`, `^`, `,`) is no word text at all. grammar.js states the same
        // class as COMPOUND_PART_TEXT_RE, from the same registry entry.
        w_plus_text = (ws_first \ cp_alone) ws_rest* | cp_alone+ (ws_rest \ cp_alone) ws_rest*;
        w_plus_atom = w_plus_text | w_short | ":"+ | w_stress | w_overlap | "^" | "~" | "_"
               | w_ca_elem | w_ca_delim | w_ul_begin | w_ul_end;
        w_cont = w_atom | ("+"+ w_plus_atom);

        // Complete word body
        w_body = w_body_start w_cont*;

        // Word prefix
        // grammar.js `language_code: /[a-z]{2,4}/`, ONE spelling.
        //
        // Header and code-switch-span language codes share this production.
        // Word suffixes below retain their narrower two/three-letter grammar.
        lang_code = [a-z]{2,4};

        // The closed set of form-marker codes, generated from
        // spec/form_markers/form_marker_registry.json. Four rules below lex a
        // word and each tags the marker's boundaries differently, so they share
        // the code set rather than the whole marker pattern.
        !include "generated_form_markers.re";

        // grammar.js form_marker and repeated_form_marker admit undeclared
        // suffixes so semantic validation can name E203. A dangling marker
        // is unparsable content (spec/rules/E202/README.md).
        // This is syntax admission, not a second registry of valid codes.
        form_candidate = ("s" [a-zA-Z] [-a-zA-Z]* | [a-rt-zA-RT-Z] [-a-zA-Z]*) (":" [a-zA-Z0-9_]+)?;
        repeated_form_candidate = [a-zA-Z0-9:_-]* ("@" [a-zA-Z0-9:_-]*)+;

        // ═══════════════════════════════════════════════════════
        // GLOBAL RULES (all conditions)
        // ═══════════════════════════════════════════════════════

        // Only the bounded source's end accepts EOF. An authored NUL is an
        // error token, never permission to drop the remaining input.
        <*> $ { return None; }
        <*> [\x00] { emit!(ErrorUnrecognized); }

        // grammar.js: continuation = /(\r\n|[\r\n])\t[ \t]*/
        // Continuation line: exactly one line ending, a tab, and any extra
        // spaces or tabs after it, trimmed (ruling of 2026-11-18). One
        // ending, never a run: a run would swallow blank lines (E747) into
        // the continuation. Mirrors grammar.js and must stay in step with it.
        // CRITICAL: do NOT reset condition, continuation content stays
        // in the same mode as the previous line (e.g., MAIN_CONTENT,
        // MOR_CONTENT, HEADER_CONTENT, etc.)
        <*> ("\r\n" | [\r\n]) [\t] [ \t]* {
            emit!(Continuation);
        }

        // grammar.js: newline = /\r\n|[\r\n]/
        // One logical line break: fusing a run erases blank-line structure.
        // End of line resets to INITIAL; continuations remain the rule above.
        <*> ("\r\n" | [\r\n]) => INITIAL {
            emit!(Newline);
        }

        // ═══════════════════════════════════════════════════════
        // INITIAL, Top-level line classification
        // grammar.js: line → choice(header, utterance)
        //             header starts with @
        //             main_tier starts with *
        //             dependent_tier starts with %
        // ═══════════════════════════════════════════════════════

        <INITIAL> [\uFEFF] {
            emit!(BOM);
        }

        // ── Headers with no content (just prefix + newline) ──
        // Each enters STRUCTURAL_TAIL, where trailing spaces or tabs before
        // the line ending are their own error token, so `@UTF8 ` is this
        // header with trailing whitespace reported, never an unknown header
        // read with nothing reported (the catch-all below does not end in
        // whitespace, so it cannot outmatch these rules).
        <INITIAL> "@UTF8" => STRUCTURAL_TAIL { emit!(HeaderUtf8); }
        <INITIAL> "@Begin" => STRUCTURAL_TAIL { emit!(HeaderBegin); }
        <INITIAL> "@End" => STRUCTURAL_TAIL { emit!(HeaderEnd); }
        <INITIAL> "@Blank" => STRUCTURAL_TAIL { emit!(HeaderBlank); }
        <INITIAL> "@New Episode" => STRUCTURAL_TAIL { emit!(HeaderNewEpisode); }
        <STRUCTURAL_TAIL> [ \t]+ { emit!(ErrorHeaderTrailingSpace); }

        // ── Headers with structured content (specific conditions) ──
        <INITIAL> "@ID" sep => ID_CONTENT { emit_header_prefix!(Id); }
        <INITIAL> "@Types" sep => TYPES_CONTENT { emit_header_prefix!(Types); }

        // ── Speaker-embedded headers ──
        // @Birth of SPK:\t, @Birthplace of SPK:\t, @L1 of SPK:\t
        // Tag extracts the speaker code directly. The gap before the speaker
        // is optional here so a glued label (`@Birth ofCHI:`) is still read
        // as this header; the token records the missing gap and the header
        // lowering reports it (E777), as Tree-sitter does.
        <INITIAL> "@Birth of" [ \t]* @t1 [A-Za-z0-9_'+\-]+ @t2 sep => HEADER_CONTENT {
            emit_prefix_speaker!(HeaderBirthOf);
        }
        <INITIAL> "@Birthplace of" [ \t]* @t1 [A-Za-z0-9_'+\-]+ @t2 sep => HEADER_CONTENT {
            emit_prefix_speaker!(HeaderBirthplaceOf);
        }
        <INITIAL> "@L1 of" [ \t]* @t1 [A-Za-z0-9_'+\-]+ @t2 sep => OPTION_CONTENT {
            emit_prefix_speaker!(HeaderL1Of);
        }

        // ── Headers with bullet-aware content (text_with_bullets) ──
        // @Comment uses text_with_bullets_and_pics per grammar.js
        // @Comment uses text_with_bullets_and_pics (same as %com)
        <INITIAL> "@Comment" sep => COM_CONTENT { emit_header_prefix!(Comment); }
        // @Bg, @Eg, @G optional content variants also get bullet support
        // (handled in optional-content section below)

        // ── Headers with structured content (specific conditions) ──
        // These have internal structure the lexer should extract.
        <INITIAL> "@Languages" sep => LANGUAGES_CONTENT { emit_header_prefix!(Languages); }
        <INITIAL> "@Participants" sep => PARTICIPANTS_CONTENT { emit_header_prefix!(Participants); }
        <INITIAL> "@Date" sep => HEADER_CONTENT { emit_header_prefix!(Date); }
        <INITIAL> "@Media" sep => MEDIA_CONTENT { emit_header_prefix!(Media); }
        <INITIAL> "@Options" sep => HEADER_CONTENT { emit_header_prefix!(Options); }
        // Single-value headers (grammar.js: OPTION_VALUE, and `language_code`
        // for @L1 of) read in OPTION_CONTENT, which admits no trailing
        // whitespace after the value.
        <INITIAL> "@Recording Quality" sep => OPTION_CONTENT { emit_header_prefix!(RecordingQuality); }
        <INITIAL> "@Transcription" sep => OPTION_CONTENT { emit_header_prefix!(Transcription); }
        <INITIAL> "@Number" sep => OPTION_CONTENT { emit_header_prefix!(Number); }

        // ── Headers with free text content (truly opaque) ──
        <INITIAL> "@Location" sep => HEADER_CONTENT { emit_header_prefix!(Location); }
        <INITIAL> "@Situation" sep => HEADER_CONTENT { emit_header_prefix!(Situation); }
        <INITIAL> "@Activities" sep => HEADER_CONTENT { emit_header_prefix!(Activities); }
        <INITIAL> "@Room Layout" sep => HEADER_CONTENT { emit_header_prefix!(RoomLayout); }
        <INITIAL> "@Tape Location" sep => HEADER_CONTENT { emit_header_prefix!(TapeLocation); }
        <INITIAL> "@Time Duration" sep => HEADER_CONTENT { emit_header_prefix!(TimeDuration); }
        <INITIAL> "@Time Start" sep => HEADER_CONTENT { emit_header_prefix!(TimeStart); }
        <INITIAL> "@Transcriber" sep => HEADER_CONTENT { emit_header_prefix!(Transcriber); }
        <INITIAL> "@Warning" sep => HEADER_CONTENT { emit_header_prefix!(Warning); }
        <INITIAL> "@Page" sep => PAGE_CONTENT { emit_header_prefix!(Page); }
        <INITIAL> "@Videos" sep => HEADER_CONTENT { emit_header_prefix!(Videos); }
        <INITIAL> "@Thumbnail" sep => HEADER_CONTENT { emit_header_prefix!(Thumbnail); }
        <INITIAL> "@T" sep => HEADER_CONTENT { emit_header_prefix!(T); }
        <INITIAL> "@Bck" sep => HEADER_CONTENT { emit_header_prefix!(Bck); }
        <INITIAL> "@PID" sep => HEADER_CONTENT { emit_header_prefix!(Pid); }
        <INITIAL> "@Font" sep => HEADER_CONTENT { emit_header_prefix!(Font); }
        <INITIAL> "@Window" sep => HEADER_CONTENT { emit_header_prefix!(Window); }
        <INITIAL> "@Color words" sep => HEADER_CONTENT { emit_header_prefix!(ColorWords); }

        // ── Optional-content headers (can appear with or without :\t) ──
        <INITIAL> "@Bg" sep => HEADER_CONTENT { emit_gem_prefix!(Bg); }
        <INITIAL> "@Bg" { emit_bare_gem_prefix!(Bg); }
        <INITIAL> "@Eg" sep => HEADER_CONTENT { emit_gem_prefix!(Eg); }
        <INITIAL> "@Eg" { emit_bare_gem_prefix!(Eg); }
        <INITIAL> "@G" sep => HEADER_CONTENT { emit_gem_prefix!(G); }
        <INITIAL> "@G" { emit_bare_gem_prefix!(G); }

        // ── Catch-all for unknown @headers ──
        // The name never ends in a space or tab: trailing whitespace after a
        // header name is left for HEADER_AFTER_NAME (or STRUCTURAL_TAIL) to
        // report, instead of becoming part of an unknown name.
        <INITIAL> "@" ([^\x00:\r\n]* [^\x00:\r\n \t])? => HEADER_AFTER_NAME {
            emit_unknown_header_prefix!();
        }

        // grammar.js: star = '*'
        <INITIAL> "*" => SPEAKER {
            emit!(Star);
        }

        // grammar.js: dependent tier starts with %label:\t
        // Dispatch to tier-specific conditions based on label.
        // Rich token: the entire %label:\t is one token, and the lexer
        // enters the correct content condition directly.
        // This avoids the parser having to inspect the label and re-lex.
        // ── Tier dispatch: each tier class gets its own lexer condition ──

        // Structured tiers (parsed into typed AST)
        <INITIAL> "%mor" sep => MOR_CONTENT { emit_dependent_prefix!(Mor); }
        <INITIAL> "%gra" sep => GRA_CONTENT { emit_dependent_prefix!(Gra); }
        <INITIAL> "%pho" sep => PHO_CONTENT { emit_dependent_prefix!(Pho); }
        <INITIAL> "%mod" sep => PHO_CONTENT { emit_dependent_prefix!(Mod); }
        <INITIAL> "%sin" sep => SIN_CONTENT { emit_dependent_prefix!(Sin); }

        // %wor uses MAIN_CONTENT rules, same word tokenization as main tier
        <INITIAL> "%wor" sep => MAIN_CONTENT { emit_dependent_prefix!(Wor); }

        // %com: text_with_bullets_and_pics (adds inline_pic)
        <INITIAL> "%com" sep => COM_CONTENT { emit_dependent_prefix!(Text); }

        // User-defined tiers (%x*): text_with_bullets
        // Must come before the catch-all since re2c uses first-match.
        <INITIAL> "%x" [a-zA-Z] [a-zA-Z0-9]* sep => USER_TIER_CONTENT {
            emit_dependent_prefix!(Text);
        }

        // Phon project tiers: text_with_bullets
        <INITIAL> "%modsyl" sep => TIER_CONTENT { emit_dependent_prefix!(Text); }
        <INITIAL> "%phosyl" sep => TIER_CONTENT { emit_dependent_prefix!(Text); }
        <INITIAL> "%phoaln" sep => TIER_CONTENT { emit_dependent_prefix!(Text); }

        // All other known tiers: text_with_bullets
        <INITIAL> "%" [a-zA-Z][a-zA-Z0-9]* sep => TIER_CONTENT {
            emit_dependent_prefix!(Text);
        }
        // Dependent tier prefix without :\t (malformed)
        <INITIAL> "%" [a-zA-Z][a-zA-Z0-9]* => TIER_AFTER_LABEL {
            emit!(IncompleteTierPrefix);
        }

        // A line prefix must start at column zero. Continuations have already
        // matched the global newline+tab rule and retain their previous mode.
        <INITIAL> [ \t]+ [^\x00\r\n]* {
            emit!(ErrorLine);
        }

        // Anything else at line start is an error.
        <INITIAL> [^\x00@*% \t\r\n] [^\x00\r\n]* {
            emit!(ErrorLine);
        }

        // ═══════════════════════════════════════════════════════
        // HEADER_AFTER_NAME, After @ prefix, expect : + tab or newline
        // grammar.js: header_sep (a colon, a tab and any extra spaces or
        // tabs, `sep` above); `value_header_sep` may add a continuation
        // (`value_lead`) when the value begins on the next line.
        // Some headers have no sep (@UTF8, @Begin, @End, @Blank, @New Episode)
        // ═══════════════════════════════════════════════════════

        <HEADER_AFTER_NAME> sep => HEADER_CONTENT {
            emit_prefix!(HeaderSep);
        }

        // Header with no colon, newline will reset to INITIAL via <*> rule.
        // ErrorHeaderAfterName catches junk after header name.
        <HEADER_AFTER_NAME> [^\x00:\r\n] {
            emit!(ErrorHeaderAfterName);
        }

        // ═══════════════════════════════════════════════════════
        // ID_CONTENT, @ID header body
        //
        // ULTRA-RICH TOKEN: The entire 10-field pipe-delimited content is
        // ONE token with tags marking each field boundary.
        //
        // Format: lang|corpus|speaker|age|sex|group|ses|role|education|custom|
        //
        // Tags: @t1=after lang, @t2=after corpus, ..., allowing zero-copy
        // field extraction: lang=input[start..t1], corpus=input[t1+1..t2], etc.
        // ═══════════════════════════════════════════════════════

        id_padding = (" " | ("\r\n" | [\r\n]) "\t" [ \t]*)*;
        id_field = id_padding [^\x00|\t\r\n]* id_padding;

        // A field never holds a tab: a tab marks only a line's start (CLAN
        // CHECK 132), and Tree-sitter refuses one in any field. Without the
        // exclusion a tab-only field was trimmed to an empty field and the
        // header accepted; now the line falls to ErrorInIdContent below.
        // A field may also be padded with a continuation (a line break and a
        // tab) at either edge, as grammar.js's `whitespaces` around each
        // field allows; `trim` removes it with the spaces. A continuation
        // inside a field's text is not padding, so no rule matches and the
        // line falls to ErrorInIdContent, as Tree-sitter refuses it.
        <ID_CONTENT> id_field @t1 "|" id_field @t2 "|" id_field @t3 "|" id_field @t4 "|" id_field @t5 "|" id_field @t6 "|" id_field @t7 "|" id_field @t8 "|" id_field @t9 "|" id_field "|" {
            // Tags mark pipe positions. Fields are between pipes.
            // Trim trailing whitespace from each field, CHAT convention
            // is that field content excludes trailing spaces.
            let end = self.cursor;
            return Some((Token::IdFields {
                language: yyinput[start..self.t1].trim(),
                corpus: yyinput[self.t1+1..self.t2].trim(),
                speaker: yyinput[self.t2+1..self.t3].trim(),
                age: yyinput[self.t3+1..self.t4].trim(),
                sex: yyinput[self.t4+1..self.t5].trim(),
                group: yyinput[self.t5+1..self.t6].trim(),
                ses: yyinput[self.t6+1..self.t7].trim(),
                role: yyinput[self.t7+1..self.t8].trim(),
                education: yyinput[self.t8+1..self.t9].trim(),
                custom: yyinput[self.t9+1..end-1].trim(), // -1 for trailing |
            }, start..end));
        }

        // Malformed @ID, doesn't have 10 pipe fields. Error recovery.
        <ID_CONTENT> [^\x00\r\n]+ {
            emit!(ErrorInIdContent);
        }

        // ═══════════════════════════════════════════════════════
        // TYPES_CONTENT, @Types header body
        //
        // RICH TOKEN: Three comma-separated fields.
        // Format: design, activity, group
        // ═══════════════════════════════════════════════════════

        // The grammar's fields are nonempty alphanumeric atoms. Optional
        // comma whitespace belongs to structure, outside the payload tags.
        types_field = [a-zA-Z0-9]+;
        // Around each comma: spaces or a continuation, grammar.js's optional
        // `whitespaces` (the same padding an `@ID` field may carry).
        <TYPES_CONTENT> @t1 types_field @t4 id_padding "," id_padding @t2 types_field @t5 id_padding "," id_padding @t3 types_field {
            // t1..t4 = design, t2..t5 = activity, t3..end = group
            let end = self.cursor;
            return Some((Token::TypesFields {
                design: &yyinput[self.t1..self.t4],
                activity: &yyinput[self.t2..self.t5],
                group: &yyinput[self.t3..end],
            }, start..end));
        }

        // Malformed @Types
        <TYPES_CONTENT> [^\x00\r\n]+ {
            emit!(ErrorInTypesContent);
        }

        // ═══════════════════════════════════════════════════════
        // HEADER_CONTENT, After colon+tab, capture header value
        // grammar.js: free_text = /[^\r\n]+/ (most headers)
        //             Some headers have structured content (ID, date, etc.)
        //             We capture as opaque text; parser structures it.
        // ═══════════════════════════════════════════════════════

        // Page has a numeric carrier, not arbitrary free text. Preserve valid
        // numeric references while keeping malformed payloads visible.
        <PAGE_CONTENT> [0-9]+ { emit!(HeaderContent); }
        <PAGE_CONTENT> [^\x00\r\n] { emit!(ErrorInHeaderContent); }

        <HEADER_CONTENT> [^\x00\r\n]+ {
            emit!(HeaderContent);
        }

        // grammar.js: OPTION_VALUE = /[^\s]+([ \t]+[^\s]+)*/, a value that
        // neither starts nor ends with whitespace; whitespace after it is an
        // error token, as the grammar has no place for it.
        <OPTION_CONTENT> [^\x00\r\n \t]+ ([ \t]+ [^\x00\r\n \t]+)* { emit!(HeaderContent); }
        <OPTION_CONTENT> [ \t]+ { emit!(ErrorInHeaderContent); }

        // ═══════════════════════════════════════════════════════
        // LANGUAGES_CONTENT, @Languages header body
        //
        // grammar.js: languages_contents = seq(language_code, repeat(seq(comma, ws, language_code)))
        // language_code = /[a-z]{2,4}/
        //
        // RICH TOKEN: Each language code is a separate token.
        // ═══════════════════════════════════════════════════════

        <LANGUAGES_CONTENT> lang_code {
            emit!(LanguageCode);
        }
        <LANGUAGES_CONTENT> "," { emit!(Comma); }
        <LANGUAGES_CONTENT> " "+ { emit!(Whitespace); }
        <LANGUAGES_CONTENT> [^\x00\r\n] { emit!(ErrorInLanguagesContent); }

        // ═══════════════════════════════════════════════════════
        // PARTICIPANTS_CONTENT, @Participants header body
        //
        // grammar.js: participants_contents = seq(participant, repeat(seq(comma, ws, participant)))
        // participant = seq(speaker, repeat(seq(ws, participant_word)))
        // speaker = /[A-Za-z0-9_\'+\-]+/
        // participant_word = /[^, \r\n\t]+/
        //
        // We lex: speaker codes, participant words, commas, whitespace.
        // The structure is: SPK Name Role, SPK Name Role, ...
        // ═══════════════════════════════════════════════════════

        <PARTICIPANTS_CONTENT> [^, \t\r\n\x00]+ {
            // Participant word (speaker code or name/role word)
            emit!(ParticipantWord);
        }
        <PARTICIPANTS_CONTENT> "," { emit!(Comma); }
        <PARTICIPANTS_CONTENT> " "+ { emit!(Whitespace); }
        <PARTICIPANTS_CONTENT> [^\x00\r\n] { emit!(ErrorInParticipantsContent); }

        // ═══════════════════════════════════════════════════════
        // MEDIA_CONTENT, @Media header body
        //
        // grammar.js: media_contents = seq(media_filename, optional(ws), comma, ws, media_type, optional(seq(comma, ws, media_status)))
        // media_filename = choice(quoted_url, TRIMMED_COMMA_FIELD)
        // media_type = choice('video', 'audio', 'missing', generic)
        // media_status = choice('missing', 'unlinked', 'notrans', generic)
        //
        // RICH TOKEN approach: lex each field separately.
        // ═══════════════════════════════════════════════════════

        <MEDIA_CONTENT> "\"" [^\x00"\r\n]+ "\"" {
            // Quoted filename
            emit!(MediaFilename);
        }
        <MEDIA_CONTENT> [^\x00,"\r\n \t] ([^\x00,\r\n]* [^\x00,\r\n \t])? {
            // Everything up to the comma: the filename, or a media type/status
            // word. DELIMITER-based, matching grammar.js, which stopped using an
            // allowlist on 2026-08-05 because `[a-zA-Z0-9_-]+` made a dot, a
            // space, a paren or any non-ASCII character unrepresentable and
            // reported the failure as E330.
            //
            // Interior spaces are IN (`name with space` is one filename); edge
            // whitespace is OUT, because the first and last character classes
            // both exclude it. That mirrors the grammar's media_filename token
            // exactly, and it is the reason the whitespace between fields stays
            // a Whitespace token below rather than being swallowed into the
            // word. A token carrying " audio" and a converter trimming it back
            // would be a lexer emitting a value it knows is wrong.
            emit!(MediaWord);
        }
        <MEDIA_CONTENT> "," { emit!(Comma); }
        <MEDIA_CONTENT> " "+ { emit!(Whitespace); }
        <MEDIA_CONTENT> [^\x00\r\n] { emit!(ErrorInMediaContent); }

        // ═══════════════════════════════════════════════════════
        // SPEAKER, After *, capture speaker code
        // grammar.js: speaker = /[A-Za-z0-9_\'+\-]+/
        // ═══════════════════════════════════════════════════════

        <SPEAKER> [A-Za-z0-9_'+\-]+ => TIER_SEP {
            emit!(Speaker);
        }

        <SPEAKER> [^\x00\r\n] {
            emit!(ErrorSpeaker);
        }

        // ═══════════════════════════════════════════════════════
        // TIER_AFTER_LABEL, After %label, expect : + tab
        // ═══════════════════════════════════════════════════════

        <TIER_AFTER_LABEL> sep {
            // Dispatch to tier-specific condition based on label.
            // The TierPrefix token already contains the label (e.g., "%mor").
            // Parser decides which condition to enter; lexer enters
            // a generic tier content mode.
            // For structured tiers, the parser will re-lex with a
            // specific start condition.

            // For now, enter TIER_CONTENT (generic text).
            // The parser can re-lex %mor, %gra, etc. with specific conditions.
            self.condition = YYC_TIER_CONTENT;
            let end = self.cursor;
            return Some((Token::TierSep(crate::token::PrefixToken::separated(
                yyinput, start, self.colon,
            )), start..end));
        }

        <TIER_AFTER_LABEL> [^\x00:\r\n] {
            emit!(ErrorTierAfterLabel);
        }

        // ═══════════════════════════════════════════════════════
        // TIER_SEP, After speaker code, expect : + tab
        // grammar.js: seq(colon, tab) between speaker and tier_body
        // ═══════════════════════════════════════════════════════

        <TIER_SEP> sep => MAIN_CONTENT {
            emit_prefix!(TierSep);
        }

        <TIER_SEP> [^\x00:\r\n] {
            emit!(ErrorTierSep);
        }

        // ═══════════════════════════════════════════════════════
        // MAIN_CONTENT, Main tier body
        // grammar.js: contents = repeat1(choice(whitespaces, content_item, separator, overlap_point))
        // ═══════════════════════════════════════════════════════

        // ── Whitespace ──
        // grammar.js: whitespaces = token(repeat1(choice(' ', /(\r\n|[\r\n])\t[ \t]*/)))
        // Tabs included: whether a tab here (on the main tier or `%wor`) is
        // extra whitespace or E370 is the model's `TierWhitespace::judge`
        // (`report_token_spacing`). `%mor` and `%gra` keep spaces only, as
        // Tree-sitter's `whitespaces` does: a mid-line tab there is recovery
        // in both parsers.
        <MAIN_CONTENT> [ \t]+ {
            emit!(Whitespace);
        }

        // ── Terminators (grammar.js: all with prec(10)) ──
        // Listed longest-first for re2c precedence.

        // Extended terminators, must come before single-char '+' compound marker
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+..." { emit!(TrailingOff); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+//." { emit!(SelfInterruption); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+/." { emit!(Interruption); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+//?" { emit!(SelfInterruptedQuestion); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+/?" { emit!(InterruptedQuestion); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+!?" { emit!(BrokenQuestion); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+\"/." { emit!(QuotedNewLine); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+\"." { emit!(QuotedPeriodSimple); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+..?" { emit!(TrailingOffQuestion); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "+." { emit!(BreakForCoding); }

        // Basic terminators
        // grammar.js: period = '.', question = '?', exclamation = '!'
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "." { emit!(Period); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "?" { emit!(Question); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "!" { emit!(Exclamation); }

        // CA terminators
        // grammar.js: ca_no_break = token(prec(10, '≈'))
        // grammar.js: ca_technical_break = token(prec(10, '\u224B'))
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "\u2248" { emit!(CaNoBreak); }
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "\u224B" { emit!(CaTechnicalBreak); }

        // ── Linkers (grammar.js: all with prec(10)) ──
        // These must come before single '+' compound marker.
        // grammar.js: linker_lazy_overlap = token(prec(10, '+<'))
        <MAIN_CONTENT> "+<" { emit!(LinkerLazyOverlap); }
        // grammar.js: linker_quick_uptake = token(prec(10, '++'))
        <MAIN_CONTENT> "++" { emit!(LinkerQuickUptake); }
        // grammar.js: linker_quick_uptake_overlap = token(prec(10, '+^'))
        <MAIN_CONTENT> "+^" { emit!(LinkerQuickUptakeOverlap); }
        // grammar.js: linker_quotation_follows = token(prec(10, '+"'))
        <MAIN_CONTENT> "+\"" { emit!(LinkerQuotationFollows); }
        // grammar.js: linker_self_completion = token(prec(10, '+,'))
        <MAIN_CONTENT> "+," { emit!(LinkerSelfCompletion); }
        // grammar.js: ca_no_break_linker = token(prec(10, '+≈'))
        <MAIN_CONTENT> "+\u2248" { emit!(CaNoBreakLinker); }
        // grammar.js: ca_technical_break_linker = token(prec(10, '+≋'))
        <MAIN_CONTENT> "+\u224B" { emit!(CaTechnicalBreakLinker); }

        // ── Annotations (grammar.js: atomic tokens) ──
        // These are complete bracket annotations lexed as single tokens.

        // grammar.js: retrace_complete = token('[//]')
        <MAIN_CONTENT> "[//]" { emit!(RetraceComplete); }
        // grammar.js: retrace_partial = token('[/]')
        <MAIN_CONTENT> "[/]" { emit!(RetracePartial); }
        // grammar.js: retrace_multiple = token('[///]')
        <MAIN_CONTENT> "[///]" { emit!(RetraceMultiple); }
        // grammar.js: retrace_reformulation = token('[/-]')
        <MAIN_CONTENT> "[/-]" { emit!(RetraceReformulation); }
        // grammar.js: scoped_stressing = token('[!]')
        <MAIN_CONTENT> "[!]" { emit!(ScopedStressing); }
        // grammar.js: scoped_contrastive_stressing = token('[!!]')
        <MAIN_CONTENT> "[!!]" { emit!(ScopedContrastiveStressing); }
        // grammar.js: scoped_uncertain = token('[?]')
        <MAIN_CONTENT> "[?]" { emit!(ScopedUncertain); }
        // grammar.js: exclude_marker = token('[e]')
        <MAIN_CONTENT> "[e]" { emit!(ExcludeMarker); }

        // grammar.js: code_switch_annotation = seq('[@s', optional(seq(':', language_code)), code_switch_close)
        // Split in two so the bare form carries no payload at all, matching the
        // model's `CodeSwitchSpan::{Shortcut, Explicit}`. The explicit rule is
        // listed first: re2c prefers the longest match, but stating the more
        // specific pattern first keeps the intent readable.
        // `lang_code` is what makes the `LanguageCode::new(..).expect()` in
        // `convert/items.rs` honest rather than a latent panic: a looser pattern
        // here would admit text the constructor rejects. The two backends must
        // also ADMIT the same token shape, or the equivalence harness reports a
        // divergence that is really a lexer disagreement.
        // Padding before the `]` is trimmed (`bracket_close`), as grammar.js's
        // `code_switch_close` trims it.
        <MAIN_CONTENT> "[@s:" @t1 lang_code @t2 bracket_close { emit_t1t2!(CodeSwitchExplicit); }
        <MAIN_CONTENT> "[@s" bracket_close { emit!(CodeSwitchShortcut); }
        // grammar.js: freecode = token(/\[\^ [^\]\r\n]+\]/)
        // Must come before ca_continuation_marker since [^c] is a special case of freecode.
        // Tag marks the content (between [^ and ])
        // Untrimmed, like the Tree-sitter parser's payload: the shared
        // model's `Freecode::from_lexed` trims the padding at both edges, so
        // the two parsers cannot trim differently.
        <MAIN_CONTENT> "[^ " @t1 [^\x00\]\r\n]+ @t2 "]" {
            let end = self.cursor;
            let token = crate::token::Extracted::from_lexed(
                &yyinput[self.t1..self.t2], &yyinput[start..end],
            );
            return Some((Token::Freecode(token), start..end));
        }

        // grammar.js: ca_continuation_marker = token('[^c]')
        <MAIN_CONTENT> "[^c]" { emit!(CaContinuationMarker); }

        // grammar.js: error_marker_annotation = token(prec(8, /\[\*[^\]]*\]/))
        // Content can contain spaces (e.g., [* s: ur]), so only exclude ] and NUL.
        <MAIN_CONTENT> "[*" " "? @t1 [^\x00\]]* @t2 "]" { emit_t1t2!(ErrorMarkerAnnotation); }

        // grammar.js: indexed_overlap_precedes/follows, tag marks optional index digit
        <MAIN_CONTENT> "[<" " "? @t1 [1-9]? @t2 " "? "]" { emit_t1t2!(OverlapPrecedes); }
        <MAIN_CONTENT> "[>" " "? @t1 [1-9]? @t2 " "? "]" { emit_t1t2!(OverlapFollows); }

        // Annotations with content, tags extract content directly (zero-copy).
        <MAIN_CONTENT> "[= " " "* @t1 ann_text @t2 bracket_close { emit_t1t2!(ExplanationAnnotation); }
        <MAIN_CONTENT> "[=! " " "* @t1 ann_text @t2 bracket_close { emit_t1t2!(ParaAnnotation); }
        <MAIN_CONTENT> "[=? " " "* @t1 ann_text @t2 bracket_close { emit_t1t2!(AltAnnotation); }
        <MAIN_CONTENT> "[% " " "* @t1 ann_text @t2 bracket_close { emit_t1t2!(PercentAnnotation); }

        <MAIN_CONTENT> "[+ " " "* @t1 ann_text? @t2 bracket_close {
            let end = self.cursor;
            let postcode = crate::token::PostcodeToken::from_lexed(
                &yyinput[self.t1..self.t2], &yyinput[start..end]);
            return Some((Token::Postcode(postcode), start..end));
        }

        <MAIN_CONTENT> "[- " @t1 lang_code @t2 bracket_close { emit_t1t2!(Langcode); }

        // Leave replacement words and the closing bracket in the token stream.
        // The existing word grammar admits their structure exactly once.
        <MAIN_CONTENT> "[:" { emit!(ReplacementBegin); }

        // ── Pauses (grammar.js: pause_token with prec(10)) ──
        // grammar.js: token(prec(10, choice('(.)', '(..)', '(...)', TIMED_PAUSE)))
        <MAIN_CONTENT> "(...)" { let end = self.cursor;
            let pause = crate::token::PauseLexeme::from_lexed(&yyinput[start..end], start, end);
            return Some((Token::PauseLong(pause), start..end)); }
        <MAIN_CONTENT> "(..)" { let end = self.cursor;
            let pause = crate::token::PauseLexeme::from_lexed(&yyinput[start..end], start, end);
            return Some((Token::PauseMedium(pause), start..end)); }
        <MAIN_CONTENT> "(.)" { let end = self.cursor;
            let pause = crate::token::PauseLexeme::from_lexed(&yyinput[start..end], start, end);
            return Some((Token::PauseShort(pause), start..end)); }
        // PauseTimed: tags mark the numeric content
        <MAIN_CONTENT> "(" @t1 ([0-9]+ ":")? ([0-9]+ "." [0-9]* | "." [0-9]+) @t2 ")" { let end = self.cursor;
            let pause = crate::token::PauseLexeme::from_lexed(&yyinput[self.t1..self.t2], start, end);
            return Some((Token::PauseTimed(pause), start..end)); }

        // NOTE: Shortening and ErrorUnclosedParen rules moved AFTER the Word
        // rules (below) so that standalone `(parens)` matches as a rich Word
        // token. The Word rule's w_body includes w_short, so it handles
        // shortenings within word bodies AND standalone shortenings.

        // ── Separators (grammar.js: non_colon_separator) ──
        <MAIN_CONTENT> "," { emit!(Comma); }
        <MAIN_CONTENT> ";" { emit!(Semicolon); }
        // grammar.js: tag_marker = token(prec(10, '\u201E'))
        <MAIN_CONTENT> "\u201E" { emit!(TagMarker); }
        // grammar.js: vocative_marker = token(prec(10, '\u2021'))
        <MAIN_CONTENT> "\u2021" { emit!(VocativeMarker); }
        // grammar.js: unmarked_ending = token(prec(10, '\u221E'))
        <MAIN_CONTENT> "\u221E" { emit!(UnmarkedEnding); }
        // grammar.js: uptake_symbol = token(prec(10, '\u2261'))
        <MAIN_CONTENT> "\u2261" { emit!(UptakeSymbol); }

        // Intonation contours (grammar.js: all prec(10))
        <MAIN_CONTENT> "\u21D7" { emit!(RisingToHigh); }
        <MAIN_CONTENT> "\u2197" { emit!(RisingToMid); }
        <MAIN_CONTENT> "\u2192" { emit!(LevelPitch); }
        <MAIN_CONTENT> "\u2198" { emit!(FallingToMid); }
        <MAIN_CONTENT> "\u21D8" { emit!(FallingToLow); }

        // ── Groups ──
        // grammar.js: less_than = '<', greater_than = '>'
        <MAIN_CONTENT> "<" { emit!(LessThan); }
        <MAIN_CONTENT> ">" { emit!(GreaterThan); }

        // grammar.js: left_double_quote = token(prec(10, '\u201C'))
        <MAIN_CONTENT> "\u201C" { emit!(LeftDoubleQuote); }
        // grammar.js: right_double_quote = token(prec(10, '\u201D'))
        <MAIN_CONTENT> "\u201D" { emit!(RightDoubleQuote); }

        // grammar.js: illegal_curly_quote = token(prec(10, choice(U+2018, U+2019)))
        // Curly single quotes (U+2018/U+2019) are NOT legal word characters
        // (excluded from the ws_first/ws_rest word classes and the inline
        // word rules below); they surface as a recognized IllegalCurlyQuote
        // token so the parser can emit E256 (CLAN CHECK 138/139) instead of
        // silently absorbing them. Unlike the curly doubles, these are never
        // delimiters, so there is no group. This rule precedes the MAIN_CONTENT
        // error fallback, so it wins the tie on the single-codepoint match.
        <MAIN_CONTENT> "\u2018" { emit!(IllegalCurlyQuote); }
        <MAIN_CONTENT> "\u2019" { emit!(IllegalCurlyQuote); }

        // ═══════════════════════════════════════════════════════
        // WORD, Rich token matching a complete word.
        //
        // grammar.js: standalone_word = prefix? word_body form_marker? lang_suffix? pos_tag?
        //
        // Tags mark field boundaries for zero-copy extraction:
        //   @t1 = end of prefix (if present) / start of body
        //   @t2 = end of body
        //   @t3..@t4 = form marker content (without @)
        //   @t5 = start of lang suffix codes (after @s:)
        //   @t6 = start of POS tag content (after $)
        //
        // re2c longest-match ensures terminators (+..., +/., etc.) and
        // linkers (+<, ++, etc.) are NOT consumed by the + in compounds,
        // because + in the word body requires a following w_atom.
        // ═══════════════════════════════════════════════════════

        // ── Standalone overlap points (must come BEFORE Word rule) ──
        // When ⌈2 has whitespace after it, both the Word rule and the overlap rule
        // match the same 2 chars. re2c first-rule wins, so overlap must come first.
        <MAIN_CONTENT> "\u2308" [1-9]? { emit!(OverlapTopBegin); }    // ⌈
        <MAIN_CONTENT> "\u2309" [1-9]? { emit!(OverlapTopEnd); }      // ⌉
        <MAIN_CONTENT> "\u230A" [1-9]? { emit!(OverlapBottomBegin); } // ⌊
        <MAIN_CONTENT> "\u230B" [1-9]? { emit!(OverlapBottomEnd); }   // ⌋

        // Word with a category prefix. One rule per prefix, so each action
        // states the prefix it matched (`WordPrefix`) and no token can carry
        // one the grammar does not have. The prefixes are disjoint, and the
        // prefixed rules precede the unprefixed one, as the optional prefix of
        // a single rule would have been taken greedily.
        <MAIN_CONTENT> "&-" @t1 w_body @t2 ("@" @t3 w_form_code (":" [a-zA-Z0-9_]+)? @t4)? ("@s" (":" @t5 [a-z][a-z][a-z]? ([+&] [a-z][a-z][a-z]?)*)? @t6)? ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_word!(Some(crate::token::WordPrefix::AmpersandDash), self.t1);
        }
        <MAIN_CONTENT> "&~" @t1 w_body @t2 ("@" @t3 w_form_code (":" [a-zA-Z0-9_]+)? @t4)? ("@s" (":" @t5 [a-z][a-z][a-z]? ([+&] [a-z][a-z][a-z]?)*)? @t6)? ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_word!(Some(crate::token::WordPrefix::AmpersandTilde), self.t1);
        }
        <MAIN_CONTENT> "&+" @t1 w_body @t2 ("@" @t3 w_form_code (":" [a-zA-Z0-9_]+)? @t4)? ("@s" (":" @t5 [a-z][a-z][a-z]? ([+&] [a-z][a-z][a-z]?)*)? @t6)? ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_word!(Some(crate::token::WordPrefix::AmpersandPlus), self.t1);
        }

        // Word with zero prefix (0 followed by word body)
        <MAIN_CONTENT> "0" @t1 w_body @t2 ("@" @t3 w_form_code (":" [a-zA-Z0-9_]+)? @t4)? ("@s" (":" @t5 [a-z][a-z][a-z]? ([+&] [a-z][a-z][a-z]?)*)? @t6)? ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_word!(Some(crate::token::WordPrefix::Zero), self.t1);
        }

        // Word without prefix (body starts immediately)
        <MAIN_CONTENT> w_body @t2 ("@" @t3 w_form_code (":" [a-zA-Z0-9_]+)? @t4)? ("@s" (":" @t5 [a-z][a-z][a-z]? ([+&] [a-z][a-z][a-z]?)*)? @t6)? ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_word!(None, start);
        }

        // Keep a complete word for malformed suffixes instead of splitting
        // off an error token and losing the entire utterance to E321. The
        // declared-marker rules above win equal-length matches; this path
        // preserves the source and suffix boundaries for shared validation.
        // One rule per prefix, as above, prefixed rules first.
        <MAIN_CONTENT> "&-" @t1 w_body @t2 "@" @t3 (form_candidate | repeated_form_candidate | "") @t4 ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_malformed_suffix_word!(Some(crate::token::WordPrefix::AmpersandDash));
        }
        <MAIN_CONTENT> "&~" @t1 w_body @t2 "@" @t3 (form_candidate | repeated_form_candidate | "") @t4 ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_malformed_suffix_word!(Some(crate::token::WordPrefix::AmpersandTilde));
        }
        <MAIN_CONTENT> "&+" @t1 w_body @t2 "@" @t3 (form_candidate | repeated_form_candidate | "") @t4 ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_malformed_suffix_word!(Some(crate::token::WordPrefix::AmpersandPlus));
        }
        <MAIN_CONTENT> "0" @t1 w_body @t2 "@" @t3 (form_candidate | repeated_form_candidate | "") @t4 ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_malformed_suffix_word!(Some(crate::token::WordPrefix::Zero));
        }
        <MAIN_CONTENT> @t1 w_body @t2 "@" @t3 (form_candidate | repeated_form_candidate | "") @t4 ("$" @t7 [a-zA-Z:]+ @t8)? {
            emit_malformed_suffix_word!(None);
        }

        // NOTE: Shortening sub-token rule removed, shadowed by Word rules above.
        // `(parens)` is matched as part of w_body by the Word rule at higher priority.

        // Unclosed paren, error recovery
        <MAIN_CONTENT> "(" [^\x00 \t\r\n)]* {
            emit!(ErrorUnclosedParen);
        }

        // ── Word sub-tokens (kept for body re-lexing and standalone use) ──

        // ── Word prefixes ──
        // grammar.js: word_prefix = choice(token('&-'), token('&~'), token('&+'))
        <MAIN_CONTENT> "&-" { emit!(PrefixFiller); }
        <MAIN_CONTENT> "&~" { emit!(PrefixNonword); }
        <MAIN_CONTENT> "&+" { emit!(PrefixFragment); }

        // grammar.js: event = seq(event_marker, event_segment+)
        // Single token: &= followed by one or more event segment chars.
        // Event segments allow colon (for &=clears:throat) but exclude
        // all structural chars (brackets, CA symbols, etc.).
        <MAIN_CONTENT> "&=" @t1 ev_char+ @t2 { emit_t1t2!(Event); }

        // grammar.js: zero = token(prec(3, '0'))
        <MAIN_CONTENT> "0" { emit!(Zero); }

        // ── Standalone colon = separator (not lengthening) ──
        // grammar.js: colon = ':' (separator); lengthening is word-internal only
        // Inside word bodies, `:` is handled by w_body's w_atom ":"+.
        // Standalone `:` between words is a separator.
        <MAIN_CONTENT> ":" { emit!(Colon); }

        // Lengthening sub-token: multiple colons that didn't match as part of
        // a word body. This is a fallback, normally `::` appears inside words.
        <MAIN_CONTENT> ":"+ { emit!(Lengthening); }

        // grammar.js: compound marker = '+' (in _word_marker)
        // Must come after all +X terminators/linkers above.
        <MAIN_CONTENT> "+" { emit!(CompoundMarker); }

        // grammar.js: overlap_point = token(prec(5, /[\u2308\u2309\u230A\u230B][1-9]?/))
        // (Standalone overlap rules moved above Word rules for priority.
        // These remain as comments for reference; body-internal overlaps
        // are handled by the Word rule's w_overlap pattern.)

        // NOTE: Stress marker sub-token rules removed, shadowed by Word rule
        // which matches ˈ and ˌ as part of w_body.

        // grammar.js: syllable_pause = '^'
        <MAIN_CONTENT> "^" { emit!(SyllablePause); }

        // grammar.js: tilde = '~'
        <MAIN_CONTENT> "~" { emit!(Tilde); }

        // grammar.js: underline_begin = token(prec(5, '\u0002\u0001'))
        <MAIN_CONTENT> "\u0002\u0001" { emit!(UnderlineBegin); }
        // grammar.js: underline_end = token(prec(5, '\u0002\u0002'))
        <MAIN_CONTENT> "\u0002\u0002" { emit!(UnderlineEnd); }

        // ── CA elements (one token per type for zero-dispatch conversion) ──
        <MAIN_CONTENT> "\u2260" { emit!(CaBlockedSegments); }   // ≠
        <MAIN_CONTENT> "\u223E" { emit!(CaConstriction); }      // ∾
        <MAIN_CONTENT> "\u2051" { emit!(CaHardening); }         // ⁑
        <MAIN_CONTENT> "\u2907" { emit!(CaHurriedStart); }      // ⤇
        <MAIN_CONTENT> "\u2219" { emit!(CaInhalation); }        // ∙
        <MAIN_CONTENT> "\u2368" { emit!(CaLaughInWord); }       // ⍨
        <MAIN_CONTENT> "\u2193" { emit!(CaPitchDown); }         // ↓
        <MAIN_CONTENT> "\u21BB" { emit!(CaPitchReset); }        // ↻
        <MAIN_CONTENT> "\u2191" { emit!(CaPitchUp); }           // ↑
        <MAIN_CONTENT> "\u2906" { emit!(CaSuddenStop); }        // ⤆

        // ── CA delimiters (one token per type for zero-dispatch conversion) ──
        <MAIN_CONTENT> "\u2047" { emit!(CaUnsure); }            // ⁇
        <MAIN_CONTENT> "\u00A7" { emit!(CaPrecise); }           // §
        <MAIN_CONTENT> "\u204E" { emit!(CaCreaky); }            // ⁎
        <MAIN_CONTENT> "\u00B0" { emit!(CaSofter); }            // °
        <MAIN_CONTENT> "\u21AB" { emit!(CaSegmentRepetition); } // ↫
        <MAIN_CONTENT> "\u2206" { emit!(CaFaster); }            // ∆
        <MAIN_CONTENT> "\u2207" { emit!(CaSlower); }            // ∇
        <MAIN_CONTENT> "\u222C" { emit!(CaWhisper); }           // ∬
        <MAIN_CONTENT> "\u222E" { emit!(CaSinging); }           // ∮
        <MAIN_CONTENT> "\u2581" { emit!(CaLowPitch); }          // ▁
        <MAIN_CONTENT> "\u2594" { emit!(CaHighPitch); }         // ▔
        <MAIN_CONTENT> "\u25C9" { emit!(CaLouder); }            // ◉
        <MAIN_CONTENT> "\u263A" { emit!(CaSmileVoice); }        // ☺
        <MAIN_CONTENT> "\u264B" { emit!(CaBreathyVoice); }      // ♋
        <MAIN_CONTENT> "\u2365" { emit!(CaYawn); }              // ⍥

        // ── Word suffix markers (tagged) ──
        // grammar.js: form_marker = token.immediate(/@(?:u|b|...|z)(?::[a-zA-Z0-9_]+)?/)
        // t1 = start of marker type, t2 = end of marker type (before optional :suffix)
        <MAIN_CONTENT> "@" @t1 w_form_code @t2 (":" [a-zA-Z0-9_]+)? {
            emit_t1!(FormMarker);
        }

        // grammar.js: word_lang_suffix = token.immediate(/@s(?::[a-z]{2,3}(?:[+&][a-z]{2,3})*)?/)
        // t1 = start of language code(s) after @s:
        <MAIN_CONTENT> "@s" (":" @t1 [a-z][a-z][a-z]? ([+&] [a-z][a-z][a-z]?)*)? {
            // Bare @s → None (shortcut). @s:eng+zho → Some("eng+zho").
            let end = self.cursor;
            let codes = if self.t1 != NONE { Some(&yyinput[self.t1..end]) } else { None };
            let suffix = crate::token::LangSuffix::from_lexed(codes, &yyinput[start..end]);
            return Some((Token::WordLangSuffix(suffix), start..end));
        }

        // grammar.js: pos_tag = seq(token.immediate('$'), /[a-zA-Z:]+/)
        // t1 = start of tag content after $
        <MAIN_CONTENT> "$" @t1 [a-zA-Z:]+ { emit_t1!(PosTag); }

        // ── Media bullet (RICH TOKEN with tagged timestamps) ──
        // grammar.js: bullet = seq(bullet_start, start_time, '_', end_time, bullet_end)
        // Tags mark start_time and end_time boundaries for zero-copy extraction.
        // Legacy skip suffixes are not timing bullets in the supported syntax.
        <MAIN_CONTENT, MOR_CONTENT, GRA_CONTENT, TIER_CONTENT, COM_CONTENT, USER_TIER_CONTENT> "\u0015" @t1 [0-9]+ @t2 "_" @t3 [0-9]+ @t4 "\u0015" {
            let end = self.cursor;
            return Some((Token::MediaBullet {
                bullet: crate::token::MediaBulletToken::from_lexed(
                    &yyinput[start..end],
                    &yyinput[self.t1..self.t2],
                    &yyinput[self.t3..self.t4],
                ),
            }, start..end));
        }

        // ── PHO/SIN group delimiters ──
        // grammar.js: pho_begin_group = '‹' (U+2039), pho_end_group = '›' (U+203A)
        <MAIN_CONTENT> "\u2039" { emit!(PhoGroupBegin); }
        <MAIN_CONTENT> "\u203A" { emit!(PhoGroupEnd); }
        // grammar.js: sin_begin_group = '〔' (U+3014), sin_end_group = '〕' (U+3015)
        <MAIN_CONTENT> "\u3014" { emit!(SinGroupBegin); }
        <MAIN_CONTENT> "\u3015" { emit!(SinGroupEnd); }

        // grammar.js: long_feature_begin = seq('&', '{l=', label)
        // grammar.js: long_feature_end = seq('&', '}l=', label)
        // Rich token with tag marking label start.
        <MAIN_CONTENT> "&{l=" @t1 scope_label_char+ { emit_t1!(LongFeatureBegin); }
        <MAIN_CONTENT> "&}l=" @t1 scope_label_char+ { emit_t1!(LongFeatureEnd); }

        // grammar.js: nonvocal_simple = seq('&', '{n=', label, '}')
        // Must come before nonvocal_begin (re2c longest match: &{n=BANG} > &{n=BANG)
        <MAIN_CONTENT> "&{n=" @t1 scope_label_char+ @t2 "}" { emit_t1t2!(NonvocalSimple); }

        // grammar.js: nonvocal_begin = seq('&', '{n=', label)
        // grammar.js: nonvocal_end = seq('&', '}n=', label)
        <MAIN_CONTENT> "&{n=" @t1 scope_label_char+ { emit_t1!(NonvocalBegin); }
        <MAIN_CONTENT> "&}n=" @t1 scope_label_char+ { emit_t1!(NonvocalEnd); }

        // grammar.js: other_spoken_event = seq(ampersand, star, speaker, colon, standalone_word)
        // Admit only the speaker prefix here. The next token uses the ordinary
        // word rules, and the parser consumes their structured word result.
        // Keeping a second whole-word pattern here let its raw text bypass
        // word admission and validation. Tags retain the speaker and prefix
        // lexeme; the parser requires adjacency to the source-owned word.
        <MAIN_CONTENT> "&*" @t1 [A-Za-z0-9_'+\-]+ @t2 ":" { emit_t1t2!(OtherSpokenPrefix); }

        // grammar.js: ampersand = '&' (bare, for constructs not caught above)
        <MAIN_CONTENT> "&" { emit!(Ampersand); }

        // grammar.js: left_bracket = '['
        // An annotation whose marker no rule above recognised. LAST of the
        // bracket rules on purpose: re2c takes the longest match and, on a
        // tie, the rule written first, so every specific form above still
        // wins for its own text. Exclude nested brackets, and exclude a colon
        // immediately after `[` so a longer unknown-annotation match cannot
        // swallow the structured replacement opener and its word tokens.
        //
        // The unknown annotation token lets the parser report the whole
        // unreadable annotation, including forms such as `[@ xyz]`.
        // See spec/rules/E207/README.md for the authored examples.
        <MAIN_CONTENT> "[" @t1 [^:\x00[\]\r\n] [^\x00[\]\r\n]* @t2 "]" { emit_t1t2!(UnknownAnnotation); }

        <MAIN_CONTENT> "[" { emit!(LeftBracket); }
        // grammar.js: right_bracket = ']'
        <MAIN_CONTENT> "]" { emit!(RightBracket); }

        // Every admitted word segment is already covered by the higher-priority
        // rich Word rules through w_text. Unmatched characters reach the error
        // rule below; a second text fallback would bypass the registry boundary.

        // ═══════════════════════════════════════════════════════
        // MOR_CONTENT, %mor tier body
        //
        // RICH TOKENS: Each mor_word (POS|lemma[-feat]*) is emitted as a SINGLE
        // MorWord token. Tags mark internal boundaries for zero-copy extraction.
        // The parser never re-scans mor word internals.
        //
        // grammar.js: mor_word = seq(mor_pos, '|', mor_lemma, repeat(seq('-', mor_feature_value)))
        // grammar.js: mor_content = seq(mor_word, repeat(seq('~', mor_word)))
        //
        // Token stream for "pron|it~aux|be-Fin ." is:
        //   MorWord("pron|it"), MorTilde("~"), MorWord("aux|be-Fin"), Whitespace, Period
        // NOT: MorPos, Pipe, MorSegment, MorTilde, MorPos, Pipe, MorSegment, Hyphen, ...
        // ═══════════════════════════════════════════════════════

        // One rich token for grammar.js mor_word = mor_pos "|" mor_lemma
        // mor_feature*. The lemma's FIRST character has stricter admission
        // than later characters; treating all payload bytes alike admitted
        // legacy angle-bracket prefixes such as noun|<sos>tos (E316).
        // Features require a value after every hyphen. Interior !, = and
        // commas remain opaque lemma/feature content as in the grammar.
        // mor_pos_char, mor_lemma_first and mor_lemma_rest come from the
        // symbol registry (generated_symbol_sets.re), shared with grammar.js
        // and the model's PosCategory and MorStem admissions.
        mor_feature = "-" mor_lemma_rest+;
        <MOR_CONTENT> mor_pos_char+ @t1 "|" @t2 mor_lemma_first mor_lemma_rest* mor_feature* {
            let end = self.cursor;
            return Some((Token::MorWord {
                pos: &yyinput[start..self.t1],
                lemma_features: &yyinput[self.t2..end],
            }, start..end));
        }

        // Tilde (clitic separator between mor words)
        <MOR_CONTENT> "~" { emit!(MorTilde); }

        // Whitespace between mor items
        <MOR_CONTENT> " "+ { emit!(Whitespace); }

        // ═══════════════════════════════════════════════════════
        // GRA_CONTENT, %gra tier body
        //
        // RICH TOKENS: Each gra_relation (index|head|RELATION) is emitted as
        // a SINGLE GraRelation token with tags marking field boundaries.
        //
        // grammar.js: gra_relation = seq(gra_index, '|', gra_head, '|', gra_relation_name)
        // ═══════════════════════════════════════════════════════

        // Rich GraRelation token: index|head|RELATION
        // Tags mark pipe positions for zero-copy field extraction.
        <GRA_CONTENT> [0-9]+ @t1 "|" @t2 [0-9]+ @t3 "|" @t4 [A-Z][A-Z0-9\-]* {
            let end = self.cursor;
            return Some((Token::GraRelation {
                index: &yyinput[start..self.t1],
                head: &yyinput[self.t2..self.t3],
                relation: &yyinput[self.t4..end],
            }, start..end));
        }

        <GRA_CONTENT> " "+ { emit!(Whitespace); }

        // ═══════════════════════════════════════════════════════
        // PHO_CONTENT, %pho/%mod tier body
        //
        // grammar.js: pho_groups = seq(pho_group, repeat(ws, pho_group))
        // grammar.js: pho_words = pho_word
        // grammar.js: pho_word = every token outside the delimiters
        //
        // RICH TOKEN: pho_word is one whole source word, any run of
        // characters other than whitespace, the group delimiters ‹ › and the
        // bullet delimiter: exactly what the model's `PhoWord::new` admits.
        // `pho_word_char` is generated from the symbol registry's
        // `pho_word_forbidden_symbols`, as grammar.js's `pho_word` is.
        // What is inside the word (D8 under Phon rule 4.1, E773) is judged
        // after parsing, one word at a time, so
        // a dangling or doubled plus, a colon or an unlisted character no
        // longer refuses the whole tier. Pauses are words of this class too.
        // ═══════════════════════════════════════════════════════

        <PHO_CONTENT> pho_word_char+ {
            emit!(PhoWord);
        }

        // PHO group delimiters
        <PHO_CONTENT> "\u2039" { emit!(PhoGroupBegin); }
        <PHO_CONTENT> "\u203A" { emit!(PhoGroupEnd); }

        <PHO_CONTENT> " "+ { emit!(Whitespace); }

        // ═══════════════════════════════════════════════════════
        // SIN_CONTENT, %sin tier body
        //
        // grammar.js: sin_word = choice(zero, /[a-zA-Z0-9:_-]+/)
        // Group delimiters: 〔 〕
        // ═══════════════════════════════════════════════════════

        // Any alphanumeric word with colons, as the CHAT manual describes a
        // %sin word, including one that begins with `0` (`0GRAB`); `0` alone
        // (no gesture) is the same token, told apart by its text.
        <SIN_CONTENT> [a-zA-Z0-9:_\-]+ {
            emit!(SinWord);
        }

        // NOTE: SIN_CONTENT Zero rule removed, shadowed by SinWord rule above
        // which matches "0" via [a-zA-Z0-9:_\-]+.

        <SIN_CONTENT> "\u3014" { emit!(SinGroupBegin); }
        <SIN_CONTENT> "\u3015" { emit!(SinGroupEnd); }

        <SIN_CONTENT> " "+ { emit!(Whitespace); }

        // WOR_CONTENT is not needed, %wor uses MAIN_CONTENT rules directly.
        // The dispatch in INITIAL sends %wor:\t → MAIN_CONTENT.

        // ═══════════════════════════════════════════════════════
        // TIER_CONTENT, Standard dependent tier body (text_with_bullets)
        // grammar.js: text_with_bullets = repeat1(choice(text_segment, inline_bullet, continuation))
        // grammar.js: text_segment = /[^\u0015\r\n]+/
        // Used by: %act, %add, %cod, %err, %exp, %gpx, %int, %sit, %spa,
        //          %tim, %alt, %coh, %def, %fac, %flo, %gls, %ort, %par,
        //          %modsyl, %phosyl, %phoaln
        // ═══════════════════════════════════════════════════════

        <TIER_CONTENT> [^\x00\u0015\r\n]+ {
            emit!(TextSegment);
        }

        // ═══════════════════════════════════════════════════════
        // COM_CONTENT, %com tier body (text_with_bullets_and_pics)
        // grammar.js: text_with_bullets_and_pics = repeat1(choice(
        //   text_segment, inline_bullet, inline_pic, continuation))
        // Identical to TIER_CONTENT but adds inline_pic support.
        // ═══════════════════════════════════════════════════════

        // grammar.js: inline_pic = token(/\u0015%pic:"[a-zA-Z0-9][a-zA-Z0-9\/\-_'.]*"\u0015/)
        <COM_CONTENT> "\u0015%pic:\"" @t1 [a-zA-Z0-9] [a-zA-Z0-9/\-_'.]* @t2 "\"" "\u0015" {
            emit_t1t2!(InlinePic);
        }

        <COM_CONTENT> [^\x00\u0015\r\n]+ {
            emit!(TextSegment);
        }

        // ═══════════════════════════════════════════════════════
        // USER_TIER_CONTENT, User-defined tier body (%x*)
        // grammar.js: x_dependent_tier uses text_with_bullets
        // Currently identical to TIER_CONTENT. Having a separate
        // condition lets us evolve user-defined tier handling
        // independently (e.g., opaque text if needed).
        // ═══════════════════════════════════════════════════════

        <USER_TIER_CONTENT> [^\x00\u0015\r\n]+ {
            emit!(TextSegment);
        }

        // ═══════════════════════════════════════════════════════
        // PER-CONDITION ERROR FALLBACKS
        //
        // Each condition has a single-character catch-all that:
        // 1. Emits a context-specific error token
        // 2. Stays in the same condition (continues lexing)
        // 3. Consumes exactly ONE character to make progress
        //
        // The parser uses these error tokens to report diagnostics
        // with context about WHERE the error occurred.
        // ═══════════════════════════════════════════════════════

        // MAIN_CONTENT: unexpected char in main tier body.
        // Excludes \r\n\x00 so newline/EOF rules (<*>) still fire.
        <MAIN_CONTENT> [^\x00\r\n] { emit!(ErrorInMainContent); }

        // MOR_CONTENT: unexpected char in %mor tier body
        <MOR_CONTENT> [^\x00\r\n] { emit!(ErrorInMorContent); }

        // GRA_CONTENT: unexpected char in %gra tier body
        <GRA_CONTENT> [^\x00\r\n] { emit!(ErrorInGraContent); }

        // PHO_CONTENT: unexpected char in %pho tier body
        <PHO_CONTENT> [^\x00\r\n] { emit!(ErrorInPhoContent); }

        // SIN_CONTENT: unexpected char in %sin tier body
        <SIN_CONTENT> [^\x00\r\n] { emit!(ErrorInSinContent); }

        // TIER_CONTENT: unexpected char in generic tier body
        <TIER_CONTENT> [^\x00\r\n] { emit!(ErrorInTierContent); }

        // COM_CONTENT: unexpected char in %com tier body
        <COM_CONTENT> [^\x00\r\n] { emit!(ErrorInTierContent); }

        // USER_TIER_CONTENT: unexpected char in user-defined tier body
        <USER_TIER_CONTENT> [^\x00\r\n] { emit!(ErrorInTierContent); }

        // NOTE: HEADER_CONTENT error fallback removed, shadowed by the
        // greedy HeaderContent rule which matches [^\x00\r\n]+.

        // Global fallback, catches anything not handled above.
        // Should never fire if per-condition fallbacks are complete.
        // re2c's default rule matches one code unit, not one character, so
        // the unit may be the first byte of a multibyte character: the token
        // is widened to the end of that character, or slicing the source
        // would panic inside it.
        <*> * {
            while !yyinput.is_char_boundary(self.cursor) {
                self.cursor += 1;
            }
            emit!(ErrorUnrecognized);
        }
    */
        }
    }
}
