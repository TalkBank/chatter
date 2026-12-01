// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

(() => {
    /** @typedef {'default' | 'dark'} DiagramTheme */
    const darkThemes = new Set(['ayu', 'navy', 'coal']);
    const root = document.documentElement;

    /** Resolve the active mdBook CSS theme to Mermaid's two rendering modes.
     * @returns {DiagramTheme}
     */
    function diagramTheme() {
        for (const cssClass of root.classList) {
            if (darkThemes.has(cssClass)) {
                return 'dark';
            }
        }
        return 'default';
    }

    // This immutable value belongs to the diagrams initialized on this page.
    // Sidebar and same-polarity theme changes do not invalidate it.
    const renderedTheme = diagramTheme();
    mermaid.initialize({ startOnLoad: true, theme: renderedTheme });

    // mdBook owns the CSS theme. Observe its result rather than depending on
    // menu IDs or event ordering. Reload only when diagram colors must change.
    new MutationObserver(() => {
        if (diagramTheme() !== renderedTheme) {
            window.location.reload();
        }
    }).observe(root, { attributes: true, attributeFilter: ['class'] });
})();
