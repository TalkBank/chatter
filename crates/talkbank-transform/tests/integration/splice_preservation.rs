//! Independent byte oracle for the production splice mapping and receipt.
//! These are generated text operations, not CHAT-validity fixtures or proofs.
use proptest::prelude::*;
use talkbank_model::Span;
use talkbank_transform::splice::{
    EditProvenance, EditTarget, Replacement, SpliceEdit, TransformName, mapped_edit_sites,
    verify_splice,
};

/// A first scalar makes a source gap nonempty by construction.
#[derive(Debug)]
struct NonEmptyGap {
    first: char,
    rest: String,
}

impl NonEmptyGap {
    fn append_to(self, source: &mut String) {
        source.push(self.first);
        source.push_str(&self.rest);
    }
}

#[derive(Debug)]
struct Segment {
    gap: NonEmptyGap,
    removed: String,
    replacement: Replacement,
}

/// A generated disjoint edit set, its immutable source and independent oracle.
struct DisjointCase {
    source: String,
    edits: Vec<SpliceEdit>,
    expected: String,
}

impl DisjointCase {
    fn from_segments(segments: Vec<Segment>, tail: String) -> Self {
        let mut source = String::new();
        let mut ranges = Vec::new();
        for Segment {
            gap,
            removed,
            replacement,
        } in segments
        {
            // Each first scalar separates this target from every previous start.
            gap.append_to(&mut source);
            let start = source.len();
            source.push_str(&removed);
            ranges.push((start..source.len(), replacement));
        }
        source.push_str(&tail);
        let mut expected = source.clone();
        let mut edits = Vec::new();
        for (range, replacement) in ranges.into_iter().rev() {
            // Reverse in-place editing uses original coordinates independently
            // of production cumulative-delta arithmetic and assembly.
            expected.replace_range(range.clone(), replacement.as_str());
            let target = if range.is_empty() {
                EditTarget::InsertAt(range.start)
            } else {
                EditTarget::Replace(Span::new(range.start, range.end))
            };
            edits.push(SpliceEdit::new(
                target,
                replacement,
                EditProvenance::Transform(TransformName::new("byte-oracle")),
            ));
        }
        Self {
            source,
            edits,
            expected,
        }
    }
}

/// Actual scalar observations retained together for the two tampering operations.
struct NonEmptyOutput<'text> {
    text: &'text str,
    first: char,
    last_start: usize,
}

impl<'text> NonEmptyOutput<'text> {
    fn observe(text: &'text str) -> Option<Self> {
        let mut scalars = text.char_indices();
        let (first_start, first) = scalars.next()?;
        let last_start = scalars.next_back().map_or(first_start, |(start, _)| start);
        Some(Self {
            text,
            first,
            last_start,
        })
    }

    fn changed_first(&self) -> String {
        let mut changed = self.text.to_owned();
        let replacement = match self.first {
            '#' => "!",
            _ => "#",
        };
        changed.replace_range(..self.first.len_utf8(), replacement);
        changed
    }

    fn truncated(&self) -> &'text str {
        &self.text[..self.last_start]
    }
}

fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(any::<char>(), 0..9).prop_map(|chars| chars.into_iter().collect())
}

fn segment() -> impl Strategy<Value = Segment> {
    (any::<char>(), text(), text(), text()).prop_map(|(first, rest, removed, replacement)| {
        Segment {
            gap: NonEmptyGap { first, rest },
            removed,
            replacement: Replacement::new(replacement),
        }
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        .. ProptestConfig::default()
    })]

    /// Guards: production splice output and replacement coordinates match independent reverse edits, while changed, extended and truncated candidates refuse verification.
    /// Kind: contract
    /// Not a type: source-bound plan ownership rules out re-association, but production arithmetic and concatenation still must agree with the independent reverse-edit oracle for generated Unicode bytes. Nonempty-gap and nonempty-output witnesses remove invalid fixture setup and repeated scalar observations.
    /// State: the runner-owned generator samples in-memory Unicode cases. Qualification records its seed and case count. Failure persistence is disabled because this byte oracle needs no filesystem state.
    /// Concurrency: each case owns its strings, edit values and observations, with the runner-owned generator isolated to this property invocation.
    #[test]
    fn splice_preservation_matches_independent_reverse_edits(
        segments in prop::collection::vec(segment(), 0..12),
        tail in text(),
    ) {
        let case = DisjointCase::from_segments(segments, tail);
        let plan = mapped_edit_sites(&case.source, &case.edits).unwrap();
        let verified = plan.apply_verified().unwrap();
        prop_assert_eq!(verified.text(), case.expected.as_str());
        prop_assert_eq!(verified.plan().source(), case.source.as_str());
        prop_assert!(verify_splice(&case.source, &case.expected, &case.edits).is_ok());
        for edit in verified.plan().sites() {
            let span = edit.spliced();
            prop_assert_eq!(&case.expected[span.start()..span.end()], edit.replacement().as_str());
        }
        let extended = format!("{}#", case.expected);
        prop_assert!(verify_splice(&case.source, &extended, &case.edits).is_err());
        if let Some(output) = NonEmptyOutput::observe(&case.expected) {
            let tampered = output.changed_first();
            prop_assert!(verify_splice(&case.source, &tampered, &case.edits).is_err());
            prop_assert!(verify_splice(&case.source, output.truncated(), &case.edits).is_err());
        }
    }
}
