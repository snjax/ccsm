import { defineScenario } from '@uilint/cli';
import { emptyStatesSpec } from '../specs/empty-states.spec.ts';
import { headerSpec } from '../specs/header.spec.ts';
import { splitterSpec } from '../specs/splitter.spec.ts';
import { emptyMock } from '../fixtures/mock-data.ts';

export default defineScenario('empty', async (runtime) => {
  await runtime.page.addInitScript((mock) => {
    localStorage.clear();
    window.__CCSM_MOCK__ = mock;
  }, emptyMock);

  await runtime.goto('/');
  await runtime.page.waitForSelector('[data-testid="empty-right"]');

  await runtime.snapshot('header', headerSpec);
  await runtime.snapshot('splitter', splitterSpec);
  await runtime.snapshot('empty-states', emptyStatesSpec);
});
