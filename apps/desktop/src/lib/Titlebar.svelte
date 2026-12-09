<script lang="ts">
  import type { Snippet } from "svelte";

  import { closeWindow, minimizeWindow } from "./window";

  let {
    title,
    compact = false,
    mark,
  }: { title: string; compact?: boolean; mark?: Snippet } = $props();

  function report(error: unknown): void {
    console.error(error);
  }
</script>

<header class="flex h-10 shrink-0 items-center gap-3 px-3 text-xs">
  <div
    class="titlebar-drag flex min-w-0 flex-1 items-center gap-2 py-2 text-slate-300"
    data-tauri-drag-region
  >
    <span class="text-fluent-accent" data-tauri-drag-region>
      {@render mark?.()}
    </span>
    <span class="truncate font-medium tracking-wide" data-tauri-drag-region>
      {title}
    </span>
  </div>
  <div class="titlebar-button flex items-center gap-0.5">
    {#if !compact}
      <button
        type="button"
        class="focus-ring flex h-8 w-10 items-center justify-center rounded-md text-slate-300 transition-colors hover:bg-white/10"
        aria-label="Minimize window"
        onclick={() => void minimizeWindow().catch(report)}
      >
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
          <path d="M2 6h8" stroke="currentColor" stroke-width="1.2" />
        </svg>
      </button>
    {/if}
    <button
      type="button"
      class="focus-ring flex h-8 w-10 items-center justify-center rounded-md text-slate-300 transition-colors hover:bg-red-500/80 hover:text-white"
      aria-label="Close window"
      onclick={() => void closeWindow().catch(report)}
    >
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
        <path
          d="M3 3l6 6M9 3l-6 6"
          stroke="currentColor"
          stroke-width="1.2"
          stroke-linecap="round"
        />
      </svg>
    </button>
  </div>
</header>
