<script lang="ts" module>
  import { writable } from 'svelte/store';

  type ToastKind = 'info' | 'error';
  type ToastMessage = {
    id: number;
    message: string;
    kind: ToastKind;
  };

  const messages = writable<ToastMessage[]>([]);
  let nextId = 1;

  function dismiss(id: number) {
    toastStore.update((items) => items.filter((item) => item.id !== id));
  }

  export const toastStore = Object.assign(messages, {
    show(message: string, kind: ToastKind = 'info', durationMs = 2200) {
      const id = nextId++;
      toastStore.update((items) => [...items, { id, message, kind }]);

      if (durationMs > 0) {
        window.setTimeout(() => dismiss(id), durationMs);
      }
    }
  });
</script>

<script lang="ts">
  let toasts = $state<ToastMessage[]>([]);

  const unsubscribe = toastStore.subscribe((items) => {
    toasts = items;
  });

  $effect(() => unsubscribe);
</script>

<div class="toast-region" aria-live="polite" aria-atomic="true">
  {#each toasts as toast (toast.id)}
    <div class:error={toast.kind === 'error'} class="toast" data-testid="toast">
      {toast.message}
    </div>
  {/each}
</div>

<style>
  .toast-region {
    position: fixed;
    right: var(--sp-4);
    bottom: var(--sp-4);
    z-index: 50;
    display: grid;
    max-width: min(24rem, calc(100vw - 2rem));
    gap: var(--sp-2);
    pointer-events: none;
  }

  .toast {
    border: 1px solid var(--border);
    border-radius: var(--rad-md);
    background: var(--bg-elev);
    box-shadow: var(--shadow-md);
    color: var(--text);
    font-size: 0.84rem;
    font-weight: 650;
    line-height: 1.35;
    padding: var(--sp-2) var(--sp-3);
  }

  .toast.error {
    border-color: color-mix(in srgb, #d73535 44%, var(--border));
    background: color-mix(in srgb, #ff5a5a 13%, var(--bg-elev));
    color: #d73535;
  }
</style>
