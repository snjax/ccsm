import { api } from './api';
import type { Project, SessionMatch, SessionMeta } from './types';

export function mergeProjectLists(current: Project[], incoming: Project[]) {
  const incomingByPath = new Map(incoming.map((project) => [project.path, project]));
  const currentByPath = new Set(current.map((project) => project.path));
  const next: Project[] = [];
  let changed = false;

  for (const project of incoming) {
    if (!currentByPath.has(project.path)) {
      next.push(project);
      changed = true;
    }
  }

  for (const project of current) {
    const incomingProject = incomingByPath.get(project.path);

    if (!incomingProject) {
      changed = true;
      continue;
    }

    const merged = mergeProject(project, incomingProject);
    next.push(merged);

    if (merged !== project) {
      changed = true;
    }
  }

  return changed ? next : current;
}

function mergeProject(current: Project, incoming: Project) {
  const mergedSessions = mergeSessions(current.sessions, incoming.sessions);

  if (current.cwd === incoming.cwd && mergedSessions === current.sessions) {
    return current;
  }

  return {
    ...incoming,
    sessions: mergedSessions
  };
}

function mergeSessions(current: SessionMeta[], incoming: SessionMeta[]) {
  const incomingByPath = new Map(incoming.map((session) => [session.file_path, session]));
  const currentByPath = new Set(current.map((session) => session.file_path));
  const next: SessionMeta[] = [];
  let changed = false;

  for (const session of incoming) {
    if (!currentByPath.has(session.file_path)) {
      next.push(session);
      changed = true;
    }
  }

  for (const session of current) {
    const incomingSession = incomingByPath.get(session.file_path);

    if (!incomingSession) {
      changed = true;
      continue;
    }

    const merged = sessionsEqual(session, incomingSession) ? session : incomingSession;
    next.push(merged);

    if (merged !== session) {
      changed = true;
    }
  }

  return changed ? next : current;
}

function sessionsEqual(left: SessionMeta, right: SessionMeta) {
  return (
    left.id === right.id &&
    left.file_path === right.file_path &&
    left.title === right.title &&
    left.cwd === right.cwd &&
    left.started_at === right.started_at &&
    left.updated_at === right.updated_at &&
    left.message_count === right.message_count
  );
}

class AppStore {
  projects: Project[] = $state([]);
  selectedSession: SessionMeta | null = $state(null);
  expandedProjects: Set<string> = $state(new Set());
  liveUpdatesActive = $state(false);
  sessionChangedToken = $state(0);
  changedSessionPath: string | null = $state(null);
  loadingProjects = $state(false);
  loadError: string | null = $state(null);
  searchQuery: string = $state('');
  searchResults: SessionMatch[] | null = $state(null);
  searchError: string | null = $state(null);
  searchBusy = $state(false);
  stepRequestToken = $state(0);
  stepDirection: 1 | -1 = $state(1);
  chatMatchCount = $state(0);
  chatMatchIndex = $state(0);
  #searchTimer: ReturnType<typeof setTimeout> | null = null;
  #searchRequest = 0;

  mergeProjects(incoming: Project[]) {
    const merged = mergeProjectLists(this.projects, incoming);
    this.projects = merged;

    if (!this.selectedSession) {
      return;
    }

    const selected = findSession(merged, this.selectedSession.file_path);
    if (selected && selected !== this.selectedSession) {
      this.selectedSession = selected;
    }
  }

  notifySessionChanged(filePath: string) {
    this.changedSessionPath = filePath;
    this.sessionChangedToken += 1;
  }

  toggleProject(path: string) {
    const next = new Set(this.expandedProjects);

    if (next.has(path)) {
      next.delete(path);
    } else {
      next.add(path);
    }

    this.expandedProjects = next;
  }

  expandAll() {
    this.expandedProjects = new Set(this.projects.map((project) => project.path));
  }

  collapseAll() {
    this.expandedProjects = new Set();
  }

  scheduleSearch(query: string, delayMs = 200) {
    this.searchQuery = query;

    if (this.#searchTimer) {
      clearTimeout(this.#searchTimer);
    }

    this.#searchTimer = setTimeout(() => {
      this.#searchTimer = null;
      void this.runSearch(query);
    }, delayMs);
  }

  clearSearch() {
    if (this.#searchTimer) {
      clearTimeout(this.#searchTimer);
      this.#searchTimer = null;
    }

    this.searchQuery = '';
    this.searchResults = null;
    this.searchError = null;
    this.searchBusy = false;
    this.#searchRequest += 1;
  }

  requestStep(dir: 1 | -1) {
    this.stepDirection = dir;
    this.stepRequestToken += 1;
  }

  setChatMatches(count: number) {
    this.chatMatchCount = count;

    if (count === 0 || this.chatMatchIndex >= count) {
      this.chatMatchIndex = 0;
    }
  }

  chatPrev() {
    if (this.chatMatchCount > 0) {
      this.chatMatchIndex =
        (this.chatMatchIndex - 1 + this.chatMatchCount) % this.chatMatchCount;
    }
  }

  chatNext() {
    if (this.chatMatchCount > 0) {
      this.chatMatchIndex = (this.chatMatchIndex + 1) % this.chatMatchCount;
    }
  }

  async runSearch(query: string) {
    const trimmed = query.trim();
    const request = ++this.#searchRequest;

    this.searchQuery = query;
    this.searchError = null;

    if (!trimmed) {
      this.searchResults = null;
      this.searchBusy = false;
      return;
    }

    this.searchBusy = true;

    try {
      const results = await api.search(trimmed);

      if (request !== this.#searchRequest) {
        return;
      }

      this.searchResults = results;

      const expanded = new Set(this.expandedProjects);
      for (const result of results) {
        expanded.add(result.project_path);
      }
      this.expandedProjects = expanded;
    } catch (error) {
      if (request !== this.#searchRequest) {
        return;
      }

      this.searchResults = [];
      this.searchError = String(error);
    } finally {
      if (request === this.#searchRequest) {
        this.searchBusy = false;
      }
    }
  }
}

function findSession(projects: Project[], filePath: string) {
  for (const project of projects) {
    const session = project.sessions.find((item) => item.file_path === filePath);

    if (session) {
      return session;
    }
  }

  return null;
}

export const appStore = new AppStore();
