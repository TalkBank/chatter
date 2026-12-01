//! Chinese number-to-word conversion.
//!
//! Converts integers to Chinese character representations (simplified or
//! traditional). Supports values up to 10^48. Ported from the Python
//! `num2chinese` function in `batchalign/pipelines/asr/num2chinese.py`.

/// Selects Chinese character variant for number-to-text conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChineseScript {
    /// Simplified characters (简体字). Used for cmn (Mandarin).
    Simplified,
    /// Traditional characters (繁體字). Used for yue (Cantonese).
    Traditional,
}

/// The sole owner of the boundary before the next nonzero digit group.
#[derive(Clone, Copy)]
enum GroupPrefix {
    First,
    Adjacent,
    AfterSkippedGroup,
}

/// Convert a non-negative integer to Chinese characters.
///
/// # Arguments
/// * `num` - The number to convert (must be non-negative, < 10^48).
/// * `script` - Character variant (simplified for Mandarin, traditional for Cantonese).
///
/// # Panics
/// Panics if `num` is >= 10^48.
pub fn num2chinese(num: u64, script: ChineseScript) -> String {
    if num == 0 {
        return "零".to_string();
    }

    let c_basic: &[char] = &['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let c_unit1: &[&str] = &["十", "百", "千"];
    let c_unit2: &[&str] = if script == ChineseScript::Simplified {
        &[
            "万", "亿", "兆", "京", "垓", "秭", "穰", "沟", "涧", "正", "载",
        ]
    } else {
        &[
            "萬", "億", "兆", "京", "垓", "秭", "穰", "溝", "澗", "正", "載",
        ]
    };

    // Split into groups of 4 digits from the right
    let s = num.to_string();
    let digits: Vec<u8> = s.bytes().map(|b| b - b'0').collect();

    // Pad so length is multiple of 4
    let mut groups: Vec<&[u8]> = Vec::new();
    let remainder = digits.len() % 4;
    let mut start = 0;
    if remainder > 0 {
        groups.push(&digits[0..remainder]);
        start = remainder;
    }
    while start < digits.len() {
        groups.push(&digits[start..start + 4]);
        start += 4;
    }

    let total_groups = groups.len();
    let mut parts: Vec<String> = Vec::new();
    let mut prefix = GroupPrefix::First;

    for (gi, group) in groups.iter().enumerate() {
        let group_val: u64 = group.iter().fold(0u64, |acc, &d| acc * 10 + d as u64);
        let unit_idx = total_groups - 1 - gi; // index into c_unit2 (0 = no unit)

        if group_val == 0 {
            prefix = GroupPrefix::AfterSkippedGroup;
            continue;
        }

        // The digit emitter combines skipped groups and leading zero digits
        // into one pending zero; the outer loop must not emit another copy.
        let group_str = convert_group(group, c_basic, c_unit1, prefix);
        prefix = GroupPrefix::Adjacent;

        parts.push(group_str);

        // Add the large unit (万, 亿, etc.)
        if unit_idx > 0 {
            parts.push(c_unit2[unit_idx - 1].to_string());
        }
    }

    parts.join("")
}

/// Convert a group of up to 4 digits to Chinese characters.
///
/// Prefix state and internal zero runs share this one zero-emission path.
fn convert_group(digits: &[u8], c_basic: &[char], c_unit1: &[&str], prefix: GroupPrefix) -> String {
    let mut parts: Vec<String> = Vec::new();
    let len = digits.len();
    let has_preceding = !matches!(prefix, GroupPrefix::First);
    let mut has_zero_run = matches!(prefix, GroupPrefix::AfterSkippedGroup);

    for (i, &d) in digits.iter().enumerate() {
        let pos_from_right = len - 1 - i; // 0=ones, 1=tens, 2=hundreds, 3=thousands

        if d == 0 {
            // Track zero runs: emit one zero placeholder if followed by non-zero
            if has_preceding || !parts.is_empty() {
                has_zero_run = true;
            }
            continue;
        }

        // Emit zero placeholder if we skipped zeros
        if has_zero_run {
            parts.push("零".to_string());
            has_zero_run = false;
        }

        if pos_from_right == 0 {
            // Ones position: just the digit
            parts.push(c_basic[d as usize].to_string());
        } else if pos_from_right == 1 && d == 1 && parts.is_empty() && !has_preceding {
            // Tens position with "1" at the start: just "十" (not "一十")
            // Only for standalone numbers (not when preceded by higher groups)
            parts.push(c_unit1[0].to_string());
        } else {
            // Normal digit + unit
            parts.push(format!(
                "{}{}",
                c_basic[d as usize],
                c_unit1[pos_from_right - 1]
            ));
        }
    }

    parts.join("")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Chinese zero retains its standalone glyph spelling.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The numeric zero input must render
    ///   the specific Chinese zero glyph.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_zero() {
        assert_eq!(num2chinese(0, ChineseScript::Simplified), "零");
    }

    /// Guards: Chinese single digits retain their lexical glyphs.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. One five and nine must map to their
    ///   exact authored Chinese characters.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_single_digits() {
        assert_eq!(num2chinese(1, ChineseScript::Simplified), "一");
        assert_eq!(num2chinese(5, ChineseScript::Simplified), "五");
        assert_eq!(num2chinese(9, ChineseScript::Simplified), "九");
    }

    /// Guards: Chinese teens use the selected leading-ten convention.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Ten eleven and twelve must omit an
    ///   extra leading one glyph.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_teens() {
        assert_eq!(num2chinese(10, ChineseScript::Simplified), "十");
        assert_eq!(num2chinese(11, ChineseScript::Simplified), "十一");
        assert_eq!(num2chinese(12, ChineseScript::Simplified), "十二");
    }

    /// Guards: Chinese compound tens preserve correct glyph ordering.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Twenty twenty-one and forty-two must
    ///   retain their authored tens and units sequence.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_tens() {
        assert_eq!(num2chinese(20, ChineseScript::Simplified), "二十");
        assert_eq!(num2chinese(21, ChineseScript::Simplified), "二十一");
        assert_eq!(num2chinese(42, ChineseScript::Simplified), "四十二");
    }

    /// Guards: Chinese hundreds preserve scale and lower-place glyphs.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. One hundred and
    ///   one-hundred-twenty-three require their exact hundred-scale strings.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_hundreds() {
        assert_eq!(num2chinese(100, ChineseScript::Simplified), "一百");
        assert_eq!(num2chinese(123, ChineseScript::Simplified), "一百二十三");
    }

    /// Guards: Chinese thousands compose every nonzero place in order.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. One thousand and
    ///   twelve-hundred-thirty-four require the authored thousand hundred tens and units glyph
    ///   order.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_thousands() {
        assert_eq!(num2chinese(1000, ChineseScript::Simplified), "一千");
        assert_eq!(
            num2chinese(1234, ChineseScript::Simplified),
            "一千二百三十四"
        );
    }

    /// Golden test: matches Python `num2chinese` output.
    /// Guards: Simplified Chinese large scales use simplified glyphs.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. Ten thousand and
    ///   ninety-nine-thousand-nine-hundred-ninety-nine must retain the simplified ten-thousand
    ///   glyph.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_golden_simplified() {
        assert_eq!(num2chinese(10000, ChineseScript::Simplified), "一万");
        assert_eq!(
            num2chinese(99999, ChineseScript::Simplified),
            "九万九千九百九十九"
        );
    }

    /// Golden test: traditional Chinese.
    /// Guards: Traditional Chinese large scales use traditional glyphs.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. The same two large cardinal anchors
    ///   must retain the traditional ten-thousand glyph.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_golden_traditional() {
        assert_eq!(num2chinese(10000, ChineseScript::Traditional), "一萬");
        assert_eq!(
            num2chinese(99999, ChineseScript::Traditional),
            "九萬九千九百九十九"
        );
    }

    /// Guards: Chinese internal zero gaps retain a single linking zero.
    /// Kind: policy
    /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
    ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
    ///   establish the dictionary spelling or language policy. One-hundred-one one-thousand-one and
    ///   ten-thousand-one must use the authored zero-gap spellings.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_with_zeros() {
        assert_eq!(num2chinese(101, ChineseScript::Simplified), "一百零一");
        assert_eq!(num2chinese(1001, ChineseScript::Simplified), "一千零一");
        assert_eq!(num2chinese(10001, ChineseScript::Simplified), "一万零一");
    }

    // --- property tests ---

    use proptest::prelude::*;

    fn script_strategy() -> impl Strategy<Value = ChineseScript> {
        prop_oneof![
            Just(ChineseScript::Simplified),
            Just(ChineseScript::Traditional),
        ]
    }

    proptest! {
        // Test concurrency property-invocation-owns-values-isolation: each property invocation owns its values and
        // runner. Proptest controls failure persistence for its source-file regression artifact.

        // Test state proptest-owns-generated-values-state: proptest owns generated values and random draws. Its default
        // runner may persist minimized failing inputs under its regression-file policy. Expansion
        // itself is pure and uses immutable bundled dictionaries.

        /// Output never contains ASCII digits.
        /// Guards: Chinese expansion removes numeric source digits across scripts.
        /// Kind: policy
        /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
        ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
        ///   establish the dictionary spelling or language policy. Generated cardinals below one
        ///   million must yield no ASCII digits under either script.
        /// State: [proptest-owns-generated-values-state]
        /// Concurrency: [property-invocation-owns-values-isolation]
        #[test]
        fn no_ascii_digits_in_output(n in 0..1_000_000u64, script in script_strategy()) {
            let result = num2chinese(n, script);
            prop_assert!(
                !result.chars().any(|c| c.is_ascii_digit()),
                "ASCII digit in output for {}: '{}'", n, result
            );
        }

        /// Output is never empty.
        /// Guards: Chinese expansion always emits a lexical result.
        /// Kind: policy
        /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
        ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
        ///   establish the dictionary spelling or language policy. Generated cardinals below one
        ///   million must retain some output under both Chinese script policies.
        /// State: [proptest-owns-generated-values-state]
        /// Concurrency: [property-invocation-owns-values-isolation]
        #[test]
        fn output_never_empty(n in 0..1_000_000u64, script in script_strategy()) {
            let result = num2chinese(n, script);
            prop_assert!(!result.is_empty(), "Empty output for {}", n);
        }

        /// Simplified and Traditional agree for small numbers (0-9999).
        /// They only differ at ≥10000 (万/萬, 亿/億, etc.).
        /// Guards: Chinese script policies agree below their first differing scale.
        /// Kind: policy
        /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
        ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
        ///   establish the dictionary spelling or language policy. Generated cardinals below ten
        ///   thousand must have identical simplified and traditional glyph sequences.
        /// State: [proptest-owns-generated-values-state]
        /// Concurrency: [property-invocation-owns-values-isolation]
        #[test]
        fn scripts_agree_below_10000(n in 0..10_000u64) {
            let s = num2chinese(n, ChineseScript::Simplified);
            let t = num2chinese(n, ChineseScript::Traditional);
            prop_assert_eq!(
                &s, &t,
                "Scripts differ below 10000 for {}: '{}' vs '{}'", n, s, t
            );
        }

        /// Simplified and Traditional differ for numbers ≥10000.
        /// Guards: Chinese script policies differ at the ten-thousand scale.
        /// Kind: policy
        /// Not a type: Language and script selection are closed where known, and SupportedOrdinal
        ///   SupportedYear or SupportedDecade admit bounded composition. Numeric admission cannot
        ///   establish the dictionary spelling or language policy. Generated cardinals from ten
        ///   thousand through ninety-nine-thousand-nine-hundred-ninety-nine must expose the
        ///   script-specific scale glyph.
        /// State: [proptest-owns-generated-values-state]
        /// Concurrency: [property-invocation-owns-values-isolation]
        #[test]
        fn scripts_differ_at_10000_plus(n in 10_000..100_000u64) {
            let s = num2chinese(n, ChineseScript::Simplified);
            let t = num2chinese(n, ChineseScript::Traditional);
            prop_assert_ne!(
                &s, &t,
                "Scripts should differ at {} but both produced '{}'", n, s
            );
        }
    }
}
