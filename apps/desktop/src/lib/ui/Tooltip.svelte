<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    text,
    shortcut,
    children,
  }: {
    text: string;
    shortcut?: string;
    children: Snippet;
  } = $props();

  let open = $state(false);
  let above = $state(false);
  let left = $state(0);
  let top = $state(0);
  let trigger: HTMLSpanElement;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const id = `tooltip-${Math.random().toString(36).slice(2, 9)}`;

  function show(): void {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (!trigger) {
        return;
      }
      const rect = trigger.getBoundingClientRect();
      left = Math.min(
        Math.max(rect.left + rect.width / 2, 80),
        window.innerWidth - 80,
      );
      above = rect.bottom + 56 > window.innerHeight;
      top = above ? rect.top - 6 : rect.bottom + 6;
      open = true;
    }, 350);
  }

  function hide(): void {
    clearTimeout(timer);
    open = false;
  }
</script>

<span
  class="trigger"
  role="presentation"
  bind:this={trigger}
  onmouseenter={show}
  onmouseleave={hide}
  onfocusin={show}
  onfocusout={hide}
  onpointerdown={hide}
>
  {@render children()}
</span>

{#if open}
  <span
    class="tooltip"
    class:above
    role="tooltip"
    id={id}
    style:left={`${left}px`}
    style:top={`${top}px`}
  >
    <span>{text}</span>
    {#if shortcut}
      <kbd>{shortcut}</kbd>
    {/if}
  </span>
{/if}

<style>
  .trigger {
    display: inline-flex;
    min-width: 0;
  }

  .tooltip.above {
    transform: translate(-50%, -100%);
  }

  .tooltip {
    position: fixed;
    z-index: 80;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 280px;
    padding: var(--space-1) var(--space-2);
    transform: translateX(-50%);
    border: 1px solid var(--stroke-strong);
    border-radius: var(--radius-control);
    background: var(--surface-flyout);
    box-shadow: var(--shadow-flyout);
    color: var(--text-primary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
    pointer-events: none;
  }

  kbd {
    padding: 0 var(--space-1);
    border: 1px solid var(--stroke-control);
    border-radius: var(--radius-control);
    color: var(--text-secondary);
    font-family: var(--font-mono);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }
</style>
