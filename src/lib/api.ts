import { invoke } from '@tauri-apps/api/core';
import type { Project, SessionMatch, SessionMeta } from './types';

export const api = {
  listProjects: (refresh = false) => invoke<Project[]>('list_projects', { refresh }),
  getSessionMeta: (filePath: string) => invoke<SessionMeta>('get_session_meta', { filePath }),
  getSessionMarkdown: (filePath: string) => invoke<string>('get_session_markdown', { filePath }),
  search: (query: string) => invoke<SessionMatch[]>('search', { query }),
  spawnResume: (sessionId: string, cwd: string) => invoke<number>('spawn_resume', { sessionId, cwd }),
  parserVersion: () => invoke<string>('parser_version')
};
