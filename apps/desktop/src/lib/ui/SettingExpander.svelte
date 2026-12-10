<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon, { type IconName } from "./Icon.svelte";

  let {
    icon,
    title,
    description,
    open = false,
    children,
  }: {
    icon: IconName;
    title: string;
    description?: string;
    open?: boolean;
    children: Snippet;
  } = $props();

  // svelte-ignore state_referenced_locally
  let expanded = $state(open);
  const panelId = `expander-${Math.random().toString(36).slice(2, 9)}`;
</script>

<div class="expander">
  <button
    type="button"
    class="header"
    aria-expanded={expanded}
    aria-controls={panelId}
    onclick={() => (expanded = !expanded)}
  >
    <span class="icon" aria-hidden="true"><Icon name={icon} size={20} /></span>
    <span class="text">
      <span class="title">{title}</span>
      {#if description}
        <span class="description">{description}</span>
      {/if}
    </span>
    <span class="chevron">
      <Icon name={expanded ? "chevronUp" : "chevronDown"} size={14} />
    </span>
  </button>
  {#if expanded}
    <div class="panel" id={panelId}>
      {@render children()}
    </div>
  {/if}
</div>

<style>
  .expander {
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
  }

  .header {
    display: flex;
    width: 100%;
    min-height: var(--row-height-two);
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
    border: 0;
    border-radius: var(--radius-window);
    background: transparent;
    text-align: left;
  }

  .header:hover {
    background: var(--surface-subtle-hover);
  }

  .icon {
    display: inline-flex;
    width: 20px;
    height: 20px;
    flex: none;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
  }

  .text {
    display: flex;
    min-width: 0;
    flex: 1;
    flex-direction: column;
    gap: 1px;
  }

  .title {
    color: var(--text-primary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  .description {
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .chevron {
    display: inline-flex;
    flex: none;
    color: var(--text-secondary);
  }

  .panel {
    border-top: 1px solid var(--stroke-divider);
  }

  .panel > :global(.row) {
    border-top: 1px solid var(--stroke-divider);
  }

  .panel > :global(.row:first-child) {
    border-top: 0;
  }

  @media (forced-colors: active) {
    .expander {
      border-color: ButtonText;
      background: Canvas;
    }
  }
</style>
