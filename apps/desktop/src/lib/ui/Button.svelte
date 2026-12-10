<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon, { type IconName } from "./Icon.svelte";

  let {
    variant = "standard",
    size = "normal",
    icon,
    disabled = false,
    ariaLabel,
    type = "button",
    onclick,
    children,
  }: {
    variant?: "primary" | "standard" | "subtle";
    size?: "normal" | "small";
    icon?: IconName;
    disabled?: boolean;
    ariaLabel?: string;
    type?: "button" | "submit";
    onclick?: (event: MouseEvent) => void;
    children?: Snippet;
  } = $props();
</script>

<button
  class="button"
  class:primary={variant === "primary"}
  class:subtle={variant === "subtle"}
  class:small={size === "small"}
  {type}
  {disabled}
  aria-label={ariaLabel}
  onclick={(event) => onclick?.(event)}
>
  {#if icon}
    <Icon name={icon} size={size === "small" ? 14 : 16} />
  {/if}
  {#if children}
    <span class="label">{@render children()}</span>
  {/if}
</button>

<style>
  .button {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    height: var(--control-height);
    padding: 0 var(--space-3);
    border: 1px solid var(--stroke-control);
    border-radius: var(--radius-control);
    background: var(--surface-control);
    color: var(--text-primary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
    white-space: nowrap;
  }

  .button.small {
    height: var(--control-height-small);
    padding: 0 var(--space-2);
    font-size: var(--text-caption-size);
  }

  .button:hover:not(:disabled) {
    background: var(--surface-control-hover);
  }

  .button:active:not(:disabled) {
    background: var(--surface-control-pressed);
    color: var(--text-secondary);
  }

  .button.primary {
    border-color: var(--accent-stroke);
    background: var(--accent);
    color: var(--on-accent);
  }

  .button.primary:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .button.primary:active:not(:disabled) {
    background: var(--accent-pressed);
    color: var(--on-accent);
  }

  .button.subtle {
    border-color: transparent;
    background: transparent;
    color: var(--text-secondary);
  }

  .button.subtle:hover:not(:disabled) {
    background: var(--surface-subtle-hover);
    color: var(--text-primary);
  }

  .button.subtle:active:not(:disabled) {
    background: var(--surface-subtle-pressed);
    color: var(--text-secondary);
  }

  .button:disabled {
    border-color: var(--stroke-control);
    background: var(--surface-control);
    color: var(--text-disabled);
  }

  .button.primary:disabled {
    border-color: transparent;
    background: var(--surface-control);
    color: var(--text-disabled);
  }

  .button.subtle:disabled {
    border-color: transparent;
    background: transparent;
    color: var(--text-disabled);
  }

  .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  @media (forced-colors: active) {
    .button {
      border-color: ButtonText;
    }

    .button.primary {
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
