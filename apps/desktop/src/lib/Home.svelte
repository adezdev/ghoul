<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  import type { AppInfo } from "./bindings";
  import Logo from "./Logo.svelte";
  import Titlebar from "./Titlebar.svelte";
  import { appInfo, play, quit } from "./ipc";

  let info = $state<AppInfo | null>(null);
  let error = $state<string | null>(null);
  let starting = $state(false);

  onMount(() => {
    void load();
  });

  async function load(): Promise<void> {
    if (!isTauri()) {
      info = {
        version: "Preview",
        channel: "LIVE",
        installDir: "C:/Users/you/AppData/Local/Ghoul",
        presence: false,
        protocolRegistered: false,
      };
      return;
    }
    try {
      info = await appInfo();
    } catch (cause) {
      error = "The application details could not be read.";
      console.error(cause);
    }
  }

  async function launch(): Promise<void> {
    if (!isTauri()) {
      error = "Launching is available in the desktop application.";
      return;
    }
    starting = true;
    error = null;
    try {
      await play();
    } catch (cause) {
      starting = false;
      error = "The launch could not be started.";
      console.error(cause);
    }
  }

  async function exit(): Promise<void> {
    if (isTauri()) {
      await quit();
    }
  }
</script>

<div
  class="glass flex h-screen w-screen flex-col overflow-hidden rounded-[10px]"
>
  <Titlebar title="Ghoul">
    {#snippet mark()}
      <Logo size={18} />
    {/snippet}
  </Titlebar>

  <main class="flex min-h-0 flex-1 flex-col gap-6 overflow-auto px-8 pb-8 pt-4">
    <section class="flex flex-col gap-2">
      <p
        class="text-xs font-medium uppercase tracking-[0.18em] text-fluent-accent"
      >
        Unofficial client bootstrapper
      </p>
      <h1 class="text-3xl font-semibold tracking-tight">Ghoul</h1>
      <p class="max-w-xl text-sm leading-6 text-fluent-muted">
        Installs and updates the official Roblox Player, handles game links, and
        keeps the client files verified.
      </p>
    </section>

    {#if error}
      <p
        class="rounded-lg border border-red-400/30 bg-red-500/10 px-4 py-3 text-sm text-red-200"
        role="alert"
      >
        {error}
      </p>
    {/if}

    <section
      class="grid gap-4 rounded-xl border border-white/10 bg-black/20 p-5 sm:grid-cols-2"
      aria-label="Client status"
    >
      <div class="flex flex-col gap-1">
        <span class="text-xs uppercase tracking-wider text-slate-500"
          >Channel</span
        >
        <span class="text-sm font-medium">{info?.channel ?? "Reading..."}</span>
      </div>
      <div class="flex flex-col gap-1">
        <span class="text-xs uppercase tracking-wider text-slate-500"
          >Discord presence</span
        >
        <span class="text-sm font-medium">{info?.presence ? "On" : "Off"}</span>
      </div>
      <div class="flex flex-col gap-1 sm:col-span-2">
        <span class="text-xs uppercase tracking-wider text-slate-500"
          >Install folder</span
        >
        <span class="break-all font-mono text-xs text-slate-300">
          {info?.installDir ?? "Reading..."}
        </span>
      </div>
      <div class="flex flex-col gap-1 sm:col-span-2">
        <span class="text-xs uppercase tracking-wider text-slate-500"
          >Game links</span
        >
        <span class="text-sm font-medium">
          {#if info?.protocolRegistered}
            <span class="text-emerald-300">Registered</span>
          {:else}
            <span class="text-amber-300">Not registered</span>
          {/if}
        </span>
        {#if info && !info.protocolRegistered}
          <span class="text-xs leading-5 text-slate-500">
            Run Ghoul with --install, or use the installer, to handle
            roblox-player links.
          </span>
        {/if}
      </div>
    </section>

    <div class="flex flex-wrap items-center gap-3">
      <button
        type="button"
        class="focus-ring inline-flex items-center gap-2 rounded-lg bg-fluent-accent px-5 py-2.5 text-sm font-semibold text-slate-950 transition-colors hover:bg-fluent-accent-strong disabled:cursor-not-allowed disabled:opacity-60"
        disabled={starting}
        onclick={() => void launch()}
      >
        {starting ? "Starting..." : "Launch client"}
      </button>
      <button
        type="button"
        class="focus-ring rounded-lg border border-white/10 px-4 py-2.5 text-sm text-slate-300 transition-colors hover:bg-white/5"
        onclick={() => void exit()}
      >
        Quit
      </button>
      <span class="ml-auto text-xs text-slate-500"
        >Version {info?.version ?? ""}</span
      >
    </div>

    <p class="mt-auto text-xs leading-5 text-slate-500">
      Ghoul stays in the tray when this window closes. Closing the window
      destroys its webview.
    </p>
  </main>
</div>
