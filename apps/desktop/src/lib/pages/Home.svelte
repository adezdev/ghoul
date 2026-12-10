<script lang="ts">
  import { getContext } from "svelte";

  import { CONTEXT, type AppContext } from "../context";
  import { formatBytes, formatDuration, formatRelative, formatSpeed } from "../format";
  import Button from "../ui/Button.svelte";
  import Note from "../ui/Note.svelte";
  import Page from "../ui/Page.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import Sparkline from "../ui/Sparkline.svelte";

  let { animate = false }: { animate?: boolean } = $props();

  const { app, actions } = getContext<AppContext>(CONTEXT);
  const view = $derived(app.view!);
  const session = $derived(view.session);
  const progress = $derived(app.progress);
  const installed = $derived(view.client.installedVersion);
  const commands = $derived(
    installed
      ? [actions.launch, actions["check-updates"], actions.repair]
      : [actions["check-updates"], actions.repair],
  );

  let now = $state(Date.now());

  $effect(() => {
    const timer = setInterval(
      () => (now = Date.now()),
      session.running ? 1000 : 30_000,
    );
    return () => clearInterval(timer);
  });

  const statusLine = $derived.by(() => {
    if (!progress) {
      return "Starting install";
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

  const speed = $derived(app.throughput.at(-1) ?? 0);
  const update = $derived(view.update);
  const checked = $derived.by(() => {
    if (update.checkedAt) {
      return `Checked ${formatRelative(update.checkedAt, now).toLowerCase()}`;
    }
    return update.status === "checking"
      ? "Checking now"
      : "No update check has run.";
  });
  const updateLabel = $derived.by(() => {
    switch (update.status) {
      case "checking":
        return "Checking for updates";
      case "available":
        return `Version ${update.version ?? ""} available`;
      case "current":
        return "Up to date";
      case "failed":
        return "Check failed";
      case "downloading":
        return "Downloading an update";
      case "ready":
        return "Update ready";
      default:
        return "Not checked";
    }
  });
  const linksLabel = $derived(
    view.portable
      ? "Portable mode"
      : view.protocolRegistered
        ? "Registered"
        : "Not registered",
  );
</script>

<Page title="Home" actions={commands} {animate}>
  <div class="stack">
    {#if app.launching}
      <section class="progress-panel" aria-label="Launch progress">
        <div class="progress-head">
          <span class="progress-title">
            {app.stalled ? "No progress for 30 s" : statusLine}
          </span>
          {#if progress && (progress.stage === "downloading" || progress.stage === "finishing")}
            <span class="muted mono">
              {formatSpeed(speed)}
              {#if progress.total > 0}
                · {formatBytes(progress.downloaded)} of {formatBytes(progress.total)}
              {/if}
            </span>
          {/if}
        </div>
        <ProgressBar
          value={progress?.percent ?? 0}
          indeterminate={!progress || progress.stage === "resolving"}
          label="Launch progress"
        />
        {#if app.throughput.length > 1}
          <div class="spark">
            <Sparkline values={app.throughput} label="Download speed over time" />
          </div>
        {/if}
        <div class="progress-actions">
          <Button
            size="small"
            variant={app.stalled ? "primary" : "standard"}
            icon="close"
            onclick={() => void app.cancel()}
          >
            Cancel
          </Button>
        </div>
      </section>
    {:else if app.launchFailure}
      <div class="failure" role="alert">
        <Note>{app.launchFailure}</Note>
        <Button size="small" onclick={() => actions.launch.run()}>Try again</Button>
      </div>
    {/if}

    <section class="activity" aria-label="Client session">
      <div class="activity-head">
        <span class="activity-state">
          {session.running ? "Roblox is running" : "Roblox is not running"}
        </span>
        {#if session.running}
          <span class="timer mono" title="Session time">
            {formatDuration(session.startedAt, now)}
          </span>
        {/if}
      </div>
      <p class="activity-detail">
        {#if session.running}
          {#if session.inGame && session.placeId !== null}
            In a game, place {session.placeId}
          {:else}
            The client is open. Game activity appears when a place loads.
          {/if}
        {:else}
          Launch checks for updates and starts the current client.
        {/if}
      </p>
    </section>

    <div class="facts">
      <div class="fact">
        <span class="fact-label">Installed</span>
        <span class="fact-value">
          <span>{installed ?? "Not installed"}</span>
          <span class="fact-note">{view.channel}</span>
        </span>
      </div>
      <div class="fact">
        <span class="fact-label">Update</span>
        <span class="fact-value">
          <span>{updateLabel}</span>
          <span class="fact-note">
            {checked}
            {#if update.status === "available"}
              · Launch installs it
            {:else if update.status === "failed" && update.error}
              · {update.error}
            {/if}
          </span>
        </span>
        {#if update.status === "failed"}
          <Button
            variant="subtle"
            size="small"
            icon="refresh"
            onclick={() => actions["check-updates"].run()}
          >
            Check again
          </Button>
        {/if}
      </div>
      <div class="fact">
        <span class="fact-label">Game links</span>
        <span class="fact-value">
          <span>{linksLabel}</span>
          <span class="fact-note">
            {view.portable
              ? "Portable mode leaves the system handler unchanged."
              : view.protocolRegistered
                ? "roblox-player links open Ghoul."
                : "Open Startup to register roblox-player links."}
          </span>
        </span>
        {#if !view.portable}
          <Button
            variant="subtle"
            size="small"
            icon="external"
            onclick={() => app.setPage("startup")}
          >
            Open
          </Button>
        {/if}
      </div>
      <div class="fact">
        <span class="fact-label">Install location</span>
        <span class="fact-value">
          <span class="path mono" title={view.installDir}>{view.installDir}</span>
        </span>
        <Button
          variant="subtle"
          size="small"
          icon="folder"
          onclick={() => app.setPage("client")}
        >
          Change
        </Button>
      </div>
    </div>

    {#if app.error}
      <Note>{app.error}</Note>
    {/if}

  </div>
</Page>

<style>
  .stack {
    display: flex;
    max-width: 760px;
    flex-direction: column;
    gap: var(--space-4);
  }

  .progress-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
  }

  .progress-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-4);
  }

  .progress-title {
    color: var(--text-primary);
    font-weight: 600;
  }

  .spark {
    display: flex;
    justify-content: flex-end;
  }

  .progress-actions {
    display: flex;
    justify-content: flex-end;
  }

  .failure {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
  }

  .activity {
    padding: var(--space-4) 0 var(--space-2);
    border-bottom: 1px solid var(--stroke-divider);
  }

  .activity-head {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
  }

  .activity-state {
    color: var(--text-primary);
    font-size: var(--text-body-size);
    font-weight: 600;
    line-height: var(--text-body-line);
  }

  .timer {
    color: var(--text-secondary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  .activity-detail {
    margin: var(--space-1) 0 0;
    color: var(--text-secondary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  .facts {
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
  }

  .fact {
    display: flex;
    min-height: var(--row-height);
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-4);
  }

  .fact + .fact {
    border-top: 1px solid var(--stroke-divider);
  }

  .fact-label {
    width: 118px;
    flex: none;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .fact-value {
    display: flex;
    min-width: 0;
    flex: 1;
    flex-direction: column;
    color: var(--text-primary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  .fact-note {
    overflow: hidden;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .path {
    display: block;
    overflow: hidden;
    color: var(--text-primary);
    direction: rtl;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (forced-colors: active) {
    .activity {
      border-color: ButtonText;
    }

    .facts,
    .progress-panel {
      border-color: ButtonText;
      background: Canvas;
    }
  }
</style>
