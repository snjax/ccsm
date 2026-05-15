import { defineScenario } from '@uilint/cli';
import { headerSpec } from '../specs/header.spec.ts';
import { searchFilterSpec } from '../specs/search-filter.spec.ts';
import { sidebarTreeSpec } from '../specs/sidebar-tree.spec.ts';
import { searchResultsMock } from '../fixtures/mock-data.ts';

export default defineScenario('search-active', async (runtime) => {
  await runtime.page.addInitScript((mock) => {
    localStorage.clear();
    window.__CCSM_MOCK__ = mock;
  }, searchResultsMock);

  await runtime.goto('/');
  await runtime.page.waitForSelector('[data-testid="project-row"]');
  await runtime.page.getByTestId('search-input').fill('overflow');
  await runtime.page.waitForSelector('[data-testid="search-clear"]');
  await runtime.page.waitForSelector('[data-testid="session-row-snippet"]');

  await runtime.snapshot('header', headerSpec);
  await runtime.snapshot('sidebar-tree', sidebarTreeSpec);
  await runtime.snapshot('search-filter', searchFilterSpec);
});
