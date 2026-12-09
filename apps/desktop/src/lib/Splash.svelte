<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  import type { LaunchDone, LaunchFailure, LaunchProgress } from "./bindings";
  import { formatBytes, stageLabel } from "./format";
  import Logo from "./Logo.svelte";
  import Titlebar from "./Titlebar.svelte";
  import { splashReady } from "./ipc";
  import { closeWindow } from "./window";

  let progress = $state<LaunchProgress | null>(null);
  let failure = $state<string | null>(null);
  let done = $state<LaunchDone | null>(null);

  onMount(() => {
    if (!isTauri()) {
      progress = {
        stage: "downloading",
        percent: 42,
        downloaded: 12 * 1024 * 1024,
        total: 29 * 1024 * 1024,
      };
      return;
    }

    let disposed = false;
    const unlisten: UnlistenFn[] = [];
    void (async () => {
      unlisten.push(
        await listen<LaunchProgress>("launch:progress", (event) => {
          progress = event.payload;
        }),
      );
      unlisten.push(
        await listen<LaunchFailure>("launch:error", (event) => {
          failure = event.payload.message;
        }),
      );
      unlisten.push(
        await listen<LaunchDone>("launch:done", (event) => {
          done = event.payload;
        }),
      );
      if (disposed) {
        for (const stop of unlisten) stop();
        return;
      }
      try {
        await splashReady();
      } catch (cause) {
        console.error(cause);
      }
    })();

    return () => {
      disposed = true;
      for (const stop of unlisten) stop();
    };
  });

  const title = $derived(
    failure
      ? "Launch failed"
      : done
        ? "Starting Roblox"
        : progress
          ? stageLabel(progress.stage)
          : "Preparing",
  );
</script>

<div
  class="glass flex h-screen w-screen flex-col overflow-hidden rounded-[10px]"
>
  <Titlebar title="Ghoul" compact>
    {#snippet mark()}
      <Logo size={18} />
    {/snippet}
  </Titlebar>

  <main class="flex min-h-0 flex-1 flex-col gap-4 px-6 pb-6 pt-1">
    <div class="flex items-center gap-3">
      <span class="text-fluent-accent"><Logo size={30} /></span>
      <div>
        <h1 class="text-base font-semibold">{title}</h1>
        {#if done}
          <p class="text-xs text-fluent-muted">Client {done.version}</p>
        {:else if !failure}
          <p class="text-xs text-fluent-muted">
            {progress ? `${progress.percent}%` : "Waiting for the installer"}
          </p>
        {/if}
      </div>
    </div>

    {#if failure}
      <p class="text-sm leading-6 text-slate-300" role="alert">{failure}</p>
      <button
        type="button"
        class="focus-ring mt-auto self-end rounded-lg border border-white/10 px-4 py-2 text-sm text-slate-200 transition-colors hover:bg-white/5"
        onclick={() => void closeWindow()}
      >
        Close
      </button>
    {:else if done}
      <p class="text-sm text-slate-300">
        Roblox is starting. Ghoul stays in the tray.
      </p>
      <div class="mt-auto h-1.5 overflow-hidden rounded-full bg-white/10">
        <div class="h-full w-full rounded-full bg-fluent-accent"></div>
      </div>
    {:else}
      <div
        class="mt-1 h-1.5 overflow-hidden rounded-full bg-white/10"
        role="progressbar"
        aria-label="Install progress"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={progress?.percent ?? 0}
      >
        <div
          class="h-full rounded-full bg-fluent-accent transition-[width] duration-300"
          style:width={`${progress?.percent ?? 4}%`}
        ></div>
      </div>
      <p class="text-xs text-fluent-muted">
        {#if progress && progress.total > 0}
          {formatBytes(progress.downloaded)} of {formatBytes(progress.total)}
        {:else}
          This can take a minute on a new install.
        {/if}
      </p>
      <p class="mt-auto text-[11px] leading-5 text-slate-500">
        Ghoul verifies every package before it is installed.
      </p>
    {/if}
  </main>
</div>
