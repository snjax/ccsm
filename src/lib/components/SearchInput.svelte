<script lang="ts">
  type Props = {
    value: string;
    onInput: (value: string) => void;
    onClear: () => void;
    onAdvance?: (dir: 1 | -1) => void;
    onPrev?: () => void;
    onNext?: () => void;
    resultCount?: number | null;
    chatMatchCount?: number | null;
    chatMatchIndex?: number | null;
  };

  let {
    value,
    onInput,
    onClear,
    onAdvance,
    onPrev,
    onNext,
    resultCount = null,
    chatMatchCount = null,
    chatMatchIndex = null
  }: Props = $props();

  const showMatchNav = $derived(
    Boolean(value) && chatMatchCount !== null && chatMatchIndex !== null
  );
  const matchCounter = $derived(
    chatMatchCount !== null && chatMatchCount > 0 && chatMatchIndex !== null
      ? `${chatMatchIndex + 1} / ${chatMatchCount}`
      : '0 / 0'
  );

  function handleInput(event: Event) {
    const target = event.target instanceof HTMLInputElement ? event.target : null;
    onInput(target?.value ?? '');
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter' && value) {
      event.preventDefault();
      onAdvance?.(event.shiftKey ? -1 : 1);
      return;
    }

    if (event.key === 'Escape' && value) {
      event.preventDefault();
      onClear();
    }
  }
</script>

<label class:match-nav={showMatchNav} class="search-box" aria-label="Search sessions">
  <svg class="icon" viewBox="0 0 20 20" aria-hidden="true">
    <path
      d="M8.5 3a5.5 5.5 0 0 1 4.38 8.83l3.15 3.15a.75.75 0 0 1-1.06 1.06l-3.15-3.15A5.5 5.5 0 1 1 8.5 3Zm0 1.5a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z"
      fill="currentColor"
    />
  </svg>

  <input
    {value}
    type="search"
    data-testid="search-input"
    placeholder="Search projects, paths, content…"
    oninput={handleInput}
    onkeydown={handleKeydown}
  />

  {#if resultCount !== null && !showMatchNav}
    <span class="badge" data-testid="search-result-count" aria-label={`${resultCount} results`}>
      {resultCount} results
    </span>
  {/if}

  {#if showMatchNav}
    <button
      class="nav-button"
      type="button"
      data-testid="search-nav-prev"
      aria-label="Previous match"
      disabled={chatMatchCount === 0}
      onclick={onPrev}
    >
      ‹
    </button>
    <span class="match-counter" data-testid="search-nav-counter" aria-label={matchCounter}>
      {matchCounter}
    </span>
    <button
      class="nav-button"
      type="button"
      data-testid="search-nav-next"
      aria-label="Next match"
      disabled={chatMatchCount === 0}
      onclick={onNext}
    >
      ›
    </button>
  {/if}

  {#if value}
    <button
      class="clear"
      type="button"
      data-testid="search-clear"
      aria-label="Clear search"
      onclick={onClear}
    >
      ×
    </button>
  {/if}
</label>

<style>
  .search-box {
    display: grid;
    width: clamp(240px, 28vw, 360px);
    min-width: 0;
    border: 1px solid var(--border);
    border-radius: var(--rad-sm);
    background: var(--bg);
    grid-template-columns: 18px minmax(0, 1fr) auto auto;
    gap: var(--sp-2);
    align-items: center;
    padding: 0 var(--sp-2);
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      box-shadow 120ms ease;
  }

  .search-box.match-nav {
    width: clamp(320px, 38vw, 480px);
    grid-template-columns: 18px minmax(0, 1fr) auto auto auto auto;
    gap: var(--sp-1);
  }

  .search-box:focus-within {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .icon {
    width: 18px;
    height: 18px;
    color: var(--text-dim);
  }

  input {
    width: 100%;
    min-width: 0;
    height: 34px;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    outline: none;
  }

  input::placeholder {
    color: var(--text-dim);
  }

  .badge {
    border: 1px solid var(--border);
    border-radius: 999px;
    color: var(--text-dim);
    font-size: 0.68rem;
    font-weight: 700;
    line-height: 1.4;
    padding: 0 var(--sp-2);
    white-space: nowrap;
  }

  .nav-button {
    display: inline-grid;
    width: 24px;
    height: 24px;
    border: 1px solid var(--border);
    border-radius: var(--rad-sm);
    background: transparent;
    color: var(--text);
    cursor: pointer;
    font: inherit;
    font-size: 1rem;
    line-height: 1;
    place-items: center;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      color 120ms ease;
  }

  .nav-button:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .nav-button:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .nav-button:disabled {
    cursor: default;
    opacity: 0.45;
  }

  .match-counter {
    min-width: 56px;
    color: var(--text-dim);
    font-family: var(--font-mono);
    font-size: 0.74rem;
    font-variant-numeric: tabular-nums;
    font-weight: 700;
    line-height: 1;
    text-align: center;
    white-space: nowrap;
  }

  .clear {
    display: inline-grid;
    width: 22px;
    height: 22px;
    border: 1px solid transparent;
    border-radius: var(--rad-sm);
    background: transparent;
    color: var(--text-dim);
    font-size: 1rem;
    line-height: 1;
    place-items: center;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      color 120ms ease;
  }

  .clear:hover {
    border-color: var(--border);
    background: var(--bg-elev);
    color: var(--text);
  }

  .clear:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  @media (max-width: 640px) {
    .search-box {
      width: 100%;
    }
  }
</style>
