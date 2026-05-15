import {
  alignedVerticallyLeft,
  amountOfVisible,
  between,
  countIs,
  defineLayoutSpec,
  exists,
  forAll,
  heightIn,
  inside,
  none,
  singleLineText,
  tableLayout,
  textLinesAtMost,
  visible,
  widthIn,
  widthMatches
} from '@uilint/core';
import type { ConstraintSource } from '@uilint/core';

export const markdownBodySpec = defineLayoutSpec((ctx) => {
  const main = ctx.el('[data-testid="main"]', 'main');
  const markdownBody = ctx.el('[data-testid="markdown-body"]', 'markdown body');
  const headings = ctx.group('[data-testid="markdown-body"] h1, [data-testid="markdown-body"] h2, [data-testid="markdown-body"] h3', 'headings');
  const paragraphs = ctx.group('[data-testid="markdown-body"] p', 'paragraphs');
  const lists = ctx.group('[data-testid="markdown-body"] ul, [data-testid="markdown-body"] ol', 'lists');
  const preBlocks = ctx.group('[data-testid="markdown-body"] pre', 'code blocks');
  const blockquotes = ctx.group('[data-testid="markdown-body"] blockquote', 'blockquotes');
  const tables = ctx.group('[data-testid="markdown-body"] table', 'tables');
  const detailBlocks = ctx.group('[data-testid="markdown-body"] details', 'details');
  const tableCells = ctx.group('[data-testid="markdown-body"] th, [data-testid="markdown-body"] td', 'table cells');

  ctx.must((rt) => {
    const constraints: ConstraintSource[] = [
      visible(markdownBody, true),
      inside(markdownBody, main, { left: between(0, 1200), right: between(0, 1200) }),
      widthIn(markdownBody, between(320, 1240)),
      heightIn(markdownBody, between(240, 1800)),
      countIs(headings, between(1, 50)),
      amountOfVisible(headings, between(1, 50)),
      forAll(headings, (heading) => [
        inside(heading, markdownBody),
        textLinesAtMost(heading, 2)
      ]),
      forAll(paragraphs, (paragraph) => [
        inside(paragraph, markdownBody),
        widthIn(paragraph, between(260, 1120))
      ]),
      forAll(lists, (list) => [
        widthIn(list, between(260, 1120))
      ]),
      forAll(preBlocks, (pre) => [
        widthIn(pre, between(260, 1120)),
        heightIn(pre, between(40, 420))
      ]),
      forAll(blockquotes, (quote) => [
        widthIn(quote, between(260, 1120))
      ]),
      forAll(tables, (table) => [
        widthIn(table, between(260, 1120))
      ]),
      forAll(detailBlocks, (details) => [
        widthIn(details, between(260, 1120))
      ]),
      countIs(preBlocks, between(1, 10)),
      countIs(blockquotes, between(1, 10)),
      countIs(tables, between(1, 10)),
      countIs(detailBlocks, between(1, 10)),
      exists(headings, (heading) => textLinesAtMost(heading, 1)),
      none(headings, (heading) => heightIn(heading, between(120, 400))),
      tableLayout(tableCells, { columns: 2, horizontalMargin: between(-1, 1), verticalMargin: between(-1, 1) }),
      alignedVerticallyLeft([markdownBody], 0),
      widthMatches(markdownBody, main, { ratio: between(0.3, 1) })
    ];

    return constraints;
  });
});
