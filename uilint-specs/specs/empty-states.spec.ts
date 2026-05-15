import {
  almostSquared,
  between,
  centered,
  countIs,
  defineLayoutSpec,
  eq,
  gte,
  heightIn,
  inside,
  present,
  textMatches,
  visible,
  widthIn
} from '@uilint/core';

export const emptyStatesSpec = defineLayoutSpec((ctx) => {
  const main = ctx.el('[data-testid="main"]', 'main');
  const emptyRight = ctx.el('[data-testid="empty-right"]', 'empty right');
  const emptyRightIcon = ctx.el('[data-testid="empty-right"] svg', 'empty icon');
  const emptyRightText = ctx.el('[data-testid="empty-right"] div', 'empty text');
  const sidebar = ctx.el('[data-testid="sidebar"]', 'sidebar');
  const loadingProjects = ctx.el('[data-testid="loading-projects"]', 'loading projects');
  const errorProjects = ctx.el('[data-testid="error-projects"]', 'error projects');
  const projectRows = ctx.group('[data-testid="project-row"]', 'project rows');
  const sessionRows = ctx.group('[data-testid="session-row"]', 'session rows');

  ctx.must(
    visible(emptyRight, true),
    present(emptyRight, true),
    inside(emptyRight, main, { left: eq(0), right: eq(0), top: eq(0), bottom: eq(0) }),
    centered(emptyRightText, main, { h: between(-40, 40), v: between(-80, 80) }),
    textMatches(emptyRight, /Select a session/i),
    widthIn(emptyRightText, between(220, 760)),
    heightIn(emptyRightText, between(40, 140)),
    visible(emptyRightIcon, true),
    almostSquared(emptyRightIcon, 0.2),
    widthIn(emptyRightIcon, between(48, 96)),
    inside(emptyRightIcon, emptyRight),
    inside(sidebar, ctx.view, { left: eq(0), top: gte(40) }),
    present(loadingProjects, false),
    present(errorProjects, false),
    countIs(projectRows, eq(0)),
    countIs(sessionRows, eq(0))
  );
});
