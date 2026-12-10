<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onDestroy, onMount } from "svelte";

  import type {
    AppView,
    LaunchDone,
    LaunchFailure,
    LaunchProgress,
  } from "./bindings";
  import { errorMessage } from "./errors";
  import { formatBytes, formatSpeed } from "./format";
  import {
    appView,
    cancelLaunch,
    openLogs,
    refreshMaterial,
    retryLaunch,
    splashReady,
  } from "./ipc";
  import Logo from "./Logo.svelte";
  import { applyAppearance } from "./theme";
  import Button from "./ui/Button.svelte";
  import ProgressBar from "./ui/ProgressBar.svelte";
  import Titlebar from "./ui/Titlebar.svelte";
  import { closeWindow } from "./window";

  let appearance = $state<AppView | null>(null);
  let progress = $state<LaunchProgress | null>(null);
  let failure = $state<string | null>(null);
  let done = $state<LaunchDone | null>(null);
  let cancelling = $state(false);
  let stalled = $state(false);
  let speed = $state(0);
  let lastKey = "";
  let lastProgressAt = Date.now();
  let lastSample: { bytes: number; at: number } | null = null;
  let watchdog: ReturnType<typeof setInterval> | undefined;

  const status = $derived.by(() => {
    if (failure) {
      return "Launch failed";
    }
    if (done) {
      return done.started ? "Starting Roblox" : "Client ready";
    }
    if (stalled) {
      return "No progress for 30 s";
    }
    if (!progress) {
      return "Preparing";
    }
    switch (progress.stage) {
      case "resolving":
        return "Checking for updates";
      case "downloading":
        return `Downloading ${progress.percent}%`;
      case "finishing":
        return "Installing";
      case "starting":
        return "Starting Roblox";
      default:
        return "Working";
    }
  });

  const detail = $derived.by(() => {
    if (failure) {
      return "";
    }
    if (done) {
      return `Version ${done.version}`;
    }
    const parts: string[] = [];
    const version = appearance?.update.version;
    if (version) {
      parts.push(`Version ${version}`);
    }
    if (progress && progress.total > 0) {
      parts.push(
        `${formatBytes(progress.downloaded)} of ${formatBytes(progress.total)}`,
      );
      if (speed > 0) {
        parts.push(formatSpeed(speed));
      }
    }
    return parts.join(" \u00b7 ");
  });

  const barValue = $derived(
    done ? 100 : failure ? 0 : (progress?.percent ?? 0),
  );
  const indeterminate = $derived(
    !done && !failure && (!progress || progress.stage === "resolving"),
  );

  let disposing = false;
  const unlisten: UnlistenFn[] = [];

  onMount(() => {
    if (__GHOUL_FIXTURE__) {
      void import("./fixture").then((fixture) => {
        const state = fixture.splashFixture();
        if (!state) {
          return;
        }
        appearance = state.view;
        applyAppearance(state.view);
        progress = state.progress;
        failure = state.failure;
        done = state.done;
        speed = state.speed;
      });
      return;
    }

    watchdog = setInterval(() => {
      if (!failure && !done && Date.now() - lastProgressAt >= 30_000) {
        stalled = true;
      }
    }, 1000);
    if (!isTauri()) {
      if (import.meta.env.DEV) {
        void import("./demo").then((demo) => {
          appearance = demo.demoView();
          applyAppearance(appearance);
        });
        const state = new URLSearchParams(window.location.search).get("state");
        if (state === "error") {
          failure =
            "The download stopped at package 3 of 12. The server returned 503.";
        } else if (state === "done") {
          done = { version: "0.750.0.7502041", started: true };
        } else {
          progress = {
            stage: "downloading",
            percent: 42,
            downloaded: 12 * 1024 * 1024,
            total: 29 * 1024 * 1024,
          };
        }
      }
      return;
    }

    void (async () => {
      unlisten.push(
        await listen<LaunchProgress>("launch:progress", (event) => {
          progress = event.payload;
          const key = `${event.payload.stage}:${event.payload.downloaded}:${event.payload.total}`;
          if (key !== lastKey) {
            lastKey = key;
            lastProgressAt = Date.now();
            stalled = false;
          }
          if (event.payload.downloaded > 0) {
            if (lastSample && lastSample.bytes === event.payload.downloaded) {
              return;
            }
            const now = Date.now();
            if (lastSample) {
              const seconds = (now - lastSample.at) / 1000;
              if (seconds > 0) {
                speed =
                  (event.payload.downloaded - lastSample.bytes) / seconds;
              }
            }
            lastSample = { bytes: event.payload.downloaded, at: now };
          }
        }),
      );
      unlisten.push(
        await listen<LaunchFailure>("launch:error", (event) => {
          progress = null;
          failure = event.payload.message;
        }),
      );
      unlisten.push(
        await listen<LaunchDone>("launch:done", (event) => {
          progress = null;
          done = event.payload;
        }),
      );
      if (disposing) {
        for (const stop of unlisten) {
          stop();
        }
        return;
      }
      try {
        appearance = await appView();
        applyAppearance(appearance);
        const media = window.matchMedia("(prefers-color-scheme: light)");
        const listener = () => {
          if (appearance?.theme === "system") {
            applyAppearance(appearance);
            void refreshMaterial().catch(() => undefined);
          }
        };
        media.addEventListener("change", listener);
        unlisten.push(() => media.removeEventListener("change", listener));
      } catch (cause) {
        console.error(cause);
      }
      try {
        await splashReady();
      } catch (cause) {
        console.error(cause);
      }
    })();
  });

  onDestroy(() => {
    disposing = true;
    clearInterval(watchdog);
    for (const stop of unlisten) {
      stop();
    }
  });

  function closeOrCancel(): void {
    if (failure || done) {
      void closeWindow();
      return;
    }
    if (cancelling) {
      return;
    }
    cancelling = true;
    void cancelLaunch()
      .catch((cause) => {
        cancelling = false;
        failure = errorMessage(cause, "The launch could not be cancelled.");
      });
  }

  async function retry(): Promise<void> {
    failure = null;
    done = null;
    progress = null;
    try {
      await retryLaunch();
    } catch (cause) {
      failure = errorMessage(cause, "The launch could not be started again.");
    }
  }

  function viewLog(): void {
    void openLogs().catch((cause) => {
      failure = errorMessage(cause, "The log window could not be opened.");
    });
  }
</script>

<div class="window splash">
  <Titlebar mode="splash" onclose={closeOrCancel} />

  <main>
    <div class="head">
      <span class="mark"><Logo size={28} /></span>
      <h1>{status}</h1>
    </div>

    <div class="meter">
      {#if !failure}
        <ProgressBar
          value={barValue}
          {indeterminate}
          label="Launch progress"
        />
      {/if}
    </div>

    <div class="message">
      {#if failure}
        <p class="cause" role="alert">{failure}</p>
      {:else}
        <p class="detail">{detail}</p>
      {/if}
    </div>

    <div class="actions">
      {#if failure}
        <Button variant="primary" size="small" onclick={() => void retry()}>
          Retry
        </Button>
        <Button variant="subtle" size="small" onclick={viewLog}>
          View log
        </Button>
      {:else if done}
        <Button variant="subtle" size="small" onclick={() => void closeWindow()}>
          Close
        </Button>
      {:else}
        <Button
          size="small"
          disabled={cancelling}
          onclick={closeOrCancel}
        >
          {cancelling ? "Cancelling" : "Cancel"}
        </Button>
      {/if}
    </div>
  </main>
</div>

<style>
  .splash {
    animation: fade-in var(--motion-fast) var(--ease-standard);
  }

  main {
    display: flex;
    min-height: 0;
    flex: 1;
    flex-direction: column;
    justify-content: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-5) var(--space-4);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-bottom: var(--space-1);
  }

  .mark {
    display: inline-flex;
    flex: none;
    color: var(--accent);
  }

  h1 {
    margin: 0;
    color: var(--text-primary);
    font-size: var(--text-body-size);
    font-weight: 600;
    line-height: var(--text-body-line);
  }

  .meter {
    min-height: 3px;
  }

  .message {
    min-height: 32px;
  }

  .detail {
    margin: 0;
    overflow: hidden;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cause {
    display: -webkit-box;
    margin: 0;
    overflow: hidden;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
    text-overflow: ellipsis;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  @media (forced-colors: active) {
    .mark {
      color: CanvasText;
    }
  }
</style>
