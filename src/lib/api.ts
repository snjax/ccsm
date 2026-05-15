import type { Project, SessionMatch, SessionMeta } from './types';
import { renderMarkdown } from './markdown';

type MockShape = {
  projects?: Project[];
  searchResults?: SessionMatch[];
  markdown?: string;
  html?: string;
};

let mockHtml: string | null = null;

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
    __CCSM_MOCK__?: MockShape;
  }
}

const isTauri = () => typeof window !== 'undefined' && !!window.__TAURI_INTERNALS__;

async function invokeCmd<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }

  const mock = window.__CCSM_MOCK__;
  if (!mock) {
    throw new Error(`Tauri is not available and no __CCSM_MOCK__ data is set (cmd=${cmd})`);
  }

  switch (cmd) {
    case 'list_projects':
      return (mock.projects ?? []) as unknown as T;
    case 'get_session_meta':
      return mock.projects?.[0]?.sessions?.[0] as unknown as T;
    case 'get_session_markdown':
      return (mock.markdown ?? '# Empty session\n\nNo content.') as unknown as T;
    case 'get_session_html':
      if (mock.html) {
        return mock.html as unknown as T;
      }
      mockHtml ??= renderMarkdown(mock.markdown ?? '# Empty session\n\nNo content.');
      return mockHtml as unknown as T;
    case 'search':
      return (mock.searchResults ?? []) as unknown as T;
    case 'spawn_resume':
      return 0 as unknown as T;
    case 'parser_version':
      return '0.1.0-mock' as unknown as T;
    default:
      throw new Error(`Unknown command ${cmd}`);
  }
}

export const api = {
  listProjects: (refresh = false) => invokeCmd<Project[]>('list_projects', { refresh }),
  getSessionMeta: (filePath: string) => invokeCmd<SessionMeta>('get_session_meta', { filePath }),
  getSessionHtml: (filePath: string) => invokeCmd<string>('get_session_html', { filePath }),
  getSessionMarkdown: (filePath: string) => invokeCmd<string>('get_session_markdown', { filePath }),
  search: (query: string) => invokeCmd<SessionMatch[]>('search', { query }),
  spawnResume: (sessionId: string, cwd: string) => invokeCmd<number>('spawn_resume', { sessionId, cwd }),
  parserVersion: () => invokeCmd<string>('parser_version')
};
