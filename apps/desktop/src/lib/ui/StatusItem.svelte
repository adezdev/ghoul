<script lang="ts">
  let {
    label,
    tone = "neutral",
    dot = true,
    title,
    onclick,
  }: {
    label: string;
    tone?: "neutral" | "success" | "caution" | "critical";
    dot?: boolean;
    title?: string;
    onclick?: () => void;
  } = $props();
</script>

{#if onclick}
  <button type="button" class="item" {title} onclick={onclick}>
    {#if dot}<span class="dot" data-tone={tone}></span>{/if}
    <span>{label}</span>
  </button>
{:else}
  <span class="item static" {title}>
    {#if dot}<span class="dot" data-tone={tone}></span>{/if}
    <span>{label}</span>
  </span>
{/if}

<style>
  .item {
    display: inline-flex;
    height: 28px;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
    white-space: nowrap;
  }

  button.item:hover {
    background: var(--surface-subtle-hover);
    color: var(--text-primary);
  }

  .static {
    padding: 0 var(--space-1);
  }

  .dot {
    width: 6px;
    height: 6px;
    flex: none;
    border-radius: var(--radius-pill);
    background: var(--status-neutral);
  }

  .dot[data-tone="success"] {
    background: var(--status-success);
  }

  .dot[data-tone="caution"] {
    background: var(--status-caution);
  }

  .dot[data-tone="critical"] {
    background: var(--status-critical);
  }

  @media (forced-colors: active) {
    .dot {
      background: CanvasText;
    }
  }
</style>
