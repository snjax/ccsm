import {
  between,
  defineLayoutSpec,
  eq,
  heightIn,
  inside,
  on,
  present,
  rightOf,
  textMatches,
  visible,
  widthIn
} from '@uilint/core';
import type { ConstraintSource } from '@uilint/core';

export const headerSpec = defineLayoutSpec((ctx) => {
  const appShell = ctx.el('[data-testid="app-shell"]', 'app shell');
  const appHeader = ctx.el('[data-testid="app-header"]', 'app header');
  const projectCountLabel = ctx.el('[data-testid="project-count-label"]', 'project count label');
  const searchInput = ctx.el('[data-testid="search-input"]', 'search input');
  const searchClear = ctx.el('[data-testid="search-clear"]', 'search clear');
  const searchResultCount = ctx.el('[data-testid="search-result-count"]', 'search result count');
  ctx.must((rt) => {
    const clear = rt.el(searchClear);
    const resultCount = rt.el(searchResultCount);
    const constraints: ConstraintSource[] = [
      present(appHeader, true),
      visible(appHeader, true),
      inside(appHeader, appShell, { left: eq(0), right: eq(0), top: eq(0) }),
      on(appHeader, ctx.view, {
        vertical: { elementEdge: 'top', referenceEdge: 'top', range: eq(0) }
      }),
      widthIn(appHeader, between(760, 3900)),
      heightIn(appHeader, between(40, 96)),
      inside(projectCountLabel, appHeader, { left: between(12, 40) }),
      textMatches(projectCountLabel, /sessions in \d+ projects/),
      inside(searchInput, appHeader, { right: between(40, 150) }),
      widthIn(searchInput, between(160, 380)),
      heightIn(searchInput, between(28, 44))
    ];

    if (clear.present) {
      constraints.push(
        visible(searchClear, true),
        inside(searchClear, appHeader),
        rightOf(searchClear, searchInput, between(60, 100))
      );
    } else {
      constraints.push(present(searchClear, false));
    }

    if (resultCount.present) {
      constraints.push(
        visible(searchResultCount, true),
        inside(searchResultCount, appHeader),
        textMatches(searchResultCount, /\d+ results/)
      );
    }

    return constraints;
  });
});
