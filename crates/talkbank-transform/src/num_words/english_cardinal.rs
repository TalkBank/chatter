//! English cardinal composition with admitted decimal scale units.
//!
//! The `eng` table in `data/num2lang.json` spells the words no rule composes:
//! 0-19, the tens (20, 30, ..., 90), the hundreds and the scales. Everything
//! else is composed here: 21-99 from a tens word and a units word
//! ([`tens_and_units`]), and larger numbers from a head and a remainder. The
//! English ordinal, year and decade composers read their cardinal words from
//! [`english_cardinal`], so each English number word is spelled once.

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use super::num2text::NUM2LANG;

/// A decimal scale whose table phrase explicitly supplies one unit.
/// The divisor cannot be zero, and the unit cannot include the multiplier.
struct Scale<'table> {
    divisor: NonZeroU64,
    unit: &'table str,
}

impl<'table> Scale<'table> {
    fn admit(n: u64, table: &'table BTreeMap<String, String>) -> Option<Self> {
        let mut divisor = NonZeroU64::MIN;
        let thousand = NonZeroU64::new(1000)?;
        while let Some(next) = divisor.checked_mul(thousand) {
            if next.get() > n {
                break;
            }
            divisor = next;
        }
        if divisor == NonZeroU64::MIN {
            return None;
        }
        let one = table.get("1")?;
        let phrase = table.get(&divisor.to_string())?;
        let unit = phrase.strip_prefix(one.as_str())?.strip_prefix(' ')?;
        if unit.is_empty() {
            return None;
        }
        Some(Self { divisor, unit })
    }
}

/// The English cardinal for `n`, from the `eng` table: the one route the
/// ordinal, year and decade composers take to a cardinal word. `None` when
/// the table lacks a word the number needs.
pub(super) fn english_cardinal(n: u64) -> Option<String> {
    expand(n, NUM2LANG.get("eng")?)
}

/// Preserve exact lexical entries; otherwise compose English short-scale groups.
/// Missing lexical data refuses expansion rather than inventing spoken words.
pub(super) fn expand(n: u64, table: &BTreeMap<String, String>) -> Option<String> {
    if let Some(exact) = table.get(&n.to_string()) {
        return Some(exact.clone());
    }
    let (head, remainder) = match n {
        // 0-19 and the tens are table-owned, never composed; a table
        // without one refuses rather than guesses.
        0..=19 => return None,
        20..=99 => {
            return Some(tens_and_units(
                table.get(&(n / 10 * 10).to_string())?,
                table.get(&(n % 10).to_string())?,
            ));
        }
        100..=999 => (table.get(&(n / 100 * 100).to_string())?.clone(), n % 100),
        _ => {
            let scale = Scale::admit(n, table)?;
            let multiplier = expand(n / scale.divisor, table)?;
            (format!("{multiplier} {}", scale.unit), n % scale.divisor)
        }
    };
    if remainder == 0 {
        Some(head)
    } else {
        Some(format!("{head} {}", expand(remainder, table)?))
    }
}

/// Join a tens word and a units word into one English compound number.
///
/// The CHAT manual (section 8.8.4, "Numbers and Titles") asks for "fifty six"
/// rather than "fifty-six", because CHAT uses the hyphen for
/// morphemicization. This is the one place that join is spelled, for
/// cardinals (`twenty five`) and ordinals (`twenty first`) alike.
pub(super) fn tens_and_units(tens: &str, units: &str) -> String {
    format!("{tens} {units}")
}
