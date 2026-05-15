import { defineScenario } from '@uilint/cli';
import { headerSpec } from '../specs/header.spec.ts';
import { sidebarTreeSpec } from '../specs/sidebar-tree.spec.ts';
import { splitterSpec } from '../specs/splitter.spec.ts';
import { populatedMock } from '../fixtures/mock-data.ts';

export default defineScenario('populated', async (runtime) => {
  await runtime.page.addInitScript((mock) => {
    localStorage.clear();
    window.__CCSM_MOCK__ = mock;
  }, populatedMock);

  await runtime.goto('/');
  await runtime.page.waitForSelector('[data-testid="project-row"]');
  await runtime.page.getByTestId('project-row').first().click();
  await runtime.page.waitForSelector('[data-testid="session-row"]');

  await runtime.snapshot('header', headerSpec);
  await runtime.snapshot('splitter', splitterSpec);
  await runtime.snapshot('sidebar-tree', sidebarTreeSpec);
});
