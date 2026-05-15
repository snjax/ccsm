<script lang="ts">
  import type { SessionMeta } from '$lib/types';

  type Props = {
    session: SessionMeta;
    onResume: () => void;
    busy: boolean;
  };

  let { session, onResume, busy }: Props = $props();
  let disabled = $derived(!session.id || !session.cwd || busy);
</script>

<button class="resume" type="button" data-testid="resume-button" {disabled} onclick={onResume}>
  <svg aria-hidden="true" viewBox="0 0 24 24" focusable="false">
    <path d="M4 5h16v14H4z" />
    <path d="m7 9 3 3-3 3" />
    <path d="M12 15h5" />
  </svg>
  <span>{busy ? 'Starting...' : 'Resume in terminal'}</span>
</button>

<style>
  .resume {
    display: inline-flex;
    min-height: 36px;
    border: 1px solid color-mix(in srgb, var(--accent) 78%, var(--border));
    border-radius: var(--rad-sm);
    background: var(--accent);
    color: var(--bg-elev);
    cursor: pointer;
    box-shadow: var(--shadow-sm);
    align-items: center;
    justify-content: center;
    gap: var(--sp-2);
    padding: 0 var(--sp-3);
    font: inherit;
    font-size: 0.84rem;
    font-weight: 700;
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      box-shadow 120ms ease,
      transform 120ms ease;
  }

  .resume:hover:not(:disabled) {
    background: var(--accent-hover);
    box-shadow: 0 0 0 4px var(--accent-tint), var(--shadow-md);
    transform: translateY(-1px);
  }

  .resume:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .resume:disabled {
    border-color: var(--border);
    background: color-mix(in srgb, var(--bg-elev) 72%, var(--border));
    color: var(--text-dim);
    cursor: not-allowed;
    box-shadow: none;
    opacity: 0.78;
  }

  svg {
    width: 1rem;
    height: 1rem;
    flex: 0 0 auto;
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-width: 2;
  }
</style>
