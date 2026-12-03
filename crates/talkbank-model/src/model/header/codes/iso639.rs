//! ISO 639-3 language code lookup.
//!
//! A sorted compile-time table built by `build.rs` from
//! `data/iso639-3.tsv`, which is derived from the code tables published by
//! iso639-3.sil.org, the ISO registration authority for the standard. It holds
//! every currently assigned code, every retired one, and the `qaa`..`qtz` block
//! the standard reserves for local use; `scripts/update_iso639_3.py` explains
//! why each category is in there.
//!
//! Used by `LanguageCode::validate()` to check membership, and by
//! `language_code!` to check a code written in the program
//! when it is compiled; the search is a `const fn` for that second use.

// Include the generated sorted table from build.rs.
include!(concat!(env!("OUT_DIR"), "/iso639_3_set.rs"));

/// Whether `code` is in the registry: a binary search of the sorted table,
/// written as a `const fn` so a code literal is checked at compile time.
///
/// There is no empty-table case: `build.rs` fails the build when the data
/// file is absent. (An earlier lookup returned `true` for every input when
/// its set was empty, so a missing file silently turned language validation
/// off.)
#[must_use]
pub(crate) const fn is_registered(code: [u8; 3]) -> bool {
    let (mut low, mut high) = (0, ISO_639_3_CODES.len());
    while low < high {
        let middle = low + (high - low) / 2;
        let entry = ISO_639_3_CODES[middle];
        // Arrays have no `const` ordering, so compare the three bytes in
        // order: the first that differs decides.
        let order = if entry[0] != code[0] {
            entry[0] < code[0]
        } else if entry[1] != code[1] {
            entry[1] < code[1]
        } else if entry[2] != code[2] {
            entry[2] < code[2]
        } else {
            return true;
        };
        if order {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: The const binary search answers exactly the generated table's membership for every
    ///   three-letter lowercase code, so the compile-time and run-time checks share a correct
    ///   search.
    /// Kind: policy
    /// Not a type: the search is an algorithm over a generated table; no type states that a
    ///   hand-written binary search finds every entry and nothing else, so all 17,576 codes are
    ///   compared with a set built from the table.
    /// State: none
    /// Concurrency: none
    #[test]
    fn search_agrees_with_the_table_for_every_code() {
        let table: std::collections::HashSet<[u8; 3]> = ISO_639_3_CODES.iter().copied().collect();
        for first in b'a'..=b'z' {
            for second in b'a'..=b'z' {
                for third in b'a'..=b'z' {
                    let code = [first, second, third];
                    assert_eq!(is_registered(code), table.contains(&code), "{code:?}");
                }
            }
        }
    }

    /// Guards: The embedded registry recognizes the selected common language codes.
    /// Kind: policy
    /// Not a type: `RegisteredLanguageCode` consumes shared registry membership, and the build
    ///   generates the immutable lookup table. A generated set type cannot establish membership of
    ///   the actual supplied registry records.
    /// State: none
    /// Concurrency: none
    #[test]
    fn common_codes_are_valid() {
        assert!(is_registered(*b"eng"));
        assert!(is_registered(*b"spa"));
        assert!(is_registered(*b"zho"));
        assert!(is_registered(*b"fra"));
        assert!(is_registered(*b"deu"));
        assert!(is_registered(*b"jpn"));
        assert!(is_registered(*b"yue")); // Cantonese
        assert!(is_registered(*b"cym")); // Welsh
    }

    /// Guards: cye, jjj, zzz and xyz are absent from the embedded registry.
    /// Kind: boundary
    /// Not a type: `RegisteredLanguageCode` consumes shared registry membership, and the build
    ///   generates the immutable lookup table. Unregistered raw tokens must be refused before a
    ///   registered-code capability exists.
    /// State: none
    /// Concurrency: none
    #[test]
    fn invalid_codes_are_rejected() {
        assert!(!is_registered(*b"cye")); // not in ISO 639-3
        assert!(!is_registered(*b"jjj")); // not in ISO 639-3
        assert!(!is_registered(*b"zzz")); // not a real code
        assert!(!is_registered(*b"xyz")); // placeholder
    }

    /// POLICY, not an invariant a type could carry: a retired code stays valid.
    ///
    /// A CHAT file is a historical document. A transcript recorded in 2005 and
    /// tagged `tze` (Chenalhó Tzotzil) must not become invalid because SIL
    /// merged that code into `tzo` in 2009. Rejecting it would invalidate the
    /// past every time the registry moves.
    ///
    /// This test replaced an assertion that `tze` was INVALID, which had held
    /// only because the previous code list was a stale third-party copy that
    /// happened to omit it. The premise was false: `tze` is a real ISO 639-3
    /// code with a recorded retirement date and replacement.
    /// Guards: Recorded tze and fri codes remain valid for historical transcripts.
    /// Kind: policy
    /// Not a type: `RegisteredLanguageCode` consumes shared registry membership, and the build
    ///   generates the immutable lookup table. The admitted-code type cannot decide the maintained
    ///   historical-registry membership policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn retired_codes_remain_valid() {
        assert!(is_registered(*b"tze")); // retired 2009-01-16, change_to tzo
        assert!(is_registered(*b"fri")); // retired 2005-11-16, change_to fry
    }

    /// POLICY: the private-use range the standard reserves is accepted.
    ///
    /// `qaa` through `qtz` appear in no published table, because they are
    /// reserved rather than assigned, so they are generated into the derived
    /// file. Dropping them would reject legitimate local codes.
    /// Guards: The reserved qaa-to-qtz block is admitted while unassigned quo is refused.
    /// Kind: policy
    /// Not a type: `RegisteredLanguageCode` consumes shared registry membership, and the build
    ///   generates the immutable lookup table. The generated reserved range must agree with the
    ///   chosen registration rules over actual code strings.
    /// State: none
    /// Concurrency: none
    #[test]
    fn private_use_range_is_valid() {
        assert!(is_registered(*b"qaa"));
        assert!(is_registered(*b"qtz"));
        // Past the reserved block AND unassigned. `qua` would be the obvious
        // choice and is wrong: it is Quapaw, a real assigned code, which is
        // why this assertion is pinned to one verified against the tables.
        assert!(!is_registered(*b"quo"));
    }

    /// Guards: Registered nle, enh and ena remain valid despite suspicious spellings.
    /// Kind: policy
    /// Not a type: `RegisteredLanguageCode` consumes shared registry membership, and the build
    ///   generates the immutable lookup table. Lexical resemblance to common codes cannot override
    ///   actual registry membership.
    /// State: none
    /// Concurrency: none
    #[test]
    fn technically_valid_but_suspicious_codes() {
        // These ARE in ISO 639-3 but are unlikely in TalkBank context.
        // They may be typos for common codes but are not our job to reject.
        assert!(is_registered(*b"nle")); // East Nyala (probably meant nld)
        assert!(is_registered(*b"enh")); // Tundra Enets (probably meant eng)
        assert!(is_registered(*b"ena")); // Apali (probably meant eng)
    }

    /// MEASUREMENT: the set is the size the derived file says it is.
    ///
    /// A range rather than an exact number, because the count moves with each
    /// SIL release. It is a floor against the set silently collapsing, which is
    /// the failure this module used to hide.
    /// Guards: The generated current, retired and private-use registry retains its recorded
    ///   population floor.
    /// Kind: measurement
    /// Not a type: `RegisteredLanguageCode` consumes shared registry membership, and the build
    ///   generates the immutable lookup table. An immutable set can still be generated from
    ///   truncated external data, whose population must be observed.
    /// State: none
    /// Concurrency: none
    #[test]
    fn set_has_expected_size() {
        let count = ISO_639_3_CODES.len();
        assert!(
            (8500..10_000).contains(&count),
            "expected the ISO 639-3 set to hold roughly 8,800 codes \
             (current + retired + the reserved qaa..qtz block); got {count}"
        );
    }
}
