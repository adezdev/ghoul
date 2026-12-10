<script lang="ts">
  import { onMount } from "svelte";

  import Logo from "../Logo.svelte";
  import {
    closeWindow,
    isMaximized,
    minimizeWindow,
    onWindowResized,
    toggleMaximizeWindow,
  } from "../window";
  import Icon from "./Icon.svelte";
  import Tooltip from "./Tooltip.svelte";

  let {
    mode = "main",
    portableDir,
    onsearch,
    onclose,
  }: {
    mode?: "main" | "splash";
    portableDir?: string | null;
    onsearch?: () => void;
    onclose?: () => void;
  } = $props();

  let maximized = $state(false);
  let stopResize: (() => void) | undefined;

  $effect(() => {
    document.documentElement.dataset.maximized = String(maximized);
  });

  onMount(() => {
    if (mode !== "main") {
      return;
    }
    void (async () => {
      maximized = await isMaximized();
      stopResize = await onWindowResized(() => {
        void isMaximized().then((value) => (maximized = value));
      });
    })();
    return () => stopResize?.();
  });

  function report(error: unknown): void {
    console.error(error);
  }

  function ondoubleclick(event: MouseEvent): void {
    if (mode !== "main") {
      return;
    }
    const target = event.target;
    if (target instanceof Element && target.closest("button")) {
      return;
    }
    void toggleMaximizeWindow().catch(report);
  }
</script>

<!-- svelte-ignore a11y_no_redundant_roles -->
<header
  class="titlebar"
  role="banner"
  class:compact={mode === "splash"}
  data-tauri-drag-region
  ondblclick={ondoubleclick}
>
  <div class="left" data-tauri-drag-region>
    <span class="mark" data-tauri-drag-region><Logo size={18} /></span>
    <span class="name" data-tauri-drag-region>Ghoul</span>
  </div>

  {#if mode === "main"}
    <button
      type="button"
      class="search"
      aria-label="Open command palette"
      onclick={() => onsearch?.()}
    >
      <Icon name="search" size={14} />
      <span class="search-label">Search</span>
      <kbd>Ctrl+K</kbd>
    </button>
  {:else}
    <span class="compact-spacer"></span>
  {/if}

  <div class="right">
    {#if portableDir}
      <Tooltip text={`Portable data: ${portableDir}`}>
        <span class="portable" data-tauri-drag-region>
          <Icon name="folder" size={12} />
          Portable
        </span>
      </Tooltip>
    {/if}

    <div class="caption">
      {#if mode === "main"}
        <button
          type="button"
          class="caption-button"
          aria-label="Minimize"
          onclick={() => void minimizeWindow().catch(report)}
        >
          <Icon name="minimize" size={10} />
        </button>
        <button
          type="button"
          class="caption-button"
          aria-label={maximized ? "Restore" : "Maximize"}
          onclick={() => void toggleMaximizeWindow().catch(report)}
        >
          <Icon name={maximized ? "restore" : "maximize"} size={10} />
        </button>
      {/if}
      <button
        type="button"
        class="caption-button close"
        aria-label={mode === "splash" ? "Cancel and close" : "Close"}
        onclick={() => {
          if (mode === "splash") {
            onclose?.();
          } else {
            void closeWindow().catch(report);
          }
        }}
      >
        <Icon name="close" size={10} />
      </button>
    </div>
  </div>
</header>

<style>
  .titlebar {
    position: relative;
    display: flex;
    z-index: 20;
    height: var(--titlebar-height);
    flex: none;
    align-items: center;
    justify-content: space-between;
    padding-left: var(--space-3);
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
    -webkit-app-region: drag;
  }

  .titlebar.compact {
    display: flex;
    justify-content: space-between;
  }

  .left {
    display: flex;
    min-width: 0;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
  }

  .mark {
    display: inline-flex;
    color: var(--accent);
  }

  .name {
    color: var(--text-primary);
    font-weight: 600;
  }

  .search {
    position: absolute;
    left: 50%;
    display: flex;
    width: clamp(220px, 32vw, 340px);
    transform: translateX(-50%);
    height: 28px;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-3);
    border: 1px solid var(--stroke-control);
    border-radius: var(--radius-control);
    background: var(--surface-control);
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    text-align: left;
    -webkit-app-region: no-drag;
  }

  .search:hover {
    background: var(--surface-control-hover);
  }

  .search:active {
    background: var(--surface-control-pressed);
  }

  .search-label {
    flex: 1;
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

  .compact-spacer {
    flex: 1;
  }

  .right {
    display: flex;
    min-width: 0;
    flex: 1;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  .portable {
    display: inline-flex;
    height: 24px;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-2);
    border-radius: var(--radius-control);
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .caption {
    display: flex;
    height: var(--titlebar-height);
    align-items: center;
    -webkit-app-region: no-drag;
  }

  .caption-button {
    display: inline-flex;
    width: 42px;
    height: 30px;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-primary);
  }

  .caption-button:hover {
    background: var(--titlebar-hover);
  }

  .caption-button:active {
    background: var(--surface-subtle-pressed);
  }

  .caption-button.close:hover {
    background: var(--close-hover);
    color: var(--on-close-hover);
  }

  @media (forced-colors: active) {
    .search,
    .caption-button {
      border-color: ButtonText;
    }

    .caption-button.close:hover {
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
