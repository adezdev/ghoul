<script lang="ts">
  import { getContext, onDestroy, onMount, tick } from "svelte";

  import { CONTEXT, type AppContext } from "../context";
  import { filterLines, type LogLevel } from "../format";
  import Note from "../ui/Note.svelte";
  import Page from "../ui/Page.svelte";
  import Select from "../ui/Select.svelte";

  let { animate = false }: { animate?: boolean } = $props();

  const { app, actions } = getContext<AppContext>(CONTEXT);
  const commands = [
    actions["open-logs-folder"],
    actions["copy-log"],
    actions["reveal-log"],
  ];

  const levels = [
    { value: "all", label: "All levels" },
    { value: "debug", label: "Debug" },
    { value: "info", label: "Info" },
    { value: "warn", label: "Warning" },
    { value: "error", label: "Error" },
  ];

  let level = $state<LogLevel>("all");
  let query = $state("");
  let viewer: HTMLDivElement | undefined;
  let follow = $state(true);

  const filtered = $derived(
    filterLines(app.log?.lines ?? [], level, query),
  );

  $effect(() => {
    app.visibleLog = filtered;
  });

  $effect(() => {
    if (!viewer || !app.log || !follow) {
      return;
    }
    void app.log;
    void tick().then(() => {
      if (viewer && follow) {
        viewer.scrollTop = viewer.scrollHeight;
      }
    });
  });

  onMount(() => {
    void app.loadLog();
    const timer = setInterval(() => void app.loadLog(true), 2500);
    return () => clearInterval(timer);
  });

  onDestroy(() => {
    app.visibleLog = [];
  });

  function onscroll(): void {
    if (!viewer) {
      return;
    }
    follow =
      viewer.scrollHeight - viewer.scrollTop - viewer.clientHeight < 24;
  }
</script>

<Page title="Logs" actions={commands} {animate} fill>
  <div class="logs">
    <div class="toolbar">
      <Select
        options={levels}
        value={level}
        ariaLabel="Log level"
        onchange={(value) => (level = value as LogLevel)}
      />
      <input
        class="filter"
        type="search"
        placeholder="Filter text"
        aria-label="Filter log text"
        bind:value={query}
        spellcheck="false"
      />
      <span class="count mono">
        {filtered.length}
        {filtered.length === 1 ? "line" : "lines"}
      </span>
    </div>

    {#if app.log}
      <div class="path-row">
        <span class="path mono" title={app.log.path}>{app.log.path}</span>
        {#if app.log.truncated}
          <span class="truncated">Showing the end of the file.</span>
        {/if}
      </div>
    {/if}

    {#if app.logError}
      <Note>{app.logError}</Note>
    {:else if app.error}
      <Note>{app.error}</Note>
    {/if}
    {#if app.notice}
      <Note tone="success" role="status">{app.notice}</Note>
    {/if}

    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="viewer"
      bind:this={viewer}
      tabindex="0"
      aria-label="Current log"
      {onscroll}
    >
      {#if app.logLoading && !app.log}
        <p class="empty">Reading the log…</p>
      {:else if filtered.length === 0}
        <p class="empty">
          {app.log?.lines.length
            ? "No lines match the filter."
            : "No log entries yet."}
        </p>
      {:else}
        {#each filtered as line, index (index)}
          <div class="line">{line}</div>
        {/each}
      {/if}
    </div>
  </div>
</Page>

<style>
  .logs {
    display: flex;
    height: 100%;
    min-height: 0;
    flex-direction: column;
    gap: var(--space-2);
    padding-top: var(--space-1);
  }

  .toolbar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
  }

  .filter {
    width: 220px;
    height: var(--control-height);
    padding: 0 var(--space-3);
    border: 1px solid var(--stroke-control);
    border-radius: var(--radius-control);
    background: var(--surface-control);
    color: var(--text-primary);
    font-size: var(--text-body-size);
  }

  .filter::placeholder {
    color: var(--text-secondary);
  }

  .count {
    margin-left: auto;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
  }

  .path-row {
    display: flex;
    flex: none;
    align-items: baseline;
    gap: var(--space-3);
  }

  .path {
    min-width: 0;
    overflow: hidden;
    color: var(--text-secondary);
    direction: rtl;
    font-size: var(--text-caption-size);
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .truncated {
    flex: none;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
  }

  .viewer {
    min-height: 0;
    flex: 1;
    padding: var(--space-2) 0;
    overflow: auto;
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
    font-family: var(--font-mono);
    font-size: var(--mono-size);
    line-height: var(--mono-line);
    user-select: text;
  }

  .viewer:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }

  .line {
    padding: 0 var(--space-3);
    color: var(--text-primary);
    white-space: pre;
  }

  .line:hover {
    background: var(--surface-subtle-hover);
  }

  .empty {
    margin: 0;
    padding: var(--space-4);
    color: var(--text-secondary);
    font-family: var(--font-sans);
    font-size: var(--text-body-size);
  }

  @media (forced-colors: active) {
    .viewer {
      border-color: ButtonText;
      background: Canvas;
    }

    .filter {
      border-color: ButtonText;
    }
  }
</style>
