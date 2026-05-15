import {
  alignedHorizontally,
  between,
  below,
  centered,
  defineLayoutSpec,
  exists,
  gte,
  heightIn,
  inside,
  present,
  singleLineText,
  textMatches,
  visible,
  widthIn
} from '@uilint/core';
import type { ConstraintSource } from '@uilint/core';

export const sessionViewSpec = defineLayoutSpec((ctx) => {
  const main = ctx.el('[data-testid="main"]', 'main');
  const sessionHeader = ctx.el('[data-testid="session-header"]', 'session header');
  const sessionId = ctx.el('[data-testid="session-id"]', 'session id');
  const sessionMeta = ctx.el('[data-testid="session-meta"]', 'session meta');
  const resumeButton = ctx.el('[data-testid="resume-button"]', 'resume button');
  const markdownBody = ctx.el('[data-testid="markdown-body"]', 'markdown body');
  const metaItems = ctx.group('[data-testid="session-meta"] span', 'session meta items');

  ctx.must((rt) => {
    const constraints: ConstraintSource[] = [
      present(sessionHeader, true),
      visible(sessionHeader, true),
      inside(sessionHeader, main, { left: gte(0), right: gte(0), top: gte(0) }),
      heightIn(sessionHeader, between(72, 150)),
      visible(sessionId, true),
      inside(sessionId, sessionHeader),
      textMatches(sessionId, /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/),
      singleLineText(sessionId),
      visible(sessionMeta, true),
      inside(sessionMeta, sessionHeader),
      textMatches(sessionMeta, /Started|Updated|messages/),
      present(resumeButton, true),
      visible(resumeButton, true),
      inside(resumeButton, sessionHeader),
      widthIn(resumeButton, between(120, 240)),
      singleLineText(resumeButton),
      visible(markdownBody, true),
      inside(markdownBody, main, { left: gte(0), right: gte(0) }),
      below(markdownBody, sessionHeader, between(0, 48)),
      widthIn(markdownBody, between(320, 1240)),
      centered(markdownBody, main, { h: between(-80, 80) }),
      alignedHorizontally([sessionId, resumeButton], 64),
      exists(metaItems, (item) => textMatches(item, /messages/))
    ];

    return constraints;
  });
});
