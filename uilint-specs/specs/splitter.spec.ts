import {
  between,
  defineLayoutSpec,
  eq,
  gte,
  heightIn,
  inside,
  leftOf,
  present,
  visible,
  widthIn
} from '@uilint/core';

export const splitterSpec = defineLayoutSpec((ctx) => {
  const appShell = ctx.el('[data-testid="app-shell"]', 'app shell');
  const appHeader = ctx.el('[data-testid="app-header"]', 'app header');
  const sidebar = ctx.el('[data-testid="sidebar"]', 'sidebar');
  const splitter = ctx.el('[data-testid="splitter"]', 'splitter');
  const main = ctx.el('[data-testid="main"]', 'main');

  ctx.must(
    present(splitter, true),
    visible(splitter, true),
    inside(splitter, appShell),
    belowOrTouchWorkspace(splitter, appHeader),
    widthIn(splitter, between(2, 12)),
    heightIn(splitter, gte(680)),
    leftOf(sidebar, splitter, between(-2, 2)),
    leftOf(splitter, main, between(-2, 2)),
    leftOf(sidebar, main, between(0, 12)),
    widthIn(sidebar, between(220, 620)),
    widthIn(main, between(420, 3300))
  );
});

function belowOrTouchWorkspace(a: Parameters<typeof inside>[0], b: Parameters<typeof inside>[0]) {
  return inside(a, b, { top: gte(48), bottom: gte(-2200) }, 'splitter starts below header');
}
