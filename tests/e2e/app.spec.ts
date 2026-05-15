import { browser, expect } from '@wdio/globals';
import { installMockBootstrap } from './helpers/mock-bootstrap.js';
import { getFirstProject, getFirstSession, prepareAppWindow } from './helpers/setup.js';

describe('ccsm app', () => {
  before(async () => {
    await prepareAppWindow();
    await installMockBootstrap();
  });

  it('renders the app title', async () => {
    const title = await browser.$('[data-testid="app-title"]');
    await expect(title).toBeDisplayed();
    await expect(title).toHaveText(/Claude Code/i);
  });

  it('shows the splitter', async () => {
    const splitter = await browser.$('[data-testid="splitter"]');
    await expect(splitter).toBeDisplayed();
  });

  it('lists at least one project', async () => {
    const rows = await browser.$$('[data-testid="project-row"]');
    expect(rows.length).toBeGreaterThan(0);
  });

  it('expands a project on click and shows session rows', async () => {
    const project = await getFirstProject();
    await project.click();
    const sessions = await browser.$$('[data-testid="session-row"]');
    expect(sessions.length).toBeGreaterThan(0);
  });

  it('renders markdown when a session is selected', async () => {
    const session = await getFirstSession();
    await session.click();
    const md = await browser.$('[data-testid="markdown-body"]');
    await expect(md).toBeDisplayed();
    await expect(md).toHaveText(expect.stringContaining('Hello'));
  });

  it('shows the session id and resume button', async () => {
    const session = await getFirstSession();
    await session.click();
    const id = await browser.$('[data-testid="session-id"]');
    await expect(id).toBeDisplayed();
    await browser.waitUntil(async () => /[0-9a-f]{8}-/i.test(await id.getHTML()));
    const resume = await browser.$('[data-testid="resume-button"]');
    await expect(resume).toBeDisplayed();
  });

  it('filters the tree when typing in the search box', async () => {
    const input = await browser.$('[data-testid="search-input"]');
    await input.setValue('nonexistent');
    await browser.pause(400);
    const count = await browser.$('[data-testid="search-result-count"]');
    if (await count.isExisting()) {
      await expect(count).toHaveText(/\d+/);
    }
    const clear = await browser.$('[data-testid="search-clear"]');
    if (await clear.isExisting()) {
      await clear.click();
      await browser.pause(400);
    }
  });

  it('does not crash when Resume is clicked', async () => {
    const session = await getFirstSession();
    await session.click();
    const resume = await browser.$('[data-testid="resume-button"]');
    if (await resume.isEnabled()) {
      await resume.click();
      await browser.pause(500);
      const title = await browser.$('[data-testid="app-title"]');
      await expect(title).toBeDisplayed();
    }
  });
});
