import {
  alignedVerticallyLeft,
  alignedVerticallyRight,
  between,
  countIs,
  defineLayoutSpec,
  exists,
  forAll,
  inside,
  present,
  rightOf,
  textMatches,
  visible,
  widthIn
} from '@uilint/core';
import type { ConstraintSource } from '@uilint/core';

export const searchFilterSpec = defineLayoutSpec((ctx) => {
  const appHeader = ctx.el('[data-testid="app-header"]', 'app header');
  const searchInput = ctx.el('[data-testid="search-input"]', 'search input');
  const searchClear = ctx.el('[data-testid="search-clear"]', 'search clear');
  const searchResultCount = ctx.el('[data-testid="search-result-count"]', 'search result count');
  const sidebarTree = ctx.el('[data-testid="sidebar-tree"]', 'sidebar tree');
  const projectRows = ctx.group('[data-testid="project-row"]', 'project rows');
  const sessionRows = ctx.group('[data-testid="session-row"]', 'session rows');
  const snippets = ctx.group('[data-testid="session-row-snippet"]', 'session snippets');
  const marks = ctx.group('[data-testid="session-row"] mark', 'search marks');

  ctx.must((rt) => {
    const constraints: ConstraintSource[] = [
      present(searchClear, true),
      visible(searchClear, true),
      rightOf(searchClear, searchInput, between(60, 100)),
      visible(searchResultCount, true),
      present(searchResultCount, true),
      inside(searchResultCount, appHeader),
      textMatches(searchResultCount, /\d+ results/),
      visible(sidebarTree, true),
      countIs(projectRows, between(1, 1)),
      countIs(sessionRows, between(2, 2)),
      countIs(snippets, between(2, 2)),
      forAll(sessionRows, (row) => [
        visible(row, true),
        widthIn(row, between(170, 580))
      ]),
      forAll(snippets, (snippet) => [
        visible(snippet, true),
        textMatches(snippet, /overflow/i)
      ]),
      forAll(marks, (mark) => [visible(mark, true), textMatches(mark, /overflow/i)]),
      exists(marks, (mark) => textMatches(mark, /overflow/i)),
      alignedVerticallyLeft(sessionRows, 8),
      alignedVerticallyRight(sessionRows, 8)
    ];

    return constraints;
  });
});
