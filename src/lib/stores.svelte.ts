import { api } from './api';
import type { Project, SessionMatch, SessionMeta } from './types';

class AppStore {
  projects: Project[] = $state([]);
  selectedSession: SessionMeta | null = $state(null);
  expandedProjects: Set<string> = $state(new Set());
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

export const appStore = new AppStore();
