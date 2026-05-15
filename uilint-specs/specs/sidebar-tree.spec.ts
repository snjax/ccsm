import {
  alignedVerticallyLeft,
  alignedVerticallyRight,
  between,
  countIs,
  defineLayoutSpec,
  forAll,
  heightIn,
  inside,
  present,
  singleLineText,
  textDoesNotOverflow,
  textLinesAtMost,
  visible,
  widthIn,
  widthMatches
} from '@uilint/core';
import type { ConstraintSource } from '@uilint/core';

export const sidebarTreeSpec = defineLayoutSpec((ctx) => {
  const sidebar = ctx.el('[data-testid="sidebar"]', 'sidebar');
  const sidebarTree = ctx.el('[data-testid="sidebar-tree"]', 'sidebar tree');
  const projectRows = ctx.group('[data-testid="project-row"]', 'project rows');
  const projectNames = ctx.group('[data-testid="project-name"]', 'project names');
  const sessionRows = ctx.group('[data-testid="session-row"]', 'session rows');
  const sessionTitles = ctx.group('[data-testid="session-row-title"]', 'session titles');
  const sessionMetas = ctx.group('[data-testid="session-row-meta"]', 'session metas');

  ctx.must((rt) => {
    const rows = rt.group(projectRows);
    const constraints: ConstraintSource[] = [
      present(sidebarTree, true),
      visible(sidebarTree, true),
      inside(sidebarTree, sidebar, { left: between(0, 24), right: between(0, 24), top: between(0, 24) }),
      widthIn(sidebar, between(220, 620)),
      countIs(projectRows, between(1, 20)),
      forAll(projectRows, (row) => [
        visible(row, true),
        widthIn(row, between(190, 600)),
        heightIn(row, between(28, 64))
      ]),
      forAll(projectNames, (name) => [
        visible(name, true),
        singleLineText(name)
      ]),
      alignedVerticallyLeft(projectRows, 6),
      countIs(projectNames, between(1, 20)),
      countIs(sessionRows, between(1, 20)),
      forAll(sessionRows, (row) => [
        visible(row, true),
        widthIn(row, between(170, 580)),
        heightIn(row, between(34, 104))
      ]),
      forAll(sessionTitles, (title) => [
        textLinesAtMost(title, 1),
        widthIn(title, between(120, 560))
      ]),
      forAll(sessionMetas, (meta) => [
        textLinesAtMost(meta, 1)
      ]),
      alignedVerticallyLeft(sessionRows, 8),
      alignedVerticallyRight(sessionRows, 8),
      widthMatches(sidebarTree, sidebar, { ratio: between(0.82, 1) })
    ];

    return constraints;
  });
});
