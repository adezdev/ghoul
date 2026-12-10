<script lang="ts">
  import type { Snippet } from "svelte";

  import type { Action } from "../actions";
  import CommandBar from "./CommandBar.svelte";

  let {
    title,
    actions = [],
    animate = false,
    fill = false,
    children,
  }: {
    title: string;
    actions?: Action[];
    animate?: boolean;
    fill?: boolean;
    children: Snippet;
  } = $props();
</script>

<section class="page" class:page-animate={animate}>
  <header class="head">
    <div class="head-inner">
      <h1>{title}</h1>
      {#if actions.length > 0}
        <CommandBar {actions} />
      {/if}
    </div>
  </header>
  <div class="body" class:fill>
    <div class="body-inner" class:fill>
      {@render children()}
    </div>
  </div>
</section>

<style>
  .page {
    display: flex;
    height: 100%;
    min-height: 0;
    flex-direction: column;
  }

  .page.page-animate {
    animation: page-in var(--motion-fast) var(--ease-standard);
  }

  .head {
    flex: none;
    padding: 0 var(--content-pad);
  }

  .head-inner {
    display: flex;
    max-width: var(--content-max);
    height: 56px;
    margin: 0 auto;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }

  h1 {
    margin: 0;
    color: var(--text-primary);
    font-size: var(--text-subtitle-size);
    font-weight: 600;
    line-height: var(--text-subtitle-line);
  }

  .body {
    min-height: 0;
    flex: 1;
    padding: 0 var(--content-pad) var(--space-8);
    overflow: auto;
  }

  .body.fill {
    overflow: hidden;
  }

  .body-inner {
    max-width: var(--content-max);
    margin: 0 auto;
  }

  .body-inner.fill {
    display: flex;
    height: 100%;
    min-height: 0;
    flex-direction: column;
  }

  @media (prefers-reduced-motion: reduce) {
    .page.page-animate {
      animation: none;
    }
  }
</style>
