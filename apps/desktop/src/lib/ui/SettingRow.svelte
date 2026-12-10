<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon, { type IconName } from "./Icon.svelte";

  let {
    id,
    icon,
    title,
    description,
    highlighted = false,
    children,
  }: {
    id: string;
    icon: IconName;
    title: string;
    description?: string;
    highlighted?: boolean;
    children?: Snippet;
  } = $props();
</script>

<div class="row" class:two={Boolean(description)} class:highlighted {id}>
  <span class="icon" aria-hidden="true"><Icon name={icon} size={20} /></span>
  <div class="text">
    <div class="title" id={`${id}-label`}>{title}</div>
    {#if description}
      <div class="description" id={`${id}-description`}>{description}</div>
    {/if}
  </div>
  {#if children}
    <div class="control">{@render children()}</div>
  {/if}
</div>

<style>
  .row {
    display: flex;
    min-height: var(--row-height);
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
    background: transparent;
  }

  .row.two {
    min-height: var(--row-height-two);
  }

  .row:hover {
    background: var(--surface-subtle-hover);
  }

  .row.highlighted {
    animation: highlight 1.2s var(--ease-standard);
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
    min-width: 0;
    flex: 1;
  }

  .title {
    overflow: hidden;
    color: var(--text-primary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .description {
    margin-top: 1px;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .control {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    max-width: 60%;
  }

  @keyframes highlight {
    0% {
      box-shadow: inset 0 0 0 2px var(--accent);
    }
    100% {
      box-shadow: inset 0 0 0 2px transparent;
    }
  }

  @media (forced-colors: active) {
    .row.highlighted {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }
  }
</style>
