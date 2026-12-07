//! Borrowed rows for positional relationships attached to one utterance.

use std::ops::ControlFlow;

use super::helpers::{PhoPosition, SinPosition, try_visit_pho_positions, try_visit_sin_positions};
use super::positional::Correspondence;
use crate::ParseError;
use crate::model::{PhoItem, SinItem, UtteranceContent};

/// A native relationship with borrowed rows or the finding that blocked it.
pub enum NativePairing<'a, P> {
    /// The actual tiers and their computed correspondence.
    Computed(P),
    /// The comparison could not run. There are no rows to visit.
    Blocked(&'a [ParseError]),
}

impl<'a, P> NativePairing<'a, P> {
    pub(super) fn from_native<I>(
        relation: &Correspondence<I>,
        findings: &'a [ParseError],
        computed: impl FnOnce() -> Option<P>,
    ) -> Option<Self> {
        match relation {
            Correspondence::Computed(_) => computed().map(Self::Computed),
            Correspondence::Blocked => Some(Self::Blocked(findings)),
            Correspondence::ImportedPositional(_) | Correspondence::Explicit(_) => None,
        }
    }
}

/// The populated sides of one native positional row.
pub enum PositionalRow<S, T> {
    /// A source position and the corresponding dependent-tier item.
    Matched(S, T),
    /// A source position with no dependent-tier item.
    MainOnly(S),
    /// A dependent-tier item beyond the source positions.
    TierOnly(T),
}

struct PositionSource<'a, T> {
    main: &'a [UtteranceContent],
    items: &'a [T],
    findings: &'a [ParseError],
}

pub(super) struct RowSink<I, V> {
    items: I,
    visit: V,
}

impl<I: Iterator, V> RowSink<I, V> {
    pub(super) fn new(items: I, visit: V) -> Self {
        Self { items, visit }
    }

    pub(super) fn emit<S, B>(&mut self, main: S) -> ControlFlow<B>
    where
        V: FnMut(PositionalRow<S, I::Item>) -> ControlFlow<B>,
    {
        (self.visit)(match self.items.next() {
            Some(item) => PositionalRow::Matched(main, item),
            None => PositionalRow::MainOnly(main),
        })
    }

    pub(super) fn finish<S, B>(mut self) -> ControlFlow<B>
    where
        V: FnMut(PositionalRow<S, I::Item>) -> ControlFlow<B>,
    {
        for item in self.items {
            (self.visit)(PositionalRow::TierOnly(item))?;
        }
        ControlFlow::Continue(())
    }
}

/// The main tier and `%pho` items from one native computation.
pub struct PhoPairing<'a>(PositionSource<'a, PhoItem>);

impl<'a> PhoPairing<'a> {
    pub(super) fn bind(
        main: &'a [UtteranceContent],
        items: &'a [PhoItem],
        findings: &'a [ParseError],
    ) -> Self {
        Self(PositionSource {
            main,
            items,
            findings,
        })
    }

    /// The findings retained by this computation.
    #[must_use]
    pub const fn findings(&self) -> &'a [ParseError] {
        self.0.findings
    }

    /// Visit borrowed phonological positions and items in order, including unmatched rows.
    pub fn try_visit_rows<B>(
        &self,
        visit: &mut impl FnMut(PositionalRow<PhoPosition<'a>, &'a PhoItem>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let mut rows = RowSink::new(self.0.items.iter(), visit);
        try_visit_pho_positions(self.0.main, &mut |main| rows.emit(main))?;
        rows.finish()
    }
}

/// The main tier and `%sin` items from one native computation.
pub struct SinPairing<'a>(PositionSource<'a, SinItem>);

impl<'a> SinPairing<'a> {
    pub(super) fn bind(
        main: &'a [UtteranceContent],
        items: &'a [SinItem],
        findings: &'a [ParseError],
    ) -> Self {
        Self(PositionSource {
            main,
            items,
            findings,
        })
    }

    /// The findings retained by this computation.
    #[must_use]
    pub const fn findings(&self) -> &'a [ParseError] {
        self.0.findings
    }

    /// Visit borrowed sign positions and items in order, including unmatched rows.
    pub fn try_visit_rows<B>(
        &self,
        visit: &mut impl FnMut(PositionalRow<SinPosition<'a>, &'a SinItem>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let mut rows = RowSink::new(self.0.items.iter(), visit);
        try_visit_sin_positions(self.0.main, &mut |main| rows.emit(main))?;
        rows.finish()
    }
}
