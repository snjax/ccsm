import { browser } from '@wdio/globals';

export async function prepareAppWindow() {
  await browser.waitUntil(
    async () => {
      const handles = await browser.getWindowHandles();
      return handles.length > 0;
    },
    { timeout: 10000, timeoutMsg: 'Tauri app window was not created' },
  );

  const handles = await browser.getWindowHandles();
  await browser.switchToWindow(handles[handles.length - 1]);
  try {
    await browser.$('[data-testid="app-title"]').waitForDisplayed({ timeout: 15000 });
  } catch (error) {
    const source = await browser.getPageSource().catch(() => '<unavailable>');
    const title = await browser.getTitle().catch(() => '<unavailable>');
    throw new Error(
      `App shell did not render. title=${title}; source=${source.slice(0, 500)}`,
      { cause: error },
    );
  }
}

export async function getFirstProject() {
  const project = await browser.$('[data-testid="project-row"]');
  await project.waitForDisplayed();
  return project;
}

export async function getFirstSession() {
  let session = await browser.$('[data-testid="session-row"]');
  if (!(await session.isExisting())) {
    const project = await getFirstProject();
    await project.click();
    session = await browser.$('[data-testid="session-row"]');
  }
  await session.waitForDisplayed();
  return session;
}
