//! A typed phonology tier owns its D8 verdict and observed pauses.

use super::super::{PhonPauseRef, PhonSource, PhonologyTierRef};
use super::{PhonSourceError, PhonSourceWord, PhonSourceWords, SourceItem, SourceItemKind};
use crate::model::{NonEmptyVec, PhoTier};
use std::marker::PhantomData;

/// An item of a source tier that D8 refuses, at its position in that
/// tier's own index space.
pub(crate) struct RefusedSourceWord<'a, S: PhonSource> {
    item: S::Index,
    location: crate::Location,
    error: PhonSourceError<'a>,
}

impl<'a, S: PhonSource> RefusedSourceWord<'a, S> {
    /// Where the refused item was written, taken from the item itself.
    pub(crate) const fn location(&self) -> crate::Location {
        self.location
    }

    /// Which item of the tier was refused.
    pub(crate) const fn item(&self) -> S::Index {
        self.item
    }

    /// Why D8 refuses it.
    pub(crate) const fn error(&self) -> &PhonSourceError<'a> {
        &self.error
    }
}

/// How much of an admitted source tier a reading keeps: what
/// [`SourceVerdict::Admitted`] holds.
///
/// Rule 4.1's verdict is the same whichever reading runs; only the payload
/// of an admitted tier differs. The main-tier alignment and the source's own
/// report need the verdict alone ([`VerdictOnly`]); a companion tier that
/// compares itself with the source needs its words ([`WithWords`]).
pub(crate) trait SourceReading {
    /// What an admitted tier keeps.
    type Admitted<'a, S: PhonSource>;
    /// The admitted words collected so far, while no word has been refused.
    type Collecting<'a, S: PhonSource>;

    /// Nothing collected yet, for a tier of `items` items.
    fn start<'a, S: PhonSource>(items: usize) -> Self::Collecting<'a, S>;
    /// Judge one item under D8, keeping it when it is admitted.
    fn read<'a, S: PhonSource>(
        collecting: &mut Self::Collecting<'a, S>,
        item: &SourceItem<'a>,
    ) -> Result<(), PhonSourceError<'a>>;
    /// Every item was admitted.
    fn finish<S: PhonSource>(collecting: Self::Collecting<'_, S>) -> Self::Admitted<'_, S>;
}

/// The reading that keeps D8's verdict and builds no word.
pub(crate) enum VerdictOnly {}

/// The proof that D8 admitted every item of a tier, with nothing built.
pub(crate) struct AllAdmitted;

impl SourceReading for VerdictOnly {
    type Admitted<'a, S: PhonSource> = AllAdmitted;
    type Collecting<'a, S: PhonSource> = ();

    fn start<'a, S: PhonSource>(_items: usize) -> Self::Collecting<'a, S> {}

    fn read<'a, S: PhonSource>(
        (): &mut Self::Collecting<'a, S>,
        item: &SourceItem<'a>,
    ) -> Result<(), PhonSourceError<'a>> {
        item.check()
    }

    fn finish<S: PhonSource>((): Self::Collecting<'_, S>) -> Self::Admitted<'_, S> {
        AllAdmitted
    }
}

/// The reading that keeps every admitted word, for a companion to compare.
pub(crate) enum WithWords {}

impl SourceReading for WithWords {
    type Admitted<'a, S: PhonSource> = PhonSourceWords<'a, S>;
    type Collecting<'a, S: PhonSource> = Vec<PhonSourceWord<'a>>;

    fn start<'a, S: PhonSource>(items: usize) -> Self::Collecting<'a, S> {
        Vec::with_capacity(items)
    }

    fn read<'a, S: PhonSource>(
        words: &mut Self::Collecting<'a, S>,
        item: &SourceItem<'a>,
    ) -> Result<(), PhonSourceError<'a>> {
        words.push(item.admit()?);
        Ok(())
    }

    fn finish<S: PhonSource>(words: Self::Collecting<'_, S>) -> Self::Admitted<'_, S> {
        PhonSourceWords {
            words,
            source: PhantomData,
        }
    }
}

/// What Phon rule 4.1 makes of one source tier.
///
/// Rule 4.1 asks every word of the tier to be a pause token or accepted by
/// D8, and leaves a phonetic group that holds a pause token to the
/// group-pause rules (1.6, 2.7, 3.8). Its three answers are three states, so
/// a caller cannot read words from a tier rule 4.1 refused, nor take a group
/// pause for a D8 refusal. `R` is how much of an admitted tier is kept.
pub(crate) enum SourceVerdict<'a, S: PhonSource, R: SourceReading> {
    /// Every item is a pause token or a word D8 accepts.
    Admitted(R::Admitted<'a, S>),
    /// Every item, outside any group holding a pause, that D8 refuses, in
    /// tier order: each is reported, and the others are still judged.
    Refused(NonEmptyVec<RefusedSourceWord<'a, S>>),
    /// D8 accepts every other item, and a phonetic group holds a pause
    /// token: the first such group, for the group-pause rule to report.
    GroupPause {
        /// Which item of the tier is the group.
        item: S::Index,
        /// The pause token inside it.
        pause: PhonPauseRef<'a>,
    },
}

/// While admitting, the reader may keep words. Either obstruction
/// consumes that collection. A later D8 refusal outranks a group pause.
enum Pass<'a, S: PhonSource, R: SourceReading> {
    Admitting(R::Collecting<'a, S>),
    BlockedByGroup {
        item: S::Index,
        pause: PhonPauseRef<'a>,
    },
    Refusing(NonEmptyVec<RefusedSourceWord<'a, S>>),
}

/// A genuine whole-item pause in the tier's own index space.
pub(crate) struct ObservedPause<'a, I> {
    position: I,
    token: PhonPauseRef<'a>,
}

impl<'a, I: Copy> ObservedPause<'a, I> {
    pub(crate) const fn position(&self) -> I {
        self.position
    }

    pub(crate) const fn token(&self) -> PhonPauseRef<'a> {
        self.token
    }
}

/// One typed source tier retains the decisions from a single item walk.
pub(crate) struct SourceAdmission<'a, S: PhonSource, R: SourceReading> {
    tier: PhonologyTierRef<'a, S>,
    verdict: SourceVerdict<'a, S, R>,
    pauses: Vec<ObservedPause<'a, S::Index>>,
}

impl<'a, S: PhonSource, R: SourceReading> SourceAdmission<'a, S, R> {
    /// A refused word anywhere outranks a group pause. After the first
    /// refusal, every following item is still judged and its pause retained.
    pub(crate) fn of(tier: PhonologyTierRef<'a, S>) -> Self {
        let items = &tier.body().items;
        let mut pass = Pass::<S, R>::Admitting(R::start::<S>(items.len()));
        let mut pauses = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let index = S::Index::from(position);
            let input = match SourceItem::of(item) {
                Ok(input) => input,
                Err(pause) => {
                    if let Pass::Admitting(_) = pass {
                        pass = Pass::BlockedByGroup { item: index, pause };
                    }
                    continue;
                }
            };
            if let SourceItemKind::Pause(token) = input.0 {
                pauses.push(ObservedPause {
                    position: index,
                    token,
                });
            }

            let verdict = match &mut pass {
                Pass::Admitting(collecting) => R::read::<S>(collecting, &input),
                Pass::BlockedByGroup { .. } | Pass::Refusing(_) => input.check(),
            };
            if let Err(error) = verdict {
                let refused = RefusedSourceWord {
                    item: index,
                    location: item.location(),
                    error,
                };
                match &mut pass {
                    Pass::Refusing(all) => all.push(refused),
                    Pass::Admitting(_) | Pass::BlockedByGroup { .. } => {
                        pass = Pass::Refusing(NonEmptyVec::new(refused, []));
                    }
                }
            }
        }
        let verdict = match pass {
            Pass::Admitting(collecting) => SourceVerdict::Admitted(R::finish::<S>(collecting)),
            Pass::BlockedByGroup { item, pause } => SourceVerdict::GroupPause { item, pause },
            Pass::Refusing(refused) => SourceVerdict::Refused(refused),
        };
        Self {
            tier,
            verdict,
            pauses,
        }
    }

    pub(crate) const fn body(&self) -> &'a PhoTier {
        self.tier.body()
    }

    pub(crate) const fn verdict(&self) -> &SourceVerdict<'a, S, R> {
        &self.verdict
    }

    /// Every refusal in tier order, used by both report and alignment.
    pub(crate) fn refused(&self) -> &[RefusedSourceWord<'a, S>] {
        match &self.verdict {
            SourceVerdict::Refused(refused) => refused.as_slice(),
            SourceVerdict::Admitted(_) | SourceVerdict::GroupPause { .. } => &[],
        }
    }

    pub(crate) fn pauses(&self) -> &[ObservedPause<'a, S::Index>] {
        &self.pauses
    }

    pub(crate) fn judged(&self) -> JudgedTier<'_, 'a, S> {
        JudgedTier {
            tier: self.tier,
            pauses: &self.pauses,
            refused: self.refused(),
        }
    }
}

/// The positional reader gets the actual source and its ordered evidence in
/// one value. Only source-tier admission can issue it.
pub(crate) struct JudgedTier<'read, 'a, S: PhonSource> {
    tier: PhonologyTierRef<'a, S>,
    pauses: &'read [ObservedPause<'a, S::Index>],
    refused: &'read [RefusedSourceWord<'a, S>],
}

impl<'read, 'a, S: PhonSource> JudgedTier<'read, 'a, S> {
    pub(crate) const fn tier(&self) -> PhonologyTierRef<'a, S> {
        self.tier
    }

    pub(crate) const fn pauses(&self) -> &'read [ObservedPause<'a, S::Index>] {
        self.pauses
    }

    pub(crate) fn can_judge_position(&self, position: S::Index) -> bool {
        self.refused
            .binary_search_by_key(&position.into(), |refused| refused.item().into())
            .is_err()
    }
}
