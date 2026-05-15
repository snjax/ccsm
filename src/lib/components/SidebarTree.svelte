<script lang="ts">
  import { tick } from 'svelte';
  import type { Project, SessionMatch, SessionMeta } from '$lib/types';
  import ProjectRow from './ProjectRow.svelte';
  import SessionRow from './SessionRow.svelte';

  type ProjectVisibleRow = {
    kind: 'project';
    project: Project;
  };

  type SessionVisibleRow = {
    kind: 'session';
    project: Project;
    session: SessionMeta;
    match: SessionMatch | null;
  };

  type VisibleRow = ProjectVisibleRow | SessionVisibleRow;

  type Props = {
    projects: Project[];
    expandedProjects: Set<string>;
    searchResults: SessionMatch[] | null;
    searchQuery?: string;
    selectedFilePath: string | null;
    onToggleProject: (path: string) => void;
    onSelectSession: (session: SessionMeta) => void;
  };

  let {
    projects,
    expandedProjects,
    searchResults,
    searchQuery = '',
    selectedFilePath,
    onToggleProject,
    onSelectSession
  }: Props = $props();

  let tree: HTMLDivElement;
  let focusedIndex = $state(0);
  const searchActive = $derived(searchResults !== null);
  const matchesByFilePath = $derived.by<Map<string, SessionMatch>>(() => {
    const matches = new Map<string, SessionMatch>();

    for (const result of searchResults ?? []) {
      matches.set(result.session.file_path, result);
    }

    return matches;
  });

  const visibleProjects = $derived.by<Project[]>(() => {
    if (!searchActive) {
      return projects;
    }

    return projects.filter((project) =>
      project.sessions.some((session) => matchesByFilePath.has(session.file_path))
    );
  });

  const visibleRows = $derived.by<VisibleRow[]>(() => {
    const rows: VisibleRow[] = [];

    for (const project of visibleProjects) {
      rows.push({ kind: 'project', project });

      if (searchActive || expandedProjects.has(project.path)) {
        for (const session of project.sessions) {
          const match = matchesByFilePath.get(session.file_path) ?? null;

          if (!searchActive || match) {
            rows.push({ kind: 'session', project, session, match });
          }
        }
      }
    }

    return rows;
  });

  $effect(() => {
    if (visibleRows.length === 0) {
      focusedIndex = 0;
      return;
    }

    if (focusedIndex > visibleRows.length - 1) {
      focusedIndex = visibleRows.length - 1;
    }
  });

  async function focusCurrentRow() {
    await tick();
    const row = tree?.querySelector<HTMLElement>('[data-tree-row][tabindex="0"]');
    row?.focus();
  }

  function setFocusedIndex(next: number) {
    if (visibleRows.length === 0) {
      focusedIndex = 0;
      return;
    }

    focusedIndex = Math.min(visibleRows.length - 1, Math.max(0, next));
    void focusCurrentRow();
  }

  function focusProject(path: string) {
    const index = visibleRows.findIndex((row) => row.kind === 'project' && row.project.path === path);

    if (index >= 0) {
      focusedIndex = index;
    }
  }

  function toggleProject(path: string) {
    onToggleProject(path);
    focusProject(path);
  }

  function activateRow(row: VisibleRow) {
    if (row.kind === 'project') {
      toggleProject(row.project.path);
    } else {
      onSelectSession(row.session);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    const row = visibleRows[focusedIndex];

    if (!row) {
      return;
    }

    if (event.key === 'ArrowDown') {
      event.preventDefault();
      setFocusedIndex(focusedIndex + 1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      setFocusedIndex(focusedIndex - 1);
    } else if (event.key === 'ArrowRight' && row.kind === 'project') {
      event.preventDefault();

      if (!expandedProjects.has(row.project.path)) {
        toggleProject(row.project.path);
      }
    } else if (event.key === 'ArrowLeft' && row.kind === 'project') {
      event.preventDefault();

      if (expandedProjects.has(row.project.path)) {
        toggleProject(row.project.path);
      }
    } else if (event.key === 'Enter') {
      event.preventDefault();
      activateRow(row);
    }
  }

  function onFocusIn(event: FocusEvent) {
    const target = event.target instanceof HTMLElement ? event.target : null;
    const row = target?.closest('[data-tree-row]');

    if (!row || !tree) {
      return;
    }

    const rows = Array.from(tree.querySelectorAll('[data-tree-row]'));
    const index = rows.indexOf(row);

    if (index >= 0) {
      focusedIndex = index;
    }
  }
</script>

<div
  class="tree"
  bind:this={tree}
  role="tree"
  data-testid="sidebar-tree"
  aria-label="Projects and sessions"
  tabindex="-1"
  onfocusin={onFocusIn}
  onkeydown={onKeydown}
>
  {#if searchActive && visibleProjects.length === 0}
    <div class="empty-search">No matching sessions</div>
  {/if}

  {#each visibleProjects as project (project.path)}
    {@const expanded = searchActive || expandedProjects.has(project.path)}
    {@const projectIndex = visibleRows.findIndex(
      (row) => row.kind === 'project' && row.project.path === project.path
    )}
    {@const projectSessions = searchActive
      ? project.sessions.filter((session) => matchesByFilePath.has(session.file_path))
      : project.sessions}

    <ProjectRow
      {project}
      {expanded}
      focused={projectIndex === focusedIndex}
      onToggle={() => toggleProject(project.path)}
    />

    {#if expanded}
      <div class="sessions" aria-label={`${project.encoded_name} sessions`}>
        {#if projectSessions.length === 0}
          <div class="empty-project">(no sessions)</div>
        {:else}
          {#each projectSessions as session (session.file_path)}
            {@const match = matchesByFilePath.get(session.file_path) ?? null}
            {@const sessionIndex = visibleRows.findIndex(
              (row) => row.kind === 'session' && row.session.file_path === session.file_path
            )}

            <SessionRow
              {session}
              selected={selectedFilePath === session.file_path}
              focused={sessionIndex === focusedIndex}
              snippet={match?.matched_field === 'content' ? match.snippet : null}
              highlightNeedle={searchQuery}
              onSelect={() => onSelectSession(session)}
            />
          {/each}
        {/if}
      </div>
    {/if}
  {/each}
</div>

<style>
  .tree {
    display: grid;
    gap: var(--sp-1);
    padding: var(--sp-3);
  }

  .sessions {
    display: grid;
    margin: 0 0 var(--sp-1) 1.15rem;
    gap: var(--sp-1);
  }

  .empty-project {
    min-height: 32px;
    color: var(--text-dim);
    font-size: 0.78rem;
    padding: var(--sp-2) var(--sp-3);
  }

  .empty-search {
    color: var(--text-dim);
    font-size: 0.82rem;
    line-height: 1.4;
    padding: var(--sp-3);
  }
</style>
