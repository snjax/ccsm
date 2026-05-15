import { browser } from '@wdio/globals';

export async function installMockBootstrap(): Promise<void> {
  await browser.execute(`
    window.__CCSM_MOCK__ = {
      projects: [
        {
          path: '/tmp/ccsm-test/-tmp-project-a',
          encoded_name: '-tmp-project-a',
          cwd: '/tmp/project-a',
          sessions: [{
            id: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
            file_path: '/tmp/ccsm-test/-tmp-project-a/session-1.jsonl',
            title: 'First session',
            cwd: '/tmp/project-a',
            started_at: '2026-05-01T10:00:00Z',
            updated_at: '2026-05-01T11:00:00Z',
            message_count: 4,
          }],
        },
      ],
      markdown: '# Hello\\n\\n## User\\n\\nHello world.\\n\\n## Assistant\\n\\nHi.',
    };
  `);
}
