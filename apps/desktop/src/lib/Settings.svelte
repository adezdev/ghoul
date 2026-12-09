<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { onDestroy, onMount } from "svelte";

  import type { SettingsInput, SettingsView } from "./bindings";
  import { saveSettings, settingsView, play, quit } from "./ipc";
  import Logo from "./Logo.svelte";
  import { isAbsoluteWindowsPath } from "./paths";
  import Titlebar from "./Titlebar.svelte";

  interface FormState {
    installDir: string;
    channel: string;
    presence: boolean;
    launchAtLogin: boolean;
    startInTray: boolean;
  }

  const channels = ["LIVE", "zcanary", "zintegration", "znext"];

  let view = $state<SettingsView | null>(null);
  let form = $state<FormState>({
    installDir: "",
    channel: "LIVE",
    presence: false,
    launchAtLogin: false,
    startInTray: false,
  });
  let initial = $state("");
  let saving = $state(false);
  let launching = $state(false);
  let savedAt = $state(0);
  let error = $state<string | null>(null);
  let loadFailed = $state(false);
  let savedTimer: ReturnType<typeof setTimeout> | undefined;

  const options = $derived(
    view && !channels.includes(view.channel)
      ? [view.channel, ...channels]
      : channels,
  );
  const dirty = $derived(JSON.stringify(form) !== initial);
  const installInvalid = $derived(
    form.installDir.trim().length > 0 &&
      !isAbsoluteWindowsPath(form.installDir.trim()),
  );
  const controlsDisabled = $derived(view === null || saving);

  function snapshot(value: FormState): string {
    return JSON.stringify(value);
  }

  function fill(next: SettingsView): void {
    view = next;
    form = {
      installDir: next.installDirIsCustom ? next.installDir : "",
      channel: next.channel,
      presence: next.presence,
      launchAtLogin: next.launchAtLogin,
      startInTray: next.startInTray,
    };
    initial = snapshot(form);
  }

  function preview(): SettingsView {
    return {
      version: "Preview",
      portableDir: null,
      channel: "LIVE",
      installDir: "C:/Users/you/AppData/Local/Ghoul",
      defaultInstallDir: "C:/Users/you/AppData/Local/Ghoul",
      installDirIsCustom: false,
      presence: false,
      presenceAvailable: false,
      launchAtLogin: false,
      startInTray: false,
      protocolRegistered: false,
      logsDir: "C:/Users/you/AppData/Local/Ghoul/logs",
    };
  }

  onMount(() => {
    void load();
  });

  onDestroy(() => {
    clearTimeout(savedTimer);
  });

  async function load(): Promise<void> {
    error = null;
    loadFailed = false;
    if (!isTauri()) {
      fill(preview());
      return;
    }
    try {
      fill(await settingsView());
    } catch (cause) {
      console.error(cause);
      loadFailed = true;
      error = "The settings could not be read. Restart Ghoul and try again.";
    }
  }

  function markSaved(): void {
    savedAt = Date.now();
    clearTimeout(savedTimer);
    savedTimer = setTimeout(() => {
      savedAt = 0;
    }, 2500);
  }

  function payload(): SettingsInput {
    const directory = form.installDir.trim();
    return {
      installDir: directory.length > 0 ? directory : null,
      channel: form.channel,
      presence: form.presence,
      launchAtLogin: form.launchAtLogin,
      startInTray: form.startInTray,
    };
  }

  function message(cause: unknown, fallback: string): string {
    return typeof cause === "string" && cause.length > 0 ? cause : fallback;
  }

  async function save(): Promise<boolean> {
    error = null;
    if (!dirty) {
      return true;
    }
    if (installInvalid) {
      error = "Use an absolute folder path, for example D:\\Games\\Ghoul.";
      return false;
    }
    if (!isTauri()) {
      initial = snapshot(form);
      markSaved();
      return true;
    }
    saving = true;
    try {
      fill(await saveSettings(payload()));
      markSaved();
      return true;
    } catch (cause) {
      console.error(cause);
      error = message(cause, "The settings could not be saved.");
      return false;
    } finally {
      saving = false;
    }
  }

  async function launch(): Promise<void> {
    if (launching) {
      return;
    }
    if (!(await save())) {
      return;
    }
    if (!isTauri()) {
      error = "Launching is available in the desktop application.";
      return;
    }
    launching = true;
    try {
      await play();
    } catch (cause) {
      console.error(cause);
      error = "The launch could not be started.";
    } finally {
      launching = false;
    }
  }

  async function exit(): Promise<void> {
    if (isTauri()) {
      await quit();
    }
  }

  function retry(): void {
    void load();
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

  <main class="flex min-h-0 flex-1 flex-col">
    <div class="min-h-0 flex-1 overflow-auto">
      <form
        id="settings"
        class="mx-auto flex w-full max-w-3xl flex-col gap-4 px-8 pb-6 pt-2"
        onsubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <header class="flex items-end justify-between gap-4 pb-1">
          <div>
            <h1 class="text-2xl font-semibold tracking-tight">Settings</h1>
            <p class="mt-1 text-sm text-fluent-muted">
              Install, startup, and activity options.
            </p>
          </div>
          <span class="pb-1 text-xs text-slate-400">
            Version {view?.version ?? ""}
          </span>
        </header>

        {#if view?.portableDir}
          <p class="selectable text-xs text-slate-400">
            Portable mode:
            <span class="font-mono text-slate-300">{view.portableDir}</span>
          </p>
        {/if}

        {#if error}
          <div
            class="flex items-start justify-between gap-4 rounded-lg border border-red-400/30 bg-red-500/10 px-4 py-3 text-sm text-red-200"
            role="alert"
          >
            <p>{error}</p>
            {#if loadFailed}
              <button
                type="button"
                class="focus-ring shrink-0 rounded-md border border-red-300/30 px-3 py-1 text-xs font-medium text-red-100 hover:bg-red-400/10"
                onclick={retry}
              >
                Try again
              </button>
            {/if}
          </div>
        {/if}

        {#if view && !view.protocolRegistered}
          <p
            class="rounded-lg border border-amber-300/25 bg-amber-400/10 px-4 py-3 text-xs leading-5 text-amber-100"
          >
            {#if view.portableDir}
              Game links are not registered. Portable mode leaves the system
              handler unchanged.
            {:else}
              Game links are not registered. Run
              <code class="font-mono">Ghoul.exe --install</code> once so roblox-player
              links open Ghoul.
            {/if}
          </p>
        {/if}

        <section
          class="rounded-xl border border-white/10 bg-white/[0.025] p-5"
          aria-labelledby="client-heading"
        >
          <div class="flex items-start justify-between gap-4">
            <h2
              id="client-heading"
              class="text-sm font-semibold text-slate-100"
            >
              Client
            </h2>
            <span class="text-xs">
              {#if view?.protocolRegistered}
                <span class="text-emerald-300">Links registered</span>
              {:else}
                <span class="text-amber-300">Links not registered</span>
              {/if}
            </span>
          </div>

          <div class="mt-4 grid gap-4 sm:grid-cols-2">
            <div>
              <label
                for="channel"
                class="text-[13px] font-medium text-slate-200"
                >Update channel</label
              >
              <select
                id="channel"
                bind:value={form.channel}
                disabled={controlsDisabled}
                class="focus-ring mt-2 w-full rounded-lg border border-white/10 bg-black/25 px-3 py-2 text-sm text-slate-100 disabled:opacity-50"
                aria-describedby="channel-hint"
              >
                {#each options as channel (channel)}
                  <option value={channel}>{channel}</option>
                {/each}
              </select>
              <p id="channel-hint" class="mt-2 text-xs text-slate-400">
                LIVE is the normal public client.
              </p>
            </div>

            <div>
              <label
                for="install-dir"
                class="text-[13px] font-medium text-slate-200"
                >Install location</label
              >
              <div class="mt-2 flex gap-2">
                <input
                  id="install-dir"
                  type="text"
                  bind:value={form.installDir}
                  disabled={controlsDisabled}
                  placeholder={view?.defaultInstallDir ?? "Default location"}
                  autocomplete="off"
                  spellcheck="false"
                  class="focus-ring min-w-0 flex-1 rounded-lg border border-white/10 bg-black/25 px-3 py-2 font-mono text-xs text-slate-100 placeholder:text-slate-400 disabled:opacity-50"
                  aria-describedby="install-hint"
                  aria-invalid={installInvalid}
                />
                <button
                  type="button"
                  class="focus-ring shrink-0 rounded-lg border border-white/10 px-3 py-2 text-xs text-slate-300 hover:bg-white/5 disabled:cursor-not-allowed disabled:opacity-40"
                  disabled={controlsDisabled || form.installDir.length === 0}
                  onclick={() => {
                    form.installDir = "";
                  }}
                >
                  Use default
                </button>
              </div>
              <p id="install-hint" class="mt-2 text-xs text-slate-400">
                {#if installInvalid}
                  <span class="text-amber-200"
                    >Use an absolute folder path.</span
                  >
                {:else}
                  New installs use this folder. Existing files stay where they
                  are.
                {/if}
              </p>
            </div>
          </div>
        </section>

        <div class="grid gap-4 sm:grid-cols-2">
          <section
            class="rounded-xl border border-white/10 bg-white/[0.025] p-5"
            aria-labelledby="presence-heading"
          >
            <h2
              id="presence-heading"
              class="text-sm font-semibold text-slate-100"
            >
              Discord presence
            </h2>
            <label
              class="mt-3 flex items-start gap-3 rounded-lg py-1 text-[13px] text-slate-200"
            >
              <input
                type="checkbox"
                bind:checked={form.presence}
                disabled={controlsDisabled || !view?.presenceAvailable}
                class="focus-ring mt-0.5 h-4 w-4 accent-[#7cd4ff] disabled:opacity-40"
                aria-describedby="presence-hint"
              />
              <span>Show what you are playing</span>
            </label>
            <p id="presence-hint" class="mt-2 text-xs leading-5 text-slate-400">
              {#if view?.presenceAvailable}
                Off by default. Ghoul connects to Discord on this computer only.
              {:else}
                Unavailable in this build because no Discord application
                identifier is set.
              {/if}
            </p>
          </section>

          <section
            class="rounded-xl border border-white/10 bg-white/[0.025] p-5"
            aria-labelledby="startup-heading"
          >
            <h2
              id="startup-heading"
              class="text-sm font-semibold text-slate-100"
            >
              Startup
            </h2>
            <div class="mt-3 flex flex-col gap-2">
              <label
                class="flex items-start gap-3 rounded-lg py-1 text-[13px] text-slate-200"
              >
                <input
                  type="checkbox"
                  bind:checked={form.launchAtLogin}
                  disabled={controlsDisabled || Boolean(view?.portableDir)}
                  class="focus-ring mt-0.5 h-4 w-4 accent-[#7cd4ff] disabled:opacity-40"
                />
                <span>Start Ghoul when you sign in</span>
              </label>
              <label
                class="flex items-start gap-3 rounded-lg py-1 text-[13px] text-slate-200"
              >
                <input
                  type="checkbox"
                  bind:checked={form.startInTray}
                  disabled={controlsDisabled}
                  class="focus-ring mt-0.5 h-4 w-4 accent-[#7cd4ff] disabled:opacity-40"
                />
                <span>Start in the tray</span>
              </label>
            </div>
            <p class="mt-2 text-xs leading-5 text-slate-400">
              {#if view?.portableDir}
                Portable mode does not change the sign-in entry.
              {:else}
                A manual start with the tray option shows only the tray icon.
                Game links still open the launch window.
              {/if}
            </p>
          </section>
        </div>

        <section
          class="rounded-xl border border-white/10 bg-white/[0.025] p-5"
          aria-labelledby="logs-heading"
        >
          <h2 id="logs-heading" class="text-sm font-semibold text-slate-100">
            Logs
          </h2>
          <p class="selectable mt-2 break-all font-mono text-xs text-slate-300">
            {view?.logsDir ?? ""}
          </p>
          <p class="mt-2 text-xs leading-5 text-slate-400">
            Daily files are kept for seven days. Logs never include account
            credentials.
          </p>
        </section>
      </form>
    </div>

    <footer
      class="flex flex-wrap items-center gap-3 border-t border-white/10 bg-[#0d1017]/70 px-8 py-4 backdrop-blur"
    >
      <button
        type="submit"
        form="settings"
        class="focus-ring inline-flex items-center gap-2 rounded-lg bg-fluent-accent px-5 py-2.5 text-sm font-semibold text-slate-950 transition-colors hover:bg-fluent-accent-strong disabled:cursor-not-allowed disabled:opacity-50"
        disabled={controlsDisabled || !dirty || installInvalid}
      >
        {saving ? "Saving..." : "Save changes"}
      </button>
      <button
        type="button"
        class="focus-ring rounded-lg border border-white/10 px-4 py-2.5 text-sm text-slate-200 transition-colors hover:bg-white/5 disabled:cursor-not-allowed disabled:opacity-50"
        disabled={controlsDisabled || launching || installInvalid}
        onclick={() => void launch()}
      >
        {launching ? "Starting..." : "Launch client"}
      </button>
      <span class="text-xs text-emerald-300" aria-live="polite">
        {savedAt > 0 ? "Saved" : ""}
      </span>
      <button
        type="button"
        class="focus-ring ml-auto rounded-lg px-3 py-2 text-xs text-slate-400 transition-colors hover:bg-white/5 hover:text-slate-200"
        onclick={() => void exit()}
      >
        Quit Ghoul
      </button>
    </footer>
  </main>
</div>
