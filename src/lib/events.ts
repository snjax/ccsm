import type { Project } from './types';

type Handlers = {
  onProjectsChanged: (projects: Project[]) => void;
  onSessionChanged: (filePath: string) => void;
};

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export async function subscribeLiveUpdates(handlers: Handlers): Promise<() => void> {
  if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) {
    return () => {};
  }

  const { listen } = await import('@tauri-apps/api/event');
  const unlistenProjects = await listen<Project[]>('ccsm://projects-changed', (event) => {
    handlers.onProjectsChanged(event.payload);
  });
  const unlistenSession = await listen<{ file_path: string }>('ccsm://session-changed', (event) => {
    handlers.onSessionChanged(event.payload.file_path);
  });

  return () => {
    unlistenProjects();
    unlistenSession();
  };
}
