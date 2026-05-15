<script lang="ts">
  import { onMount } from 'svelte';
  import AppShell from '$lib/components/AppShell.svelte';
  import SearchInput from '$lib/components/SearchInput.svelte';
  import SidebarTree from '$lib/components/SidebarTree.svelte';
  import SessionView from '$lib/components/SessionView.svelte';
  import { api } from '$lib/api';
  import { appStore } from '$lib/stores.svelte';
  import type { SessionMeta } from '$lib/types';

  onMount(() => {
    void loadProjects(false);
  });

  async function loadProjects(refresh: boolean) {
    appStore.loadingProjects = true;
    appStore.loadError = null;

    try {
      appStore.projects = await api.listProjects(refresh);
    } catch (error) {
      appStore.loadError = String(error);
    } finally {
      appStore.loadingProjects = false;
    }
  }

  function selectSession(session: SessionMeta) {
    appStore.selectedSession = session;
  }

  const resultCount = $derived(appStore.searchResults?.length ?? null);
  const sessionTotal = $derived(
    appStore.projects.reduce((total, project) => total + project.sessions.length, 0)
  );
  const projectTotal = $derived(appStore.projects.length);
</script>

{#snippet header()}
  <div class="toolbar">
    <div class="brand" aria-label="Claude Code Session Manager">
      <div class="brand-row">
        <div class="title" data-testid="app-title">Claude Code Session Manager</div>
        <span class="version" data-testid="version-pill">v0.1</span>
      </div>
      <div class="subtitle" data-testid="project-count-label">
        {sessionTotal} sessions in {projectTotal} projects
      </div>
    </div>
    <SearchInput
      value={appStore.searchQuery}
      resultCount={resultCount}
      onInput={(value) => appStore.scheduleSearch(value)}
      onClear={() => appStore.clearSearch()}
    />
  </div>
{/snippet}

{#snippet left()}
  {#if appStore.loadingProjects}
    <div class="state-msg" data-testid="loading-projects">Scanning ~/.claude/projects/…</div>
  {:else if appStore.loadError}
    <div class="state-msg error" data-testid="error-projects">
      <p>{appStore.loadError}</p>
      <button type="button" onclick={() => loadProjects(true)}>Retry</button>
    </div>
  {:else if appStore.projects.length === 0}
    <div class="state-msg">
      No Claude Code sessions found. Make sure Claude Code is installed and you've run at least one
      session.
    </div>
  {:else}
    <SidebarTree
      projects={appStore.projects}
      expandedProjects={appStore.expandedProjects}
      searchResults={appStore.searchResults}
      searchQuery={appStore.searchQuery}
      selectedFilePath={appStore.selectedSession?.file_path ?? null}
      onToggleProject={(path) => appStore.toggleProject(path)}
      onSelectSession={selectSession}
    />
  {/if}
{/snippet}

{#snippet right()}
  {#if !appStore.selectedSession}
    <div class="empty" data-testid="empty-right">
      <svg viewBox="0 0 64 64" aria-hidden="true">
        <path d="M14 13h36a4 4 0 0 1 4 4v30a4 4 0 0 1-4 4H14a4 4 0 0 1-4-4V17a4 4 0 0 1 4-4Z" />
        <path d="M19 22h18M19 31h26M19 40h14" />
      </svg>
      <div>
        <p>Select a session</p>
        <span>Browse projects on the left or use search.</span>
      </div>
    </div>
  {:else}
    <SessionView session={appStore.selectedSession} />
  {/if}
{/snippet}

<AppShell {header} {left} {right} />

<style>
  .toolbar {
    display: flex;
    width: 100%;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-4);
    padding: 0 var(--sp-5);
  }

  .brand {
    display: grid;
    min-width: 0;
    gap: var(--sp-0);
  }

  .brand-row {
    display: flex;
    min-width: 0;
    align-items: center;
    gap: var(--sp-2);
  }

  .title {
    color: var(--text);
    font-size: 0.98rem;
    font-weight: 800;
    white-space: nowrap;
  }

  .version {
    border: 1px solid color-mix(in srgb, var(--accent) 20%, var(--border));
    border-radius: 999px;
    background: var(--accent-tint);
    color: var(--accent);
    font-size: 0.68rem;
    font-weight: 800;
    line-height: 1.25;
    padding: var(--sp-0) var(--sp-2);
  }

  .subtitle {
    color: var(--text-dim);
    font-size: 0.72rem;
    line-height: 1.2;
  }

  .state-msg {
    display: grid;
    min-height: 100%;
    color: var(--text-dim);
    line-height: 1.5;
    padding: var(--sp-4);
    align-content: start;
    gap: var(--sp-3);
  }

  .state-msg.error {
    color: #b42318;
  }

  .state-msg p {
    margin: 0;
  }

  .state-msg button {
    width: max-content;
    min-height: 32px;
    border: 1px solid var(--border);
    border-radius: var(--rad-sm);
    background: var(--bg-elev);
    box-shadow: var(--shadow-sm);
    color: var(--text);
    cursor: pointer;
    font: inherit;
    font-size: 0.84rem;
    font-weight: 700;
    padding: 0 var(--sp-3);
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      box-shadow 120ms ease;
  }

  .state-msg button:hover {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .state-msg button:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .empty {
    display: grid;
    min-height: 100%;
    color: var(--text-dim);
    padding: var(--sp-8);
    place-items: center;
    text-align: center;
    align-content: center;
    gap: var(--sp-3);
  }

  .empty svg {
    width: 4rem;
    color: var(--accent);
    fill: var(--accent-tint);
    stroke: currentColor;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-width: 2;
  }

  .empty p {
    color: var(--text);
    font-size: 1rem;
    font-weight: 750;
    margin: 0 0 var(--sp-1);
  }

  .empty span {
    font-size: 0.86rem;
  }

  @media (max-width: 640px) {
    .toolbar {
      align-items: stretch;
      flex-direction: column;
      gap: var(--sp-2);
      padding: var(--sp-3);
    }

    .title {
      white-space: normal;
    }
  }
</style>
