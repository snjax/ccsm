<script lang="ts">
  import { tick } from 'svelte';

  type Props = {
    html: string;
    query?: string;
    activeIndex?: number;
    matchCount?: number;
    onMatchesChange?: (count: number) => void;
    onPrev?: () => void;
    onNext?: () => void;
  };

  let {
    html,
    query = '',
    activeIndex = -1,
    matchCount = 0,
    onMatchesChange,
    onPrev,
    onNext
  }: Props = $props();

  let article: HTMLElement | undefined = $state();
  let content: HTMLDivElement | undefined = $state();
  let prevHtml = '';
  let newSinceScroll = $state(0);
  let lastScrollKey = '';

  const counterText = $derived(
    query && matchCount > 0 ? `${activeIndex + 1} / ${matchCount}` : '0 / 0'
  );

  $effect(() => {
    const source = html;
    const target = content;

    if (!target) {
      return;
    }

    const scrollContainer = getScrollContainer();
    const wasAtBottom = isAtBottom(scrollContainer);
    const isAppend = prevHtml.length > 0 && source.startsWith(prevHtml);

    if (isAppend) {
      const fragment = source.slice(prevHtml.length);

      if (fragment) {
        appendHtml(target, fragment);
        prevHtml = source;
        applySearch();
        updateActiveMatch(query, activeIndex, wasAtBottom);

        void tick().then(() => {
          if (wasAtBottom && scrollContainer) {
            scrollContainer.scrollTop = scrollContainer.scrollHeight;
          } else if (!wasAtBottom) {
            newSinceScroll += countSections(fragment);
          }
        });
      }

      return;
    }

    target.innerHTML = source;
    prevHtml = source;
    newSinceScroll = 0;
    lastScrollKey = '';
    applySearch();
    updateActiveMatch(query, activeIndex);
  });

  $effect(() => {
    const needle = query;
    const index = activeIndex;
    const target = content;

    if (!target) {
      return;
    }

    const timer = setTimeout(() => {
      applySearch();
      updateActiveMatch(needle, index);
    }, 120);

    return () => clearTimeout(timer);
  });

  $effect(() => {
    query;
    activeIndex;
    updateActiveMatch(query, activeIndex);
  });

  $effect(() => {
    article;
    const scrollContainer = getScrollContainer();

    if (!scrollContainer) {
      return;
    }

    scrollContainer.addEventListener('scroll', onScroll, { passive: true });

    return () => scrollContainer.removeEventListener('scroll', onScroll);
  });

  function updateActiveMatch(needle: string, index: number, shouldScroll = true) {
    const marks = article?.querySelectorAll('mark.search-hit') ?? [];

    for (const mark of marks) {
      mark.classList.remove('active');
    }

    if (!needle || index < 0 || index >= marks.length) {
      if (!needle) {
        lastScrollKey = '';
      }
      return;
    }

    const active = marks[index];
    active.classList.add('active');

    const scrollKey = `${needle}\u0000${index}\u0000${marks.length}`;
    if (shouldScroll && scrollKey !== lastScrollKey) {
      lastScrollKey = scrollKey;
      active.scrollIntoView({ block: 'center', behavior: 'smooth' });
    }
  }

  function applySearch() {
    const target = content;

    if (!target) {
      onMatchesChange?.(0);
      return;
    }

    clearMarks(target);

    const needle = query.trim();
    if (!needle) {
      onMatchesChange?.(0);
      return;
    }

    onMatchesChange?.(highlightElement(target, needle));
  }

  function highlightElement(root: HTMLElement, needle: string) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        const parent = node.parentElement;
        const tag = parent?.tagName.toLowerCase();

        if (tag === 'script' || tag === 'style' || tag === 'mark') {
          return NodeFilter.FILTER_REJECT;
        }

        return node.textContent ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
      }
    });

    const textNodes: Text[] = [];
    let node = walker.nextNode();

    while (node) {
      textNodes.push(node as Text);
      node = walker.nextNode();
    }

    let count = 0;
    const foldedNeedle = needle.toLowerCase();

    for (const textNode of textNodes) {
      const text = textNode.data;
      const foldedText = text.toLowerCase();
      const fragment = document.createDocumentFragment();
      let cursor = 0;
      let matchAt = foldedText.indexOf(foldedNeedle, cursor);

      if (matchAt === -1) {
        continue;
      }

      while (matchAt !== -1) {
        if (matchAt > cursor) {
          fragment.append(text.slice(cursor, matchAt));
        }

        const mark = document.createElement('mark');
        mark.className = 'search-hit';
        mark.textContent = text.slice(matchAt, matchAt + needle.length);
        fragment.append(mark);
        count += 1;

        cursor = matchAt + needle.length;
        matchAt = foldedText.indexOf(foldedNeedle, cursor);
      }

      if (cursor < text.length) {
        fragment.append(text.slice(cursor));
      }

      textNode.replaceWith(fragment);
    }

    return count;
  }

  function clearMarks(root: HTMLElement) {
    const marks = Array.from(root.querySelectorAll('mark.search-hit'));

    for (const mark of marks) {
      mark.replaceWith(document.createTextNode(mark.textContent ?? ''));
    }

    root.normalize();
  }

  function appendHtml(target: HTMLElement, fragmentHtml: string) {
    const template = document.createElement('template');
    template.innerHTML = fragmentHtml;
    target.append(template.content);
  }

  function countSections(source: string) {
    return source.match(/<section\b/gi)?.length ?? 1;
  }

  function getScrollContainer() {
    return article?.closest<HTMLElement>('.body') ?? null;
  }

  function isAtBottom(container: HTMLElement | null) {
    if (!container) {
      return true;
    }

    return container.scrollTop + container.clientHeight >= container.scrollHeight - 80;
  }

  function scrollToBottom() {
    const scrollContainer = getScrollContainer();
    scrollContainer?.scrollTo({ top: scrollContainer.scrollHeight, behavior: 'smooth' });
    newSinceScroll = 0;
  }

  function onScroll() {
    if (isAtBottom(getScrollContainer())) {
      newSinceScroll = 0;
    }
  }
</script>

<article class="markdown" data-testid="markdown-body" bind:this={article}>
  {#if query}
    <div class="hit-bar" data-testid="markdown-hit-bar">
      <button
        type="button"
        data-testid="markdown-hit-prev"
        aria-label="Previous match"
        disabled={matchCount === 0}
        onclick={onPrev}
      >
        ‹
      </button>
      <span class="counter" data-testid="markdown-hit-counter">{counterText}</span>
      <button
        type="button"
        data-testid="markdown-hit-next"
        aria-label="Next match"
        disabled={matchCount === 0}
        onclick={onNext}
      >
        ›
      </button>
      <span class="label">matches</span>
    </div>
  {/if}

  <div class="content" bind:this={content}></div>
  {#if newSinceScroll > 0}
    <button
      class="new-pill"
      type="button"
      data-testid="new-messages-pill"
      onclick={scrollToBottom}
    >
      ↓ {newSinceScroll} new
    </button>
  {/if}
</article>

<style>
  .markdown {
    width: min(100%, 72rem);
    min-width: 0;
    color: var(--text);
    font-size: 0.95rem;
    line-height: 1.6;
    margin: 0 auto;
  }

  .content {
    padding: var(--sp-5) var(--sp-6);
  }

  .new-pill {
    position: fixed;
    right: var(--sp-5);
    bottom: var(--sp-5);
    z-index: 5;
    border: 1px solid color-mix(in srgb, var(--accent) 42%, var(--border));
    border-radius: 999px;
    background: var(--accent);
    box-shadow: var(--shadow-sm);
    color: white;
    cursor: pointer;
    font: inherit;
    font-size: 0.78rem;
    font-weight: 750;
    line-height: 1;
    padding: 0.55rem 0.8rem;
  }

  .new-pill:hover {
    background: color-mix(in srgb, var(--accent) 88%, black);
  }

  .new-pill:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .markdown :global(*) {
    max-width: 100%;
  }

  .markdown :global(mark.search-hit) {
    border-radius: 2px;
    background: #fde68a;
    color: inherit;
    padding: 0 1px;
  }

  .markdown :global(mark.search-hit.active) {
    background: var(--accent);
    color: white;
  }

  .markdown :global(.msg) {
    border: 1px solid var(--border);
    border-left-width: 3px;
    background: var(--bg-elev);
    border-radius: var(--rad-md);
    margin: var(--sp-4) 0;
    padding: var(--sp-3) var(--sp-4);
  }

  .markdown :global(.msg-user) {
    border-left-color: #3b82f6;
    background: color-mix(in srgb, #3b82f6 4%, var(--bg-elev));
  }

  .markdown :global(.msg-assistant) {
    border-left-color: #a855f7;
    background: color-mix(in srgb, #a855f7 4%, var(--bg-elev));
  }

  .markdown :global(.msg-system) {
    border-left-color: var(--text-dim);
    background: var(--bg-elev);
    opacity: 0.92;
  }

  .markdown :global(.msg-tool-result) {
    border-left-color: #f59e0b;
    background: color-mix(in srgb, #f59e0b 5%, var(--bg-elev));
  }

  .markdown :global(.msg-command) {
    border-left-color: #0891b2;
    background: color-mix(in srgb, #0891b2 5%, var(--bg-elev));
  }

  .markdown :global(.msg-skill) {
    border-left-color: #10b981;
    background: color-mix(in srgb, #10b981 5%, var(--bg-elev));
  }

  .markdown :global(.msg-head) {
    display: flex;
    gap: var(--sp-2);
    align-items: baseline;
    margin-bottom: var(--sp-3);
    font-size: 0.72rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-dim);
  }

  .markdown :global(.msg-head .role) {
    color: var(--text);
  }

  .markdown :global(.msg-head time) {
    font-family: var(--font-mono);
    font-weight: 500;
    text-transform: none;
    letter-spacing: 0;
  }

  .markdown :global(.msg-head .dot) {
    opacity: 0.5;
  }

  .markdown :global(.msg-body > :first-child) {
    margin-top: 0;
  }

  .markdown :global(.msg-body > :last-child) {
    margin-bottom: 0;
  }

  .markdown :global(.cmd-name) {
    display: inline-block;
    border: 1px solid color-mix(in srgb, #0891b2 35%, var(--border));
    border-radius: var(--rad-sm);
    background: color-mix(in srgb, #0891b2 10%, var(--bg-elev));
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 0.96em;
    font-weight: 700;
    padding: 0.12rem 0.42rem;
  }

  .markdown :global(.cmd-args) {
    color: var(--text-dim);
    font-style: italic;
    margin-top: var(--sp-2);
  }

  .hit-bar {
    position: sticky;
    top: 0;
    z-index: 4;
    display: flex;
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg-elev) 95%, transparent);
    backdrop-filter: blur(4px);
    gap: var(--sp-2);
    align-items: center;
    padding: var(--sp-2) var(--sp-4);
    font-size: 0.85rem;
  }

  .hit-bar button {
    display: inline-grid;
    width: 28px;
    height: 28px;
    border: 1px solid var(--border);
    border-radius: var(--rad-sm);
    background: var(--bg);
    color: var(--text);
    cursor: pointer;
    font: inherit;
    font-size: 1.1rem;
    line-height: 1;
    place-items: center;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      color 120ms ease;
  }

  .hit-bar button:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .hit-bar button:focus-visible {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .hit-bar button:disabled {
    cursor: default;
    opacity: 0.45;
  }

  .hit-bar .counter {
    min-width: 60px;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    font-weight: 750;
    text-align: center;
  }

  .hit-bar .label {
    color: var(--text-dim);
    font-size: 0.76rem;
  }

  .markdown :global(h1) {
    font-size: 1.6rem;
    line-height: 1.2;
    margin: 0 0 var(--sp-4) 0;
  }

  .markdown :global(h2) {
    font-size: 1.2rem;
    line-height: 1.3;
    margin: var(--sp-5) 0 var(--sp-2) 0;
  }

  .markdown :global(h3) {
    font-size: 1rem;
    line-height: 1.35;
    margin: var(--sp-4) 0 var(--sp-2) 0;
  }

  .markdown :global(p),
  .markdown :global(ul),
  .markdown :global(ol) {
    margin: 0 0 var(--sp-3) 0;
  }

  .markdown :global(ul),
  .markdown :global(ol) {
    padding-left: var(--sp-6);
  }

  .markdown :global(a) {
    color: var(--accent);
  }

  .markdown :global(pre) {
    border: 1px solid var(--border);
    border-radius: var(--rad-md);
    background: var(--bg-elev);
    box-shadow: var(--shadow-sm);
    font-family: var(--font-mono);
    padding: var(--sp-4);
    overflow-x: auto;
  }

  .markdown :global(pre.hl) {
    border: 1px solid var(--border);
    border-radius: var(--rad-md);
    padding: var(--sp-3);
    overflow-x: auto;
    white-space: pre-wrap;
    word-break: break-word;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: 0.86em;
  }

  .markdown :global(code) {
    border-radius: var(--rad-sm);
    background: color-mix(in srgb, var(--bg-elev) 86%, var(--border));
    font-family: var(--font-mono);
    font-size: 0.85em;
    padding: 0.08rem 0.22rem;
  }

  .markdown :global(pre code) {
    background: transparent;
    padding: 0;
  }

  .markdown :global(details) {
    border: 1px solid var(--border);
    border-radius: var(--rad-sm);
    background: var(--bg-elev);
    margin: var(--sp-2) 0;
    padding: var(--sp-2) var(--sp-3);
  }

  .markdown :global(summary) {
    color: var(--text-dim);
    cursor: pointer;
    font-weight: 600;
  }

  .markdown :global(blockquote) {
    border-left: 3px solid var(--accent);
    color: var(--text-dim);
    margin: var(--sp-3) 0;
    padding: var(--sp-1) var(--sp-3);
  }

  .markdown :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: var(--sp-4) 0;
  }

  .markdown :global(th),
  .markdown :global(td) {
    border: 1px solid var(--border);
    padding: var(--sp-2);
    text-align: left;
    vertical-align: top;
  }

  @media (prefers-color-scheme: dark) {
    .markdown :global(mark.search-hit) {
      background: #92400e;
      color: #fde68a;
    }

    .markdown :global(mark.search-hit.active) {
      background: var(--accent);
      color: var(--bg);
    }

    .markdown :global(.msg-user) {
      background: color-mix(in srgb, #3b82f6 10%, var(--bg-elev));
    }

    .markdown :global(.msg-assistant) {
      background: color-mix(in srgb, #a855f7 10%, var(--bg-elev));
    }

    .markdown :global(.msg-tool-result) {
      background: color-mix(in srgb, #f59e0b 12%, var(--bg-elev));
    }

    .markdown :global(.msg-command) {
      background: color-mix(in srgb, #0891b2 12%, var(--bg-elev));
    }

    .markdown :global(.msg-skill) {
      background: color-mix(in srgb, #10b981 12%, var(--bg-elev));
    }

    .markdown :global(.cmd-name) {
      border-color: color-mix(in srgb, #0891b2 48%, var(--border));
      background: color-mix(in srgb, #0891b2 16%, var(--bg-elev));
    }
  }
</style>
