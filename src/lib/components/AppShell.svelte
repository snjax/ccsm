<script lang="ts">
  import type { Snippet } from 'svelte';
  import Splitter from './Splitter.svelte';

  type Props = {
    left: Snippet;
    right: Snippet;
    header?: Snippet;
  };

  let { left, right, header }: Props = $props();
  let leftPct = $state(0.3);
  let leftFr = $derived(leftPct / Math.max(0.05, 1 - leftPct));
</script>

<div class="shell" data-testid="app-shell">
  {#if header}
    <header class="header" data-testid="app-header">
      {@render header()}
    </header>
  {/if}

  <div class="workspace" style:grid-template-columns={`${leftFr}fr 4px 1fr`}>
    <aside class="sidebar" aria-label="Sessions" data-testid="sidebar">
      {@render left()}
    </aside>

    <Splitter storageKey="ccsm.sidebar.width" onChange={(position) => (leftPct = position)} />

    <main class="main" data-testid="main">
      {@render right()}
    </main>
  </div>
</div>

<style>
  .shell {
    display: flex;
    height: 100vh;
    height: 100dvh;
    background: var(--bg);
    color: var(--text);
    flex-direction: column;
  }

  .header {
    display: flex;
    min-height: 42px;
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg-elev) 92%, transparent);
    box-shadow: var(--shadow-sm);
    align-items: center;
    z-index: 5;
  }

  .workspace {
    display: grid;
    min-height: 0;
    flex: 1;
    overflow: hidden;
  }

  .sidebar {
    min-height: 0;
    min-width: 0;
    border-right: 1px solid transparent;
    background: var(--bg-elev);
    overflow-x: hidden;
    overflow-y: auto;
  }

  .main {
    min-height: 0;
    min-width: 0;
    background: var(--bg);
    overflow: hidden;
  }
</style>
