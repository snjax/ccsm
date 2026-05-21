<script lang="ts">
  import { onMount } from 'svelte';
  import type { SessionMeta } from '$lib/types';

  type Props = {
    session: SessionMeta;
    onResume: (skipPermissions: boolean) => void;
    busy: boolean;
  };

  let { session, onResume, busy }: Props = $props();
  let skipPermissions = $state(false);
  let disabled = $derived(!session.id || !session.cwd || busy);

  onMount(() => {
    skipPermissions = localStorage.getItem('ccsm.resume.skipPermissions') === 'true';
  });

  function onSkipPermissionsChange(event: Event) {
    skipPermissions = event.currentTarget instanceof HTMLInputElement && event.currentTarget.checked;
    localStorage.setItem('ccsm.resume.skipPermissions', String(skipPermissions));
  }
</script>

<div class="resume-control">
  <button
    class="resume"
    type="button"
    data-testid="resume-button"
    {disabled}
    onclick={() => onResume(skipPermissions)}
  >
    <svg aria-hidden="true" viewBox="0 0 24 24" focusable="false">
      <path d="M4 5h16v14H4z" />
      <path d="m7 9 3 3-3 3" />
      <path d="M12 15h5" />
    </svg>
    <span>{busy ? 'Starting...' : 'Resume in terminal'}</span>
  </button>

  <label class="skip" title="Pass --dangerously-skip-permissions to claude">
    <input
      type="checkbox"
      data-testid="resume-skip-permissions"
      checked={skipPermissions}
      onchange={onSkipPermissionsChange}
    />
    <span>Skip permissions</span>
  </label>
</div>

<style>
  .resume-control {
    display: grid;
    justify-items: end;
    gap: var(--sp-1);
  }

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

  .skip {
    display: inline-flex;
    color: var(--text-dim);
    cursor: pointer;
    align-items: center;
    gap: var(--sp-1);
    font-size: 0.74rem;
    line-height: 1.2;
    user-select: none;
    white-space: nowrap;
  }

  .skip input {
    width: 0.85rem;
    height: 0.85rem;
    margin: 0;
    accent-color: var(--accent);
  }

  .skip:hover {
    color: var(--text);
  }

  @media (max-width: 640px) {
    .resume-control {
      justify-items: start;
    }
  }
</style>
