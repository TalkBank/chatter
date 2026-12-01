//! Source-bound admission of Phon phones (D8) and their D2/D3/D4 projections.
//!
//! Every returned slice comes from a successfully admitted source part. Marks
//! are represented independently from phones, never stripped to manufacture an
//! apparent phone before its syntax has been checked.
//!
//! # One scanner, three consumers
//!
//! [`Scanner`] walks a part once and hands each D8 unit to a sink. A source
//! word collects the units, because its phones, timed elements and comparison
//! text are read repeatedly. Rule 4.1's verdict on a tier nobody compares
//! ([`VerdictOnly`]) drops them, so judging a tier for the main-tier
//! alignment and the tier's own report builds no word. An alignment side
//! only needs to know whether it is exactly one phone, so
//! [`is_one_phone_or_pause`] counts units and allocates nothing.

use std::borrow::Cow;
use std::iter::Peekable;
use std::marker::PhantomData;
use std::ops::Range;
use std::str::CharIndices;

use crate::generated::symbol_sets::{PhonCharacterRole, phon_character_role};
use crate::model::dependent_tier::PhoGroupWords;
use crate::model::{NonEmptyVec, PhoItem};

use super::PhonPauseRef;
use super::identity::PhonSource;

mod admission;
pub(crate) use admission::{
    JudgedTier, SourceAdmission, SourceReading, SourceVerdict, VerdictOnly, WithWords,
};

/// Every word of one source tier, admitted under D8, and tagged with the
/// tier it came from.
///
/// `S` is the source ([`ModSource`](super::identity::ModSource) or
/// [`PhoSource`](super::identity::PhoSource)). The two have the same
/// representation and different types, so the model words cannot be passed
/// where the actual words belong. A position handed out by
/// [`Self::indexed`] is in `S`'s own index space for the same reason.
pub(crate) struct PhonSourceWords<'a, S: PhonSource> {
    words: Vec<PhonSourceWord<'a>>,
    source: PhantomData<fn() -> S>,
}

/// The words of one source tier, each with its position in that tier's own
/// index space. The only place a position of an admitted source word is
/// minted, so a `%mod` position is never made from a `%pho` word.
pub(crate) struct IndexedSourceWords<'w, 'a, S: PhonSource> {
    words: std::iter::Enumerate<std::slice::Iter<'w, PhonSourceWord<'a>>>,
    source: PhantomData<fn() -> S>,
}

impl<'w, 'a, S: PhonSource> Iterator for IndexedSourceWords<'w, 'a, S> {
    type Item = (S::Index, &'w PhonSourceWord<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        self.words
            .next()
            .map(|(position, word)| (S::Index::from(position), word))
    }
}

impl<'a, S: PhonSource> PhonSourceWords<'a, S> {
    /// The admitted words, in tier order.
    pub(crate) fn words(&self) -> &[PhonSourceWord<'a>] {
        &self.words
    }

    /// How many words the source tier has.
    pub(crate) const fn len(&self) -> usize {
        self.words.len()
    }

    /// Each word with its position in this tier's own index space.
    pub(crate) fn indexed(&self) -> IndexedSourceWords<'_, 'a, S> {
        IndexedSourceWords {
            words: self.words.iter().enumerate(),
            source: PhantomData,
        }
    }

    /// Source words built from bare texts, for tests of the D5 walk.
    #[cfg(test)]
    pub(crate) fn from_texts(texts: &[&'a str]) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            words: texts
                .iter()
                .map(|text| {
                    PhonSourceWord::from_text(text)
                        .map_err(|error| format!("an admissible test word: {error:?}"))
                })
                .collect::<Result<_, _>>()?,
            source: PhantomData,
        })
    }
}

/// A Phon word admitted from its actual source item.
pub(crate) struct PhonSourceWord<'a> {
    content: WordContent<'a>,
}

enum WordContent<'a> {
    Pause(PhonPauseRef<'a>),
    /// A plain phonological word carries its single part inline.
    Word(SourcePart<'a>),
    /// A phonetic group keeps one admitted part per member.
    Group(NonEmptyVec<SourcePart<'a>>),
}

/// Why D8 refuses one PART of a source word: the placement of a character
/// inside that part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum PhonPartReason {
    #[error("character {0:?} is absent from the Phon character inventory")]
    UnknownCharacter(char),
    #[error("the diacritic has no immediately preceding phone")]
    MissingPhone,
    #[error("the prefix has no following base glyph")]
    MissingBase,
    #[error("a mark or tone separates a prefix from its phone")]
    InterruptedPrefix,
    #[error("a ligature requires an immediately preceding phone and following base glyph")]
    InvalidLigature,
    #[error("two syllable boundaries or stress marks are adjacent")]
    AdjacentBoundaries,
    /// D8 step 9: `+`, `|` or `‖` with no phone before it in its part, or
    /// with something other than stress marks between it and that phone.
    #[error("a compound or intonation-group mark has no phone before it")]
    JoiningMarkWithoutPhoneBefore,
    /// D8 step 9: `+`, `|` or `‖` not followed, after any stress marks, by
    /// the start of a phone in the same part.
    #[error("a compound or intonation-group mark has no phone after it")]
    JoiningMarkWithoutPhoneAfter,
    #[error("U+0335 is not attached to a base glyph or combining diacritic")]
    InvalidReversal,
}

/// Why a source word cannot supply a companion tier's phones.
///
/// Two variants because the two failures have different facts. A placement
/// failure has a character at fault and carries its byte offset; a part with
/// no base glyph has no such character, so it names the part and nothing
/// else. Neither holds a placeholder for a fact it does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum PhonSourceError<'a> {
    /// D8: every part (a plain word, or one member of a phonetic group) must
    /// hold a base glyph. Phon's answer to its issue 14 applies the
    /// requirement to each part, so a part of marks alone is refused even
    /// when another part of the group holds a phone.
    #[error("Phon source part {part:?} contains no base glyph")]
    PartWithoutBase {
        /// The part, exactly as written in the source tier.
        part: &'a str,
    },
    /// One part of the word breaks a D8 placement step.
    #[error("Phon source part {part:?} at byte {offset}: {reason}")]
    Part {
        /// The failing part, exactly as written in the source tier.
        part: &'a str,
        /// Byte offset, within `part`, of the character at fault.
        offset: usize,
        /// The placement step that character breaks.
        reason: PhonPartReason,
    },
}

/// Classifies a source item once. Only the observer can supply a word or
/// group to readers that already know whether it is a whole-item pause.
pub(crate) struct SourceItem<'a>(SourceItemKind<'a>);

enum SourceItemKind<'a> {
    Pause(PhonPauseRef<'a>),
    Word(&'a str),
    Group(&'a PhoGroupWords),
}

impl<'a> SourceItem<'a> {
    fn of(item: &'a PhoItem) -> Result<Self, PhonPauseRef<'a>> {
        Ok(match item {
            PhoItem::Word(word) => Self::word(word.as_str()),
            PhoItem::Group(group) => {
                if let Some(pause) = group
                    .words()
                    .iter()
                    .find_map(|word| PhonPauseRef::new(word.as_str()))
                {
                    return Err(pause);
                }
                Self(SourceItemKind::Group(group))
            }
        })
    }

    fn word(text: &'a str) -> Self {
        Self(match PhonPauseRef::new(text) {
            Some(pause) => SourceItemKind::Pause(pause),
            None => SourceItemKind::Word(text),
        })
    }

    fn check(&self) -> Result<(), PhonSourceError<'a>> {
        match self.0 {
            SourceItemKind::Pause(_) => Ok(()),
            SourceItemKind::Word(text) => SourcePart::check(text),
            SourceItemKind::Group(group) => group
                .words()
                .iter()
                .try_for_each(|word| SourcePart::check(word.as_str())),
        }
    }

    fn admit(&self) -> Result<PhonSourceWord<'a>, PhonSourceError<'a>> {
        let content = match self.0 {
            SourceItemKind::Pause(pause) => WordContent::Pause(pause),
            SourceItemKind::Word(text) => WordContent::Word(SourcePart::parse(text)?),
            SourceItemKind::Group(group) => {
                let words = group.words();
                WordContent::Group(NonEmptyVec::try_new(
                    SourcePart::parse(words.first().as_str())?,
                    words[1..]
                        .iter()
                        .map(|word| SourcePart::parse(word.as_str())),
                )?)
            }
        };
        Ok(PhonSourceWord { content })
    }
}

impl<'a> PhonSourceWord<'a> {
    #[cfg(test)]
    pub(crate) fn from_text(text: &'a str) -> Result<Self, PhonSourceError<'a>> {
        SourceItem::word(text).admit()
    }

    const fn pause(&self) -> Option<&'a str> {
        match self.content {
            WordContent::Pause(pause) => Some(pause.as_str()),
            WordContent::Word(_) | WordContent::Group(_) => None,
        }
    }

    fn parts(&self) -> &[SourcePart<'a>] {
        match &self.content {
            WordContent::Pause(_) => &[],
            WordContent::Word(part) => std::slice::from_ref(part),
            WordContent::Group(parts) => parts,
        }
    }

    /// D2: borrow unchanged text; only a multi-part group needs joining.
    /// The returned borrow belongs to the admitted source, not this projection.
    pub(crate) fn comparison_text(&self) -> Cow<'a, str> {
        match &self.content {
            WordContent::Pause(pause) => Cow::Borrowed(pause.as_str()),
            WordContent::Word(part) => Cow::Borrowed(part.source),
            WordContent::Group(parts) => match parts.as_slice() {
                [only] => Cow::Borrowed(only.source),
                several => Cow::Owned(several.iter().map(|part| part.source).collect()),
            },
        }
    }

    /// D8 phones, preserving source spelling; a pause supplies its whole token.
    pub(crate) fn phones(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.pause()
            .into_iter()
            .chain(self.parts().iter().flat_map(SourcePart::phones))
    }

    /// D4 timed elements: admitted phones, geminate pairs, and intra-word pauses.
    pub(crate) fn timed_elements(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.pause()
            .into_iter()
            .chain(self.parts().iter().flat_map(SourcePart::timed_elements))
    }
}

/// Whether `text` is one complete D8 phone or one complete pause, with no
/// mark, tone or second phone beside it: what one non-null `%phoaln` side
/// must be.
///
/// The scanner's units are counted as they are produced, so judging a side
/// builds no source word and allocates nothing.
#[must_use]
pub(crate) fn is_one_phone_or_pause(text: &str) -> bool {
    if PhonPauseRef::new(text).is_some() {
        return true;
    }
    let mut phones = 0usize;
    let mut others = 0usize;
    let scanned = Scanner::scan(text, |unit| match unit.kind {
        UnitKind::Phone(_) => phones += 1,
        UnitKind::Tone | UnitKind::Mark | UnitKind::IntraWordPause => others += 1,
    });
    scanned.is_ok() && phones == 1 && others == 0
}

/// One admitted part: its source text and the D8 units found in it, in order.
/// Admission requires at least one phone, so every part holds a base glyph.
///
/// The D4 timed elements are a projection of the units and are derived when
/// asked for, not stored: most consumers read phones or comparison text only.
struct SourcePart<'a> {
    source: &'a str,
    units: Vec<SourceUnit>,
}

struct SourceUnit {
    range: Range<usize>,
    kind: UnitKind,
}

#[derive(Clone, Copy)]
enum UnitKind {
    Phone(PhoneKind),
    Tone,
    Mark,
    IntraWordPause,
}

#[derive(Clone, Copy)]
enum PhoneKind {
    PlainConsonant(char),
    Other,
}

/// Whether the immediately preceding character permits ordinary U+0335.
#[derive(Clone, Copy)]
enum PhoneTail {
    BaseOrCombining,
    Other,
}

struct OpenPhone {
    start: usize,
    end: usize,
    kind: PhoneKind,
    tail: PhoneTail,
}

impl OpenPhone {
    const fn finish(self) -> SourceUnit {
        SourceUnit {
            range: self.start..self.end,
            kind: UnitKind::Phone(self.kind),
        }
    }

    const fn append(mut self, end: usize, tail: PhoneTail) -> Self {
        self.end = end;
        self.kind = PhoneKind::Other;
        self.tail = tail;
        self
    }
}

struct PendingPrefix {
    start: usize,
}

/// A base can discharge a pending prefix; a mark cannot use it as a phone.
enum PhonePhase {
    Between,
    PrefixPending(PendingPrefix),
    Open(OpenPhone),
}

/// The two diacritic classes whose owner D8 decides from context (step 5).
#[derive(Clone, Copy)]
enum Affix {
    Prefix,
    Suffix,
}

impl<'a> SourcePart<'a> {
    /// Admit one part: every placement step holds, and the part holds a base
    /// glyph.
    fn parse(source: &'a str) -> Result<Self, PhonSourceError<'a>> {
        let mut units = Vec::new();
        Self::scan(source, |unit| units.push(unit))?;
        Ok(Self { source, units })
    }

    /// [`Self::parse`]'s verdict: the same scan, with each unit dropped.
    fn check(source: &'a str) -> Result<(), PhonSourceError<'a>> {
        Self::scan(source, |_| {})
    }

    /// The one D8 judgment of a part, sending its units to `emit`. Every
    /// base glyph opens a phone and every phone holds one, so "some unit is
    /// a phone" is exactly "the part has a base glyph".
    fn scan(source: &'a str, mut emit: impl FnMut(SourceUnit)) -> Result<(), PhonSourceError<'a>> {
        let mut has_phone = false;
        Scanner::scan(source, |unit| {
            has_phone |= matches!(unit.kind, UnitKind::Phone(_));
            emit(unit);
        })?;
        if has_phone {
            Ok(())
        } else {
            Err(PhonSourceError::PartWithoutBase { part: source })
        }
    }

    /// D3: the phones of this part, in order.
    fn phones(&self) -> impl Iterator<Item = &'a str> + '_ {
        let source = self.source;
        self.units.iter().filter_map(move |unit| match unit.kind {
            UnitKind::Phone(_) => Some(&source[unit.range.clone()]),
            UnitKind::Tone | UnitKind::Mark | UnitKind::IntraWordPause => None,
        })
    }

    /// D4: the timed elements of this part, in order. Two identical plain
    /// consonants standing side by side are one geminate element; tones and
    /// other marks carry no time.
    fn timed_elements(&self) -> impl Iterator<Item = &'a str> + '_ {
        let source = self.source;
        let mut units = self.units.iter().peekable();
        std::iter::from_fn(move || {
            loop {
                let unit = units.next()?;
                match unit.kind {
                    UnitKind::Phone(PhoneKind::PlainConsonant(first)) => {
                        let geminate_end = units.peek().and_then(|next| match next.kind {
                            UnitKind::Phone(PhoneKind::PlainConsonant(second))
                                if first == second && unit.range.end == next.range.start =>
                            {
                                Some(next.range.end)
                            }
                            UnitKind::Phone(_)
                            | UnitKind::Tone
                            | UnitKind::Mark
                            | UnitKind::IntraWordPause => None,
                        });
                        return Some(match geminate_end {
                            Some(end) => {
                                units.next();
                                &source[unit.range.start..end]
                            }
                            None => &source[unit.range.clone()],
                        });
                    }
                    UnitKind::Phone(PhoneKind::Other) | UnitKind::IntraWordPause => {
                        return Some(&source[unit.range.clone()]);
                    }
                    UnitKind::Tone | UnitKind::Mark => {}
                }
            }
        })
    }
}

/// What D8 step 9 knows at a point in the part: whether the last unit that
/// is not a stress mark belongs to a phone, or whether a joining mark (`+`,
/// `|`, `‖`) is still waiting for the phone that must follow it.
#[derive(Clone, Copy)]
enum Joint {
    /// Nothing, or a unit that is not part of a phone, came last.
    Boundary,
    /// A character of a phone came last (stress marks aside).
    AfterPhone,
    /// A joining mark at this byte offset needs a phone to start next.
    AwaitingPhone { mark: usize },
}

impl Joint {
    /// The state after a character of `role` at `offset`, or the offset and
    /// reason of a step 9 failure.
    const fn after(
        self,
        role: PhonCharacterRole,
        offset: usize,
    ) -> Result<Self, (usize, PhonPartReason)> {
        use PhonCharacterRole as Role;
        match role {
            // Stress marks may stand next to a joining mark on either side.
            Role::Stress => Ok(self),
            Role::JoiningMark => match self {
                Self::AfterPhone => Ok(Self::AwaitingPhone { mark: offset }),
                Self::Boundary => Err((offset, PhonPartReason::JoiningMarkWithoutPhoneBefore)),
                Self::AwaitingPhone { mark } => {
                    Err((mark, PhonPartReason::JoiningMarkWithoutPhoneAfter))
                }
            },
            // A phone starts with its base glyph or with a diacritic owed to
            // the base glyph after it (`ⁿd`, `ʰt`); the scanner decides which.
            Role::Consonant | Role::OtherBase | Role::Prefix | Role::Suffix => Ok(Self::AfterPhone),
            // These extend the phone before them; the scanner refuses them
            // where there is none.
            Role::Combining | Role::Reversal | Role::Length | Role::Ligature => match self {
                Self::Boundary | Self::AfterPhone => Ok(self),
                Self::AwaitingPhone { mark } => {
                    Err((mark, PhonPartReason::JoiningMarkWithoutPhoneAfter))
                }
            },
            // Units that belong to no phone.
            Role::Tone | Role::SyllableBoundary | Role::IntraWordPause | Role::LinkingTie => {
                match self {
                    Self::Boundary | Self::AfterPhone => Ok(Self::Boundary),
                    Self::AwaitingPhone { mark } => {
                        Err((mark, PhonPartReason::JoiningMarkWithoutPhoneAfter))
                    }
                }
            }
        }
    }
}

/// The D8 placement steps as a single left-to-right pass over one part.
///
/// The scanner owns the pass state, so each step is a method that consumes
/// the current [`PhonePhase`] and installs the next one. Finished units go
/// to `emit` in source order; the scanner keeps none of them.
struct Scanner<'a, F> {
    rest: Peekable<CharIndices<'a>>,
    /// Byte offset of the last base glyph of the part, when it has one. A
    /// prefix or suffix diacritic is owed to a following phone only while a
    /// base glyph still lies ahead of it.
    last_base: Option<usize>,
    phase: PhonePhase,
    emit: F,
}

impl<'a, F: FnMut(SourceUnit)> Scanner<'a, F> {
    /// Scan `source`, sending each D8 unit to `emit` in order.
    fn scan(source: &'a str, emit: F) -> Result<(), PhonSourceError<'a>> {
        use PhonCharacterRole as Role;
        let last_base = source
            .char_indices()
            .rev()
            .find(|&(_, character)| {
                matches!(
                    phon_character_role(character),
                    Some(Role::Consonant | Role::OtherBase)
                )
            })
            .map(|(offset, _)| offset);
        let mut scanner = Self {
            rest: source.char_indices().peekable(),
            last_base,
            phase: PhonePhase::Between,
            emit,
        };
        let fail = |offset, reason| PhonSourceError::Part {
            part: source,
            offset,
            reason,
        };
        // Whether the character consumed just before this one was a stress
        // mark or a syllable boundary: two of them may not stand together.
        let mut after_boundary = false;
        // D8 step 9, looking back and ahead from each joining mark, with
        // stress marks transparent in both directions.
        let mut joint = Joint::Boundary;
        while let Some((offset, character)) = scanner.rest.next() {
            let role = phon_character_role(character)
                .ok_or_else(|| fail(offset, PhonPartReason::UnknownCharacter(character)))?;
            let end = offset + character.len_utf8();
            joint = joint
                .after(role, offset)
                .map_err(|(at, reason)| fail(at, reason))?;
            let mut boundary = false;
            let step = match role {
                Role::Consonant => {
                    scanner.base(offset, end, PhoneKind::PlainConsonant(character));
                    Ok(())
                }
                Role::OtherBase => {
                    scanner.base(offset, end, PhoneKind::Other);
                    Ok(())
                }
                Role::Combining => scanner.attach(end, PhoneTail::BaseOrCombining),
                Role::Length => scanner.attach(end, PhoneTail::Other),
                Role::Reversal => scanner.reverse(end),
                Role::Prefix => scanner.affix(Affix::Prefix, offset, end),
                Role::Suffix => scanner.affix(Affix::Suffix, offset, end),
                Role::Ligature => scanner.ligature(),
                Role::Tone => scanner.tone(offset, end),
                Role::IntraWordPause => scanner.mark(offset, end, UnitKind::IntraWordPause),
                Role::JoiningMark | Role::LinkingTie => scanner.mark(offset, end, UnitKind::Mark),
                Role::Stress | Role::SyllableBoundary => {
                    boundary = true;
                    if after_boundary {
                        // The boundary before this one already closed any
                        // phone, so nothing is open to finish here.
                        Err(PhonPartReason::AdjacentBoundaries)
                    } else {
                        scanner.mark(offset, end, UnitKind::Mark)
                    }
                }
            };
            step.map_err(|reason| fail(offset, reason))?;
            after_boundary = boundary;
        }
        if let Joint::AwaitingPhone { mark } = joint {
            return Err(fail(mark, PhonPartReason::JoiningMarkWithoutPhoneAfter));
        }
        match scanner.take_phase() {
            PhonePhase::Between => Ok(()),
            PhonePhase::Open(phone) => {
                (scanner.emit)(phone.finish());
                Ok(())
            }
            PhonePhase::PrefixPending(_) => Err(fail(source.len(), PhonPartReason::MissingBase)),
        }
    }

    /// Take the current phase, leaving the scanner between phones until the
    /// calling step installs its successor.
    const fn take_phase(&mut self) -> PhonePhase {
        std::mem::replace(&mut self.phase, PhonePhase::Between)
    }

    /// Consume the next character when it has `role`, returning its extent.
    fn next_if_role(&mut self, wanted: impl Fn(PhonCharacterRole) -> bool) -> Option<Range<usize>> {
        let (offset, character) = self
            .rest
            .next_if(|&(_, character)| phon_character_role(character).is_some_and(&wanted))?;
        Some(offset..offset + character.len_utf8())
    }

    /// A base glyph opens a phone, taking a pending prefix with it.
    fn base(&mut self, offset: usize, end: usize, kind: PhoneKind) {
        let (start, kind) = match self.take_phase() {
            PhonePhase::Between => (offset, kind),
            PhonePhase::PrefixPending(prefix) => (prefix.start, PhoneKind::Other),
            PhonePhase::Open(phone) => {
                (self.emit)(phone.finish());
                (offset, kind)
            }
        };
        self.phase = PhonePhase::Open(OpenPhone {
            start,
            end,
            kind,
            tail: PhoneTail::BaseOrCombining,
        });
    }

    /// A combining diacritic or length mark extends the open phone.
    const fn attach(&mut self, end: usize, tail: PhoneTail) -> Result<(), PhonPartReason> {
        match self.take_phase() {
            PhonePhase::Open(phone) => {
                self.phase = PhonePhase::Open(phone.append(end, tail));
                Ok(())
            }
            PhonePhase::Between | PhonePhase::PrefixPending(_) => Err(PhonPartReason::MissingPhone),
        }
    }

    /// An ordinary U+0335 extends the open phone, and only directly after a
    /// base glyph or a combining diacritic.
    const fn reverse(&mut self, end: usize) -> Result<(), PhonPartReason> {
        match self.take_phase() {
            PhonePhase::Open(phone) => match phone.tail {
                PhoneTail::BaseOrCombining => {
                    self.phase = PhonePhase::Open(phone.append(end, PhoneTail::BaseOrCombining));
                    Ok(())
                }
                PhoneTail::Other => Err(PhonPartReason::InvalidReversal),
            },
            PhonePhase::Between | PhonePhase::PrefixPending(_) => Err(PhonPartReason::MissingPhone),
        }
    }

    /// A prefix or suffix diacritic, with the U+0335 that may follow it and
    /// reverse its direction.
    fn affix(&mut self, affix: Affix, offset: usize, end: usize) -> Result<(), PhonPartReason> {
        use PhonCharacterRole as Role;
        let reversal = self.next_if_role(|role| matches!(role, Role::Reversal));
        let reversed = reversal.is_some();
        // The last character this step consumed, and the end of the step.
        let (position, end) = match reversal {
            Some(reversal) => (reversal.start, reversal.end),
            None => (offset, end),
        };
        let has_future_base = self.last_base.is_some_and(|base| position < base);
        let phase = self.take_phase();
        let belongs_before = match (affix, &phase) {
            (Affix::Prefix, PhonePhase::Open(_)) => has_future_base && !reversed,
            (Affix::Prefix, PhonePhase::Between | PhonePhase::PrefixPending(_)) => has_future_base,
            (Affix::Suffix, PhonePhase::Open(_)) => reversed && has_future_base,
            (Affix::Suffix, PhonePhase::Between | PhonePhase::PrefixPending(_)) => true,
        };
        if belongs_before {
            if !has_future_base {
                return Err(PhonPartReason::MissingBase);
            }
            let start = match phase {
                PhonePhase::Between => offset,
                PhonePhase::PrefixPending(prefix) => prefix.start,
                PhonePhase::Open(phone) => {
                    (self.emit)(phone.finish());
                    offset
                }
            };
            self.phase = PhonePhase::PrefixPending(PendingPrefix { start });
            Ok(())
        } else {
            match phase {
                PhonePhase::Open(phone) => {
                    self.phase = PhonePhase::Open(phone.append(end, PhoneTail::Other));
                    Ok(())
                }
                PhonePhase::Between | PhonePhase::PrefixPending(_) => {
                    Err(PhonPartReason::MissingPhone)
                }
            }
        }
    }

    /// A ligature joins the open phone to the base glyph directly after it.
    fn ligature(&mut self) -> Result<(), PhonPartReason> {
        use PhonCharacterRole as Role;
        let PhonePhase::Open(phone) = self.take_phase() else {
            return Err(PhonPartReason::InvalidLigature);
        };
        let Some(base) =
            self.next_if_role(|role| matches!(role, Role::Consonant | Role::OtherBase))
        else {
            return Err(PhonPartReason::InvalidLigature);
        };
        self.phase = PhonePhase::Open(phone.append(base.end, PhoneTail::BaseOrCombining));
        Ok(())
    }

    /// End the open phone before a mark. A prefix still waiting for its base
    /// cannot be separated from it by a mark.
    fn close_for_mark(&mut self) -> Result<(), PhonPartReason> {
        match self.take_phase() {
            PhonePhase::Between => Ok(()),
            PhonePhase::PrefixPending(_) => Err(PhonPartReason::InterruptedPrefix),
            PhonePhase::Open(phone) => {
                (self.emit)(phone.finish());
                Ok(())
            }
        }
    }

    /// A mark that is a unit of its own and belongs to no phone.
    fn mark(&mut self, offset: usize, end: usize, kind: UnitKind) -> Result<(), PhonPartReason> {
        self.close_for_mark()?;
        (self.emit)(SourceUnit {
            range: offset..end,
            kind,
        });
        Ok(())
    }

    /// A run of tone numbers is one unit.
    fn tone(&mut self, offset: usize, mut end: usize) -> Result<(), PhonPartReason> {
        use PhonCharacterRole as Role;
        self.close_for_mark()?;
        while let Some(next) = self.next_if_role(|role| matches!(role, Role::Tone)) {
            end = next.end;
        }
        (self.emit)(SourceUnit {
            range: offset..end,
            kind: UnitKind::Tone,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PhoWord;

    /// Guards: D8 prefix, ligature, reversal and tone examples preserve the specified phone
    ///   boundaries.
    /// Kind: boundary
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. Admission still computes boundaries from
    ///   actual Unicode characters and their placement.
    /// State: none
    /// Concurrency: none
    #[test]
    fn d8_examples_admit_source_owned_phone_boundaries() -> Result<(), Box<dyn std::error::Error>> {
        for (source, expected) in [
            ("ⁿdʰa̤ː²¹⁴", vec!["ⁿdʰ", "a̤ː"]),
            ("t͡sʰa", vec!["t͡sʰ", "a"]),
            ("ʰta", vec!["ʰt", "a"]),
            ("aⁿ", vec!["aⁿ"]),
            ("aᵐba", vec!["a", "ᵐb", "a"]),
            ("kʰ̵a", vec!["k", "ʰ̵a"]),
            ("aⁿ̵b", vec!["aⁿ̵", "b"]),
            ("kʰ̵", vec!["kʰ̵"]),
            ("a͡b͡c", vec!["a͡b͡c"]),
            ("a̵", vec!["a̵"]),
        ] {
            let word = PhonSourceWord::from_text(source)?;
            assert_eq!(word.phones().collect::<Vec<_>>(), expected, "{source}");
            assert_eq!(word.comparison_text(), source);
        }
        Ok(())
    }

    /// A placement failure names the failing part and a character boundary
    /// inside it.
    /// Guards: Invalid placements retain the failing source part and a character-boundary offset.
    /// Kind: boundary
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. The first failed lexical step must identify
    ///   the actual incoming bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn d8_part_rejections_preserve_the_failing_source() -> Result<(), Box<dyn std::error::Error>> {
        for source in [
            "a⁶̃", "a͡ⁿb", "ta..ta", "taˈ.ta", "kæt~", "̃a", "a͡", "͡a", "aː̵", "ⁿ", "a+̃",
        ] {
            match PhonSourceWord::from_text(source) {
                Ok(_) => return Err(format!("unexpected D8 admission: {source}").into()),
                Err(PhonSourceError::Part { part, offset, .. }) => {
                    assert_eq!(part, source);
                    assert!(source.is_char_boundary(offset));
                }
                Err(PhonSourceError::PartWithoutBase { part }) => {
                    return Err(format!(
                        "{source}: a placement failure was reported as a part {part:?} without a base glyph"
                    ).into())
                }
            }
        }
        Ok(())
    }

    /// The first failing character decides the reason, whatever follows it.
    /// Guards: The first invalid character determines the refusal and byte offset.
    /// Kind: policy
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. Diagnostic precedence over competing defects
    ///   is a semantic decision over raw input.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_first_failing_character_decides_the_reason() {
        for (source, offset, reason) in [
            ("kæt~", 4, PhonPartReason::UnknownCharacter('~')),
            // The diacritic fails before the unknown character is reached.
            ("\u{0303}a~", 0, PhonPartReason::MissingPhone),
            ("ta..ta", 3, PhonPartReason::AdjacentBoundaries),
            // A prefix with no base glyph ahead falls to the phone before it,
            // and there is none.
            ("\u{207F}", 0, PhonPartReason::MissingPhone),
            // A suffix with no phone before it is owed to a base glyph ahead.
            ("\u{02B0}", 0, PhonPartReason::MissingBase),
        ] {
            assert_eq!(
                PhonSourceWord::from_text(source).err(),
                Some(PhonSourceError::Part {
                    part: source,
                    offset,
                    reason
                }),
                "{source}"
            );
        }
    }

    /// Guards: D2 comparison, D3 phones and D4 timed elements preserve their distinct mark and
    ///   geminate rules.
    /// Kind: policy
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. Private scanner units prevent corruption while
    ///   these projections still encode different specification choices.
    /// State: none
    /// Concurrency: none
    #[test]
    fn projections_keep_their_separate_source_meanings() -> Result<(), Box<dyn std::error::Error>> {
        let word = PhonSourceWord::from_text("ˈbʌ^tt⁶‿a+b|ˈa‖t")?;
        assert_eq!(word.comparison_text(), "ˈbʌ^tt⁶‿a+b|ˈa‖t");
        assert_eq!(word.phones().collect::<String>(), "bʌttabat");
        assert_eq!(
            word.phones().collect::<Vec<_>>(),
            ["b", "ʌ", "t", "t", "a", "b", "a", "t"]
        );
        assert_eq!(
            word.timed_elements().collect::<Vec<_>>(),
            ["b", "ʌ", "^", "tt", "a", "b", "a", "t"]
        );
        for (source, expected) in [
            ("ttt", vec!["tt", "t"]),
            ("t.t", vec!["t", "t"]),
            ("aa", vec!["a", "a"]),
            ("*", vec!["*"]),
            ("(1:3.)", vec!["(1:3.)"]),
        ] {
            let word = PhonSourceWord::from_text(source)?;
            assert_eq!(word.timed_elements().collect::<Vec<_>>(), expected);
        }
        Ok(())
    }

    /// Guards: Group parts retain their order and refuse an unattached diacritic within one
    ///   part, even when the preceding part has a phone.
    /// Kind: boundary
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. A nonempty group proof cannot certify
    ///   placement inside each external part.
    /// State: none
    /// Concurrency: none
    #[test]
    fn group_parts_are_admitted_independently() -> Result<(), Box<dyn std::error::Error>> {
        let item = group("o", &["ʁəvwaʁ"])?;
        let word = prepare_item(&item)?
            .admit()
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(word.comparison_text(), "oʁəvwaʁ");
        assert_eq!(word.phones().collect::<String>(), "oʁəvwaʁ");
        let invalid = group("a", &["̃b"])?;
        assert!(prepare_item(&invalid)?.admit().is_err());
        Ok(())
    }

    fn prepare_item(item: &PhoItem) -> Result<SourceItem<'_>, Box<dyn std::error::Error>> {
        SourceItem::of(item).map_err(|pause| {
            format!("expected a word or group without an inner pause, read {pause:?}").into()
        })
    }

    fn group(first: &str, rest: &[&str]) -> Result<PhoItem, Box<dyn std::error::Error>> {
        let rest = rest.iter().map(|part| {
            PhoWord::new(crate::Location::Unlocated, *part)
                .map_err(|error| format!("a remaining part is one word: {error:?}"))
        });
        let words = NonEmptyVec::try_new(
            PhoWord::new(crate::Location::Unlocated, first)
                .map_err(|error| format!("the first part is one word: {error:?}"))?,
            rest,
        )?;
        Ok(PhoItem::Group(PhoGroupWords::new(words)))
    }

    /// Phon's answer to its issue 14: the base-glyph requirement applies to
    /// each part of a phonetic group, so a part of marks alone is refused even
    /// beside parts that hold phones.
    /// Guards: A group part holding no base glyph is refused and named, whatever the other parts
    ///   hold (phon-chat-tiers issue 14, `invalid-4-1-mark-part-in-group`).
    /// Kind: boundary
    /// Not a type: `SourcePart` admission requires a phone, so no admitted part lacks one. Whether a
    ///   raw group member holds a base glyph is decided by scanning its actual characters.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_group_part_without_a_base_glyph_is_refused() -> Result<(), Box<dyn std::error::Error>> {
        for (first, rest, failing) in [
            ("ta", &["\u{02C8}", "ka"][..], "\u{02C8}"),
            ("\u{02C8}", &["ta"][..], "\u{02C8}"),
            ("ta", &["\u{2076}"][..], "\u{2076}"),
            ("\u{02C8}", &["\u{02CC}"][..], "\u{02C8}"),
        ] {
            let item = group(first, rest)?;
            assert_eq!(
                prepare_item(&item)?.admit().err(),
                Some(PhonSourceError::PartWithoutBase { part: failing }),
                "{first:?} {rest:?}"
            );
        }
        Ok(())
    }

    /// A joining mark standing as a group part or a word of its own has no
    /// phone beside it, so D8 step 9 refuses it before the base-glyph check.
    /// Guards: A bare `+`, `|` or `‖` is refused by step 9, and a bare stress or tone mark for
    ///   holding no base glyph.
    /// Kind: boundary
    /// Not a type: The joining-mark role is a generated registry class, but whether a raw token has
    ///   a phone on each side is decided by scanning its actual characters.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_bare_mark_is_refused() -> Result<(), Box<dyn std::error::Error>> {
        for source in ["\u{2016}", "|", "+"] {
            assert_eq!(
                PhonSourceWord::from_text(source).err(),
                Some(PhonSourceError::Part {
                    part: source,
                    offset: 0,
                    reason: PhonPartReason::JoiningMarkWithoutPhoneBefore,
                }),
                "{source}"
            );
        }
        for source in ["\u{02C8}", "\u{02CC}", "\u{2076}"] {
            assert_eq!(
                PhonSourceWord::from_text(source).err(),
                Some(PhonSourceError::PartWithoutBase { part: source }),
                "{source}"
            );
        }
        let item = group("ta", &["\u{2016}", "ka"])?;
        assert!(matches!(
            prepare_item(&item)?.admit().err(),
            Some(PhonSourceError::Part {
                part: "\u{2016}",
                reason: PhonPartReason::JoiningMarkWithoutPhoneBefore,
                ..
            })
        ));
        Ok(())
    }

    /// D8 step 9 (phon-chat-tiers issue 15): `+`, `|` and `‖` stand directly
    /// between two phones of one part, with only stress marks allowed beside
    /// them; a phone may begin with a diacritic owed to its base glyph.
    /// Guards: Joining marks between phones are admitted, and every edge, doubled or interrupted
    ///   placement is refused at the mark with the side that lacks its phone.
    /// Kind: policy
    /// Not a type: The scanner's Joint state carries the pending mark between characters, but
    ///   which raw characters stand beside a mark is a property of the actual input.
    /// State: none
    /// Concurrency: none
    #[test]
    fn joining_marks_stand_between_two_phones() {
        for source in [
            "ka+ta",
            "ka|ta",
            "ka\u{2016}ta",
            "ka\u{2016}\u{02C8}ta",
            "ka\u{02C8}+ta",
            "ka+\u{02B0}ta",
            "ka+\u{207F}da",
        ] {
            assert!(PhonSourceWord::from_text(source).is_ok(), "{source}");
        }
        use PhonPartReason::{
            JoiningMarkWithoutPhoneAfter as After, JoiningMarkWithoutPhoneBefore as Before,
        };
        for (source, offset, reason) in [
            ("ka+", 2, After),
            ("+ka", 0, Before),
            ("\u{2016}ba", 0, Before),
            ("\u{02C8}\u{2016}ba", 2, Before),
            ("ta\u{2016}", 2, After),
            ("ka++ta", 2, After),
            ("ka.\u{2016}ta", 3, Before),
            ("ka\u{2016}.ta", 2, After),
            ("ka\u{2076}\u{2016}ta", 5, Before),
            ("ka\u{2016}|ta", 2, After),
            ("ka\u{203F}+ta", 5, Before),
        ] {
            assert_eq!(
                PhonSourceWord::from_text(source).err(),
                Some(PhonSourceError::Part {
                    part: source,
                    offset,
                    reason
                }),
                "{source}"
            );
        }
    }

    /// The per-part placement steps are unchanged: a diacritic in a
    /// marks-only part still needs a phone in that same part.
    /// Guards: A base in a different part cannot authorize a diacritic-only part.
    /// Kind: policy
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. Part-local placement and word-wide base
    ///   admission intentionally have different scopes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_part_without_a_base_glyph_cannot_place_a_diacritic()
    -> Result<(), Box<dyn std::error::Error>> {
        for [first, second] in [["ta", "\u{0303}"], ["ta", "\u{207F}"]] {
            let item = group(first, &[second])?;
            assert!(
                prepare_item(&item)?.admit().is_err(),
                "{first:?} {second:?}"
            );
        }
        Ok(())
    }

    /// Guards: D2 projection reuses the original allocation for single words and pauses.
    /// Kind: measurement
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. A Cow type permits owned data, so pointer
    ///   reuse must be observed on the actual projection.
    /// State: none
    /// Concurrency: none
    #[test]
    fn d2_projection_borrows_unchanged_source() -> Result<(), Box<dyn std::error::Error>> {
        for source in ["a", "ˈbʌ^tt⁶‿a+b|ˈa‖t", "(.)", "(1:3.)"] {
            let word = PhonSourceWord::from_text(source)?;
            let projection: std::borrow::Cow<'_, str> = word.comparison_text();
            assert!(
                matches!(projection, std::borrow::Cow::Borrowed(text)
                if std::ptr::eq(text, source)),
                "unchanged source must not be copied"
            );
        }
        Ok(())
    }

    /// Guards: Only a multi-part discontinuous group requires an owned comparison string.
    /// Kind: measurement
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. The borrow-or-join allocation policy depends
    ///   on the actual part count.
    /// State: none
    /// Concurrency: none
    #[test]
    fn d2_projection_only_owns_a_discontinuous_group() -> Result<(), Box<dyn std::error::Error>> {
        for (first, rest, expected) in [
            ("o", &[][..], Cow::Borrowed("o")),
            ("o", &["ʁəvwaʁ"][..], Cow::Owned("oʁəvwaʁ".to_owned())),
        ] {
            let group = group(first, rest)?;
            let word = prepare_item(&group)?
                .admit()
                .map_err(|error| format!("{error:?}"))?;
            let projection: std::borrow::Cow<'_, str> = word.comparison_text();
            assert_eq!(
                std::mem::discriminant(&projection),
                std::mem::discriminant(&expected)
            );
            assert_eq!(projection, expected);
        }
        Ok(())
    }

    /// Guards: One complete phone or pause is accepted while multiple phones and stray marks are
    ///   refused.
    /// Kind: boundary
    /// Not a type: `PhonSourceWord` retains D8 scanner units tied to its source, with distinct
    ///   source-index tags and private phone phases. External characters must be fully scanned
    ///   before granting the single-segment capability.
    /// State: none
    /// Concurrency: none
    #[test]
    fn alignment_side_admission_requires_one_complete_phone_or_pause() {
        for source in ["a̤ː", "t͡sʰ", "*", "(.)", "(2)"] {
            assert!(is_one_phone_or_pause(source), "{source}");
        }
        // Two phones, a mark beside a phone, a bare mark, a refused part.
        for source in [
            "ka", "tt", "ˈa", "a⁶", "a^", "a‿", "ˈ", "⁶", "̃a", "kæt~", "",
        ] {
            assert!(!is_one_phone_or_pause(source), "{source}");
        }
    }

    /// A part with no base glyph has no character at fault, so the refusal
    /// names the part and no offset.
    /// Guards: A part without a base glyph is reported by its own text, without an invented offset.
    /// Kind: transcript
    /// Not a type: `PartWithoutBase` holds no offset field, so none can be invented; the exact
    ///   wording users read is an observable choice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_part_without_a_base_glyph_is_named_without_an_offset()
    -> Result<(), Box<dyn std::error::Error>> {
        let item = group("ta", &["\u{02C8}"])?;
        let error = prepare_item(&item)?.admit().err().ok_or("no base glyph")?;
        assert_eq!(
            error.to_string(),
            "Phon source part \"\u{02C8}\" contains no base glyph"
        );
        Ok(())
    }
}
