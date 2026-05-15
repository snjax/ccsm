<script lang="ts">
  import { onDestroy, onMount } from 'svelte';

  type Props = {
    position?: number;
    min?: number;
    max?: number;
    storageKey: string;
    onChange?: (position: number) => void;
  };

  let {
    position = 0.3,
    min = 240,
    max = 600,
    storageKey,
    onChange
  }: Props = $props();

  let handle: HTMLDivElement;
  let current = $state(0.3);
  let valueNow = $state(0);
  let valueMax = $state(0);
  let dragging = $state(false);
  let pendingClientX: number | null = null;
  let frame: number | null = null;
  let pointerId: number | null = null;

  function clampFraction(value: number) {
    if (!Number.isFinite(value)) {
      return 0.3;
    }

    return Math.min(1, Math.max(0, value));
  }

  function parentWidth() {
    return handle?.parentElement?.getBoundingClientRect().width ?? 0;
  }

  function minMaxForParent() {
    const width = parentWidth();
    const upper = Math.max(min, Math.min(max, width - 160));

    return {
      width,
      lower: Math.min(min, upper),
      upper
    };
  }

  function commitPosition(next: number, persist = true) {
    const { width, lower, upper } = minMaxForParent();
    const fallbackWidth = Math.max(1, width);
    const leftPx = Math.min(upper, Math.max(lower, next * fallbackWidth));
    current = leftPx / fallbackWidth;
    valueNow = Math.round(leftPx);
    valueMax = Math.round(upper);
    onChange?.(current);

    if (persist && typeof localStorage !== 'undefined') {
      localStorage.setItem(storageKey, String(current));
    }
  }

  function commitPixels(leftPx: number) {
    const { width, lower, upper } = minMaxForParent();

    if (width <= 0) {
      return;
    }

    commitPosition(Math.min(upper, Math.max(lower, leftPx)) / width);
  }

  function scheduleClientX(clientX: number) {
    pendingClientX = clientX;

    if (frame !== null) {
      return;
    }

    frame = requestAnimationFrame(() => {
      frame = null;

      if (pendingClientX === null) {
        return;
      }

      const rect = handle.parentElement?.getBoundingClientRect();
      const nextClientX = pendingClientX;
      pendingClientX = null;

      if (!rect) {
        return;
      }

      commitPixels(nextClientX - rect.left);
    });
  }

  function onPointerMove(event: PointerEvent) {
    if (!dragging) {
      return;
    }

    scheduleClientX(event.clientX);
  }

  function stopDragging() {
    if (!dragging) {
      return;
    }

    dragging = false;
    if (pointerId !== null && handle.hasPointerCapture(pointerId)) {
      handle.releasePointerCapture(pointerId);
    }
    pointerId = null;
    document.body.classList.remove('is-resizing-sidebar');
    window.removeEventListener('pointermove', onPointerMove);
    window.removeEventListener('pointerup', stopDragging);
    window.removeEventListener('pointercancel', stopDragging);
  }

  function onPointerDown(event: PointerEvent) {
    event.preventDefault();
    handle.focus();
    handle.setPointerCapture(event.pointerId);
    pointerId = event.pointerId;
    dragging = true;
    document.body.classList.add('is-resizing-sidebar');
    scheduleClientX(event.clientX);
    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', stopDragging);
    window.addEventListener('pointercancel', stopDragging);
  }

  function onKeydown(event: KeyboardEvent) {
    const { width } = minMaxForParent();

    if (width <= 0) {
      return;
    }

    if (event.key === 'ArrowLeft') {
      event.preventDefault();
      commitPixels(current * width - 16);
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      commitPixels(current * width + 16);
    } else if (event.key === 'Home') {
      event.preventDefault();
      commitPixels(min);
    } else if (event.key === 'End') {
      event.preventDefault();
      commitPixels(max);
    }
  }

  onMount(() => {
    const stored = localStorage.getItem(storageKey);
    const parsed = stored === null ? NaN : Number(stored);
    commitPosition(Number.isFinite(parsed) ? parsed : clampFraction(position), false);
  });

  onDestroy(() => {
    stopDragging();

    if (frame !== null) {
      cancelAnimationFrame(frame);
    }
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  bind:this={handle}
  class:dragging
  class="splitter"
  role="separator"
  data-testid="splitter"
  aria-orientation="vertical"
  aria-valuemin={min}
  aria-valuemax={valueMax}
  aria-valuenow={valueNow}
  aria-label="Resize sidebar"
  tabindex="0"
  onkeydown={onKeydown}
  onpointerdown={onPointerDown}
></div>

<style>
  :global(body.is-resizing-sidebar),
  :global(body.is-resizing-sidebar *) {
    cursor: col-resize !important;
    user-select: none;
  }

  .splitter {
    position: relative;
    width: 4px;
    height: 100%;
    cursor: col-resize;
    outline: none;
    touch-action: none;
    transition: background-color 120ms ease;
  }

  .splitter::before {
    position: absolute;
    inset: 0 -5px;
    content: "";
  }

  .splitter::after {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 50%;
    width: 1px;
    background: var(--border);
    content: "";
    transform: translateX(-50%);
    transition:
      background-color 120ms ease,
      width 120ms ease;
  }

  .splitter:hover::after,
  .splitter:focus-visible::after,
  .splitter.dragging::after {
    width: 3px;
    background: var(--accent);
  }

  .splitter:focus-visible {
    background: var(--accent-tint);
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }
</style>
