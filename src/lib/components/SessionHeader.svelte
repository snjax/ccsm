<script lang="ts">
  import type { SessionMeta } from '$lib/types';
  import ResumeButton from './ResumeButton.svelte';
  import { toastStore } from './Toast.svelte';

  type Props = {
    session: SessionMeta;
    busy: boolean;
    onResume: () => void;
  };

  let { session, busy, onResume }: Props = $props();

  const sessionId = $derived(session.id ?? 'Unknown session');
  const startedLabel = $derived(formatDate(session.started_at));
  const updatedLabel = $derived(formatDate(session.updated_at));

  async function copySessionId() {
    if (!session.id || !navigator.clipboard) {
      return;
    }

    await navigator.clipboard.writeText(session.id);
    toastStore.show('Copied');
  }

  function formatDate(value: string | null) {
    if (!value) {
      return 'Unknown';
    }

    const date = new Date(value);

    if (Number.isNaN(date.getTime())) {
      return 'Unknown';
    }

    return new Intl.DateTimeFormat(undefined, {
      dateStyle: 'medium',
      timeStyle: 'short'
    }).format(date);
  }
</script>

<header class="session-header" data-testid="session-header">
  <div class="info">
    <div class="topline">
      <button
        class="session-id"
        type="button"
        data-testid="session-id"
        title="Copy session id"
        onclick={copySessionId}
      >
        {sessionId}
      </button>
    </div>

    <div class="cwd" title={session.cwd ?? 'No working directory'}>
      {session.cwd ?? 'No working directory'}
    </div>

    <div class="meta" data-testid="session-meta">
      <span>Started {startedLabel}</span>
      <span>Updated {updatedLabel}</span>
      <span class="badge">{session.message_count} messages</span>
    </div>
  </div>

  <div class="actions">
    <ResumeButton {session} {busy} {onResume} />
  </div>
</header>

<style>
  .session-header {
    position: sticky;
    top: 0;
    z-index: 4;
    display: grid;
    min-width: 0;
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg-elev) 96%, transparent);
    box-shadow: var(--shadow-sm);
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--sp-4);
    align-items: start;
    padding: var(--sp-4) var(--sp-5);
  }

  .info {
    display: grid;
    min-width: 0;
    gap: var(--sp-2);
  }

  .topline {
    display: flex;
    min-width: 0;
    align-items: center;
    gap: var(--sp-2);
  }

  .session-id {
    min-width: 0;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg);
    color: var(--text);
    cursor: copy;
    font-family: var(--font-mono);
    font-size: 0.78rem;
    font-weight: 700;
    overflow: hidden;
    padding: var(--sp-1) var(--sp-2);
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      color 120ms ease;
  }

  .session-id:hover {
    border-color: color-mix(in srgb, var(--accent) 40%, var(--border));
    background: var(--accent-tint);
    color: var(--accent);
  }

  .session-id:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .cwd {
    min-width: 0;
    color: var(--text-dim);
    font-size: 0.8rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    display: flex;
    min-width: 0;
    color: var(--text-dim);
    flex-wrap: wrap;
    gap: var(--sp-2);
    font-size: 0.74rem;
    align-items: center;
  }

  .badge {
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg);
    color: var(--text);
    font-weight: 700;
    line-height: 1.35;
    padding: 0 var(--sp-2);
  }

  .actions {
    display: flex;
    justify-content: end;
  }

  @media (max-width: 640px) {
    .session-header {
      grid-template-columns: minmax(0, 1fr);
    }

    .actions {
      justify-content: start;
    }
  }
</style>
