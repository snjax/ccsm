<script lang="ts">
  import { highlight } from '$lib/highlight';
  import type { SessionMeta } from '$lib/types';

  type Props = {
    session: SessionMeta;
    selected: boolean;
    focused: boolean;
    snippet?: string | null;
    highlightNeedle?: string;
    onSelect: () => void;
  };

  let { session, selected, focused, snippet = null, highlightNeedle = '', onSelect }: Props = $props();

  const updatedLabel = $derived(relativeTime(session.updated_at));
  const titleParts = $derived(highlight(session.title, highlightNeedle.trim()));
  const snippetParts = $derived(snippet ? highlight(snippet, highlightNeedle.trim()) : []);

  function relativeTime(value: string | null) {
    if (!value) {
      return 'Unknown update time';
    }

    const date = new Date(value);

    if (Number.isNaN(date.getTime())) {
      return 'Unknown update time';
    }

    const diffMs = Date.now() - date.getTime();
    const minute = 60 * 1000;
    const hour = 60 * minute;
    const day = 24 * hour;

    if (diffMs < minute) {
      return 'Just now';
    }

    if (diffMs < hour) {
      return `${Math.max(1, Math.floor(diffMs / minute))}m ago`;
    }

    if (diffMs < day) {
      return `${Math.floor(diffMs / hour)}h ago`;
    }

    if (diffMs < 7 * day) {
      return `${Math.floor(diffMs / day)}d ago`;
    }

    return new Intl.DateTimeFormat(undefined, {
      month: 'short',
      day: 'numeric'
    }).format(date);
  }
</script>

<button
  class:selected
  class="session-row"
  data-tree-row
  data-testid="session-row"
  type="button"
  tabindex={focused ? 0 : -1}
  aria-current={selected ? 'page' : undefined}
  title={session.title}
  onclick={onSelect}
>
  <span class="title" data-testid="session-row-title">
    {#each titleParts as part}
      {#if part.marked}
        <mark>{part.text}</mark>
      {:else}
        {part.text}
      {/if}
    {/each}
  </span>
  {#if snippet}
    <span class="snippet" data-testid="session-row-snippet">
      {#each snippetParts as part}
        {#if part.marked}
          <mark>{part.text}</mark>
        {:else}
          {part.text}
        {/if}
      {/each}
    </span>
  {/if}
  <span class="meta" data-testid="session-row-meta">{updatedLabel}</span>
</button>

<style>
  .session-row {
    display: grid;
    width: 100%;
    min-height: 46px;
    border: 1px solid transparent;
    border-left: 3px solid transparent;
    border-radius: var(--rad-sm);
    background: transparent;
    color: inherit;
    gap: 0.15rem;
    padding: var(--sp-2) var(--sp-2) var(--sp-2) var(--sp-3);
    text-align: left;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      box-shadow 120ms ease;
  }

  .session-row:hover {
    border-color: color-mix(in srgb, var(--accent) 28%, var(--border));
    border-left-color: color-mix(in srgb, var(--accent) 72%, transparent);
    background: color-mix(in srgb, var(--accent) 8%, var(--bg-elev));
  }

  .session-row:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .session-row.selected {
    border-left-color: var(--accent);
    background: var(--accent-tint);
  }

  .session-row.selected:hover {
    background: color-mix(in srgb, var(--accent) 16%, var(--bg-elev));
  }

  .title {
    min-width: 0;
    color: var(--text);
    font-size: 0.84rem;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .snippet {
    min-width: 0;
    color: var(--text-dim);
    font-size: 0.74rem;
    font-style: italic;
    line-height: 1.3;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    min-width: 0;
    color: var(--text-dim);
    font-family: var(--font-mono);
    font-size: 0.72rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  mark {
    border-radius: 2px;
    background: color-mix(in srgb, var(--accent) 24%, transparent);
    color: inherit;
    padding: 0 1px;
  }
</style>
