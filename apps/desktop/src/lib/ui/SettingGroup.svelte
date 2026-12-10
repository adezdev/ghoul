<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    id,
    children,
  }: {
    title?: string;
    id?: string;
    children: Snippet;
  } = $props();

  const headingId = `group-${Math.random().toString(36).slice(2, 9)}`;
</script>

<section class="group" id={id} aria-labelledby={title ? headingId : undefined}>
  {#if title}
    <h2 id={headingId} class="heading">{title}</h2>
  {/if}
  <div class="rows">
    {@render children()}
  </div>
</section>

<style>
  .group {
    display: block;
    margin: 0;
    padding: 0;
  }

  .heading {
    margin: 0 0 var(--space-2);
    color: var(--text-primary);
    font-size: var(--text-body-size);
    font-weight: 600;
    line-height: var(--text-body-line);
  }

  .rows {
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
  }

  .rows > :global(.row + .row) {
    border-top: 1px solid var(--stroke-divider);
  }

  .rows > :global(.row:first-child) {
    border-top-left-radius: calc(var(--radius-window) - 1px);
    border-top-right-radius: calc(var(--radius-window) - 1px);
  }

  .rows > :global(.row:last-child) {
    border-bottom-left-radius: calc(var(--radius-window) - 1px);
    border-bottom-right-radius: calc(var(--radius-window) - 1px);
  }

  @media (forced-colors: active) {
    .rows {
      border-color: ButtonText;
      background: Canvas;
    }
  }
</style>
