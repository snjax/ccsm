import { api } from './api';
import type { Project, SessionMatch, SessionMeta } from './types';

export function mergeProjectLists(current: Project[], incoming: Project[]): Project[] {
  const currentByPath = mapFirstBy(current, (project) => project.path);
  const seen = new Set<string>();
  const next: Project[] = [];

  for (const project of incoming) {
    if (seen.has(project.path)) {
      continue;
    }

    seen.add(project.path);
    const currentProject = currentByPath.get(project.path);
    next.push(currentProject ? mergeProject(currentProject, project) : cloneProject(project));
  }

  return sameReferenceList(current, next) ? current : next;
}

function mergeProject(current: Project, incoming: Project): Project {
  const mergedSessions = mergeSessions(current.sessions, incoming.sessions);

  if (
    current.path === incoming.path &&
    current.encoded_name === incoming.encoded_name &&
    current.cwd === incoming.cwd &&
    mergedSessions === current.sessions
  ) {
    return current;
  }

  return {
    ...incoming,
    sessions: mergedSessions
  };
}

function cloneProject(project: Project): Project {
  return {
    ...project,
    sessions: dedupSessions(project.sessions)
  };
}

export function mergeSessions(current: SessionMeta[], incoming: SessionMeta[]): SessionMeta[] {
  const currentByPath = mapFirstBy(current, (session) => session.file_path);
  const seen = new Set<string>();
  const next: SessionMeta[] = [];

  for (const session of incoming) {
    if (seen.has(session.file_path)) {
      continue;
    }

    seen.add(session.file_path);
    const currentSession = currentByPath.get(session.file_path);
    next.push(currentSession && sessionsEqual(currentSession, session) ? currentSession : session);
  }

  return sameReferenceList(current, next) ? current : next;
}

export function dedupSessions(sessions: SessionMeta[]): SessionMeta[] {
  const seen = new Set<string>();
  const deduped: SessionMeta[] = [];

  for (const session of sessions) {
    if (seen.has(session.file_path)) {
      continue;
    }

    seen.add(session.file_path);
    deduped.push(session);
  }

  return sameReferenceList(sessions, deduped) ? sessions : deduped;
}

export function dedupProjects(projects: Project[]): Project[] {
  const seen = new Set<string>();
  const deduped: Project[] = [];

  for (const project of projects) {
    if (seen.has(project.path)) {
      continue;
    }

    seen.add(project.path);
    const sessions = dedupSessions(project.sessions);
    deduped.push(sessions === project.sessions ? project : { ...project, sessions });
  }

  return sameReferenceList(projects, deduped) ? projects : deduped;
}

function mapFirstBy<T>(items: T[], keyFor: (item: T) => string): Map<string, T> {
  const map = new Map<string, T>();

  for (const item of items) {
    const key = keyFor(item);
    if (!map.has(key)) {
      map.set(key, item);
    }
  }

  return map;
}

function sameReferenceList<T>(left: T[], right: T[]): boolean {
  return left.length === right.length && left.every((item, index) => item === right[index]);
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
