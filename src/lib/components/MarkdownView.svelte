<script lang="ts">
  import { renderMarkdown } from '$lib/markdown';

  let { markdown }: { markdown: string } = $props();
  let html = $derived(renderMarkdown(markdown));
</script>

<article class="markdown" data-testid="markdown-body">{@html html}</article>

<style>
  .markdown {
    width: min(100%, 72rem);
    min-width: 0;
    color: var(--text);
    font-size: 0.95rem;
    line-height: 1.6;
    margin: 0 auto;
    padding: var(--sp-5) var(--sp-6);
  }

  .markdown :global(*) {
    max-width: 100%;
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
</style>
