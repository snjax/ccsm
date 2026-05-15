<script lang="ts">
  import type { Project } from '$lib/types';

  type Props = {
    project: Project;
    expanded: boolean;
    focused: boolean;
    onToggle: () => void;
  };

  let { project, expanded, focused, onToggle }: Props = $props();

  const displayName = $derived(project.cwd ? humanPathName(project.cwd) : project.encoded_name);

  function humanPathName(path: string) {
    const normalized = path.replace(/\/+$/, '');
    const parts = normalized.split('/').filter(Boolean);

    return parts.at(-1) ?? path;
  }
</script>

<button
  class:expanded
  class="project-row"
  data-tree-row
  data-testid="project-row"
  type="button"
  tabindex={focused ? 0 : -1}
  aria-expanded={expanded}
  title={project.cwd ?? project.path}
  onclick={onToggle}
>
  <span class:expanded class="chevron" data-testid="project-chevron" aria-hidden="true">›</span>
  <span class="project-name" data-testid="project-name">{displayName}</span>
  <span class="count" data-testid="project-count" aria-label={`${project.sessions.length} sessions`}>
    {project.sessions.length}
  </span>
</button>

<style>
  .project-row {
    display: grid;
    width: 100%;
    min-height: 36px;
    border: 1px solid transparent;
    border-radius: var(--rad-sm);
    background: transparent;
    color: var(--text);
    grid-template-columns: 18px minmax(0, 1fr) auto;
    gap: var(--sp-2);
    align-items: center;
    padding: var(--sp-2) var(--sp-2);
    text-align: left;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      box-shadow 120ms ease;
  }

  .project-row:hover {
    background: color-mix(in srgb, var(--bg) 86%, var(--bg-elev));
  }

  .project-row.expanded {
    border-bottom-color: var(--border);
    border-bottom-left-radius: 0;
    border-bottom-right-radius: 0;
  }

  .project-row:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .chevron {
    display: inline-grid;
    width: 18px;
    height: 18px;
    color: var(--text-dim);
    font-size: 1.15rem;
    line-height: 1;
    place-items: center;
    transform: rotate(0deg);
  }

  .chevron.expanded {
    transform: rotate(90deg);
  }

  .project-name {
    min-width: 0;
    font-size: 0.86rem;
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count {
    min-width: 1.65rem;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg);
    color: var(--text-dim);
    font-size: 0.72rem;
    font-weight: 700;
    line-height: 1.35;
    padding: 0 var(--sp-2);
    text-align: center;
  }
</style>
