<script lang="ts">
  import { api } from '$lib/api';
  import { appStore } from '$lib/stores.svelte';
  import type { SessionMeta } from '$lib/types';
  import MarkdownView from './MarkdownView.svelte';
  import SessionHeader from './SessionHeader.svelte';
  import { toastStore } from './Toast.svelte';

  let { session }: { session: SessionMeta } = $props();

  let html = $state<string | null>(null);
  let loadError = $state<string | null>(null);
  let resumeBusy = $state(false);
  let retryToken = $state(0);
  let renderedSectionCount = $state(0);
  let lastStepToken = appStore.stepRequestToken;

  $effect(() => {
    const path = session.file_path;
    retryToken;
    html = null;
    renderedSectionCount = 0;
    loadError = null;

    api
      .getSessionRender(path)
      .then((rendered) => {
        if (session.file_path === path) {
          html = rendered.html;
          renderedSectionCount = rendered.section_count;
        }
      })
      .catch((error: unknown) => {
        if (session.file_path === path) {
          loadError = errorMessage(error);
        }
      });
  });

  $effect(() => {
    const token = appStore.sessionChangedToken;
    const changedPath = appStore.changedSessionPath;
    const path = session.file_path;

    if (token === 0 || changedPath !== path || html === null) {
      return;
    }

    const timer = setTimeout(() => {
      const fromSection = renderedSectionCount;

      api
        .getSessionRenderTail(path, fromSection)
        .then((rendered) => {
          if (session.file_path !== path) {
            return;
          }

          html = rendered.full ? rendered.html : (html ?? '') + rendered.html;
          renderedSectionCount = rendered.section_count;
        })
        .catch((error: unknown) => {
          if (session.file_path === path) {
            loadError = errorMessage(error);
          }
        });
    }, 250);

    return () => clearTimeout(timer);
  });

  $effect(() => {
    appStore.searchQuery;
    session.file_path;
    appStore.setChatMatches(0);
  });

  $effect(() => {
    const token = appStore.stepRequestToken;

    if (token === lastStepToken) {
      return;
    }

    lastStepToken = token;
    if (appStore.stepDirection === -1) {
      appStore.chatPrev();
    } else {
      appStore.chatNext();
    }
  });

  async function onResume(skipPermissions: boolean) {
    if (!session.id || !session.cwd) {
      return;
    }

    resumeBusy = true;

    try {
      await api.spawnResume(session.id, session.cwd, skipPermissions);
    } catch (error) {
      toastStore.show(`Resume failed: ${errorMessage(error)}`, 'error');
    } finally {
      resumeBusy = false;
    }
  }

  function retryLoad() {
    retryToken += 1;
  }

  function onMatchesChange(count: number) {
    appStore.setChatMatches(count);
  }

  function prev() {
    appStore.chatPrev();
  }

  function next() {
    appStore.chatNext();
  }

  function errorMessage(error: unknown) {
    return error instanceof Error ? error.message : String(error);
  }
</script>

<div class="view">
  <SessionHeader {session} busy={resumeBusy} {onResume} />

  <div class="body">
    {#if loadError}
      <div class="error-state">
        <div class="banner err" role="alert">Failed to load: {loadError}</div>
        <button class="retry" type="button" onclick={retryLoad}>Retry</button>
      </div>
    {:else if html === null}
      <div class="loading" aria-label="Loading session transcript">
        <div class="skel wide"></div>
        <div class="skel"></div>
        <div class="skel mid"></div>
        <div class="skel short"></div>
      </div>
    {:else}
      <MarkdownView
        {html}
        query={appStore.searchQuery}
        activeIndex={appStore.chatMatchIndex}
        matchCount={appStore.chatMatchCount}
        {onMatchesChange}
        onPrev={prev}
        onNext={next}
      />
    {/if}
  </div>
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .body {
    min-height: 0;
    flex: 1;
    overflow-x: hidden;
    overflow-y: auto;
  }

  .loading {
    display: grid;
    gap: var(--sp-2);
    padding: var(--sp-5);
  }

  .skel {
    height: 1rem;
    border-radius: var(--rad-sm);
    animation: shimmer 1.4s ease-in-out infinite;
    background: linear-gradient(
      90deg,
      var(--bg-elev) 0%,
      var(--border) 50%,
      var(--bg-elev) 100%
    );
    background-size: 200% 100%;
  }

  .skel.wide {
    height: 1.35rem;
  }

  .skel.mid {
    width: 76%;
  }

  .skel.short {
    width: 54%;
  }

  @keyframes shimmer {
    0% {
      background-position: 200% 0;
    }

    100% {
      background-position: -200% 0;
    }
  }

  .banner.err {
    border-bottom: 1px solid var(--border);
    background: #ff5a5a22;
    color: #d73535;
    padding: var(--sp-2) var(--sp-4);
  }

  .error-state {
    display: grid;
    justify-items: start;
    gap: var(--sp-3);
  }

  .error-state .banner {
    width: 100%;
    box-sizing: border-box;
  }

  .retry {
    min-height: 32px;
    border: 1px solid var(--border);
    border-radius: var(--rad-sm);
    background: var(--bg-elev);
    color: var(--text);
    cursor: pointer;
    font: inherit;
    font-size: 0.84rem;
    font-weight: 700;
    margin: 0 var(--sp-4);
    padding: 0 var(--sp-3);
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      box-shadow 120ms ease;
  }

  .retry:hover {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .retry:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
