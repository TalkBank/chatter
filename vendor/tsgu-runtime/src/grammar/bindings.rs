//! Bind each observed native symbol to the one catalogue index for its key.

use std::cmp::Ordering;

use tree_sitter::Language;
use tsgu_kernel::KindId;
use tsgu_kernel::catalogue::{CatalogueCoverage, KindKey, OrderedCatalogue};

use super::{GrammarError, Kind};

/// Bindings in native symbol order, after both sets of visible kinds agree.
pub(super) struct SymbolBindings(Vec<Option<KindId>>);

impl SymbolBindings {
    pub(super) fn admit(language: &Language, kinds: &'static [Kind]) -> Result<Self, GrammarError> {
        let keys = kinds
            .iter()
            .map(|kind| KindKey {
                name: kind.name,
                named: kind.named,
            })
            .collect::<Vec<_>>();
        let catalogue = OrderedCatalogue::try_from_keys(&keys).map_err(|key| {
            GrammarError::Unordered(Kind {
                name: key.name,
                named: key.named,
            })
        })?;
        let count =
            u16::try_from(language.node_kind_count()).map_err(|_| GrammarError::Unreadable)?;
        let mut symbols = Vec::with_capacity(usize::from(count));
        let mut coverage = CatalogueCoverage::new(catalogue);
        let mut first_extra: Option<KindKey<'_>> = None;
        for symbol in 0..count {
            let name = language
                .node_kind_for_id(symbol)
                .ok_or(GrammarError::Unreadable)?;
            let key = KindKey {
                name,
                named: language.node_kind_is_named(symbol),
            };
            let binding = if language.node_kind_is_visible(symbol) {
                let (updated, found) = coverage.observe(key);
                coverage = updated;
                if found.is_none()
                    && first_extra.is_none_or(|extra| matches!(key.compare(extra), Ordering::Less))
                {
                    first_extra = Some(key);
                }
                found
            } else {
                None
            };
            symbols.push(binding);
        }
        // Each lookup supplies both the symbol's result and the matching
        // catalogue witness. Preserve missing-kind priority over extras.
        if let Some(kind) = coverage.first_missing() {
            return Err(GrammarError::MissingKind(Kind {
                name: kind.name,
                named: kind.named,
            }));
        }
        if let Some(extra) = first_extra {
            return Err(GrammarError::ExtraKind {
                name: extra.name.to_owned(),
                named: extra.named,
            });
        }
        Ok(Self(symbols))
    }

    pub(super) fn resolve(&self, symbol: u16) -> Option<KindId> {
        self.0.get(usize::from(symbol)).copied().flatten()
    }
}
