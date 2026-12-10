<script lang="ts">
  import Icon, { type IconName } from "./Icon.svelte";
  import Tooltip from "./Tooltip.svelte";

  export interface SplitOption {
    id: string;
    label: string;
    run: () => void;
    disabled?: boolean;
  }

  let {
    label,
    icon = "launch",
    shortcut,
    disabled = false,
    options,
    onprimary,
  }: {
    label: string;
    icon?: IconName;
    shortcut?: string;
    disabled?: boolean;
    options: SplitOption[];
    onprimary: () => void;
  } = $props();

  let open = $state(false);
  let root: HTMLDivElement;
  let menu = $state<HTMLDivElement | undefined>(undefined);

  $effect(() => {
    if (!open) {
      return;
    }
    const onpointerdown = (event: PointerEvent) => {
      if (root && event.target instanceof Node && !root.contains(event.target)) {
        open = false;
      }
    };
    window.addEventListener("pointerdown", onpointerdown);
    return () => window.removeEventListener("pointerdown", onpointerdown);
  });

  function showMenu(): void {
    open = true;
    requestAnimationFrame(() => {
      menu?.querySelector<HTMLButtonElement>("button")?.focus();
    });
  }

  function onmenuKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      open = false;
    }
  }
</script>

<div class="split" bind:this={root}>
  <Tooltip text={label} shortcut={shortcut}>
    <button
      type="button"
      class="primary"
      {disabled}
      aria-label={label}
      onclick={onprimary}
    >
      <Icon name={icon} size={14} />
      <span>{label}</span>
    </button>
  </Tooltip>
  <button
    type="button"
    class="more"
    {disabled}
    aria-label="More launch options"
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => (open ? (open = false) : showMenu())}
    onkeydown={(event) => {
      if (event.key === "ArrowDown") {
        event.preventDefault();
        showMenu();
      }
    }}
  >
    <Icon name="chevronDown" size={10} />
  </button>

  {#if open}
    <div
      class="menu"
      role="menu"
      tabindex="-1"
      bind:this={menu}
      onkeydown={onmenuKeydown}
    >
      {#each options as option (option.id)}
        <button
          type="button"
          role="menuitem"
          disabled={option.disabled}
          onclick={() => {
            open = false;
            option.run();
          }}
        >
          {option.label}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .split {
    position: relative;
    display: inline-flex;
    height: var(--control-height-small);
  }

  .primary,
  .more {
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--accent-stroke);
    background: var(--accent);
    color: var(--on-accent);
  }

  .primary {
    height: 100%;
    gap: var(--space-2);
    padding: 0 var(--space-3);
    border-radius: var(--radius-control) 0 0 var(--radius-control);
    font-size: var(--text-body-size);
    font-weight: 600;
  }

  .primary:disabled,
  .more:disabled {
    border-color: transparent;
    background: var(--surface-control);
    color: var(--text-disabled);
  }

  .more[aria-expanded="true"] {
    background: var(--accent-pressed);
  }

  .more {
    width: 26px;
    justify-content: center;
    border-left-color: var(--accent-stroke);
    border-radius: 0 var(--radius-control) var(--radius-control) 0;
  }

  .primary:hover:not(:disabled),
  .more:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .primary:active:not(:disabled),
  .more:active:not(:disabled) {
    background: var(--accent-pressed);
  }

  .menu {
    position: absolute;
    z-index: 50;
    right: 0;
    bottom: calc(100% + var(--space-2));
    display: flex;
    min-width: 196px;
    padding: var(--space-1);
    flex-direction: column;
    border: 1px solid var(--stroke-strong);
    border-radius: var(--radius-flyout);
    background: var(--surface-flyout);
    box-shadow: var(--shadow-flyout);
    animation: fade-in var(--motion-fast) var(--ease-standard);
  }

  .menu button {
    display: flex;
    height: 32px;
    align-items: center;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-primary);
    font-size: var(--text-body-size);
    text-align: left;
  }

  .menu button:hover:not(:disabled),
  .menu button:focus-visible {
    background: var(--surface-subtle-hover);
  }

  .menu button:disabled {
    color: var(--text-disabled);
  }

  @media (forced-colors: active) {
    .primary,
    .more,
    .menu {
      border-color: ButtonText;
      background: Highlight;
      color: HighlightText;
    }

    .menu {
      background: Canvas;
      color: CanvasText;
    }
  }
</style>
