import { defineScenario } from '@uilint/cli';
import { headerSpec } from '../specs/header.spec.ts';
import { markdownBodySpec } from '../specs/markdown-body.spec.ts';
import { sessionViewSpec } from '../specs/session-view.spec.ts';
import { populatedMock } from '../fixtures/mock-data.ts';

export default defineScenario('selected', async (runtime) => {
  await runtime.page.addInitScript((mock) => {
    localStorage.clear();
    window.__CCSM_MOCK__ = mock;
  }, populatedMock);

  await runtime.goto('/');
  await runtime.page.waitForSelector('[data-testid="project-row"]');
  await runtime.page.getByTestId('project-row').first().click();
  await runtime.page.getByTestId('session-row').first().click();
  await runtime.page.waitForSelector('[data-testid="markdown-body"]');

  await runtime.snapshot('header', headerSpec);
  await runtime.snapshot('session-view', sessionViewSpec);
  await runtime.snapshot('markdown-body', markdownBodySpec);
});
