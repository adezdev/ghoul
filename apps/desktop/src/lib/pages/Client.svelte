<script lang="ts">
  import { getContext } from "svelte";

  import type { InstalledVersion } from "../bindings";
  import { CONTEXT, type AppContext } from "../context";
  import { errorMessage } from "../errors";
  import { formatBytes, formatDateTime } from "../format";
  import { chooseFolder } from "../open";
  import Button from "../ui/Button.svelte";
  import Note from "../ui/Note.svelte";
  import Page from "../ui/Page.svelte";
  import Select from "../ui/Select.svelte";
  import SettingGroup from "../ui/SettingGroup.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import Table, { type TableRow } from "../ui/Table.svelte";
  import Tooltip from "../ui/Tooltip.svelte";

  let { animate = false }: { animate?: boolean } = $props();

  const { app, actions } = getContext<AppContext>(CONTEXT);
  const view = $derived(app.view!);
  const commands = [
    actions.repair,
    actions["remove-old"],
    actions["open-folder"],
  ];

  const knownChannels = [
    { value: "LIVE", label: "LIVE" },
    { value: "zcanary", label: "Canary" },
    { value: "zintegration", label: "Integration" },
    { value: "znext", label: "Next" },
  ];
  const channelOptions = $derived(
    knownChannels.some((option) => option.value === view.channel)
      ? knownChannels
      : [...knownChannels, { value: view.channel, label: view.channel }],
  );

  let pendingDir = $state<string | null | undefined>(undefined);
  let choosing = $state(false);

  const effectiveDir = $derived(
    pendingDir === undefined
      ? view.installDir
      : (pendingDir ?? view.defaultInstallDir),
  );

  let sortKey = $state("installed");
  let sortDirection = $state<"asc" | "desc">("desc");

  const sorted = $derived.by((): InstalledVersion[] => {
    const factor = sortDirection === "asc" ? 1 : -1;
    return [...app.versions].sort((left, right) => {
      let result = 0;
      switch (sortKey) {
        case "version":
          result = left.version.localeCompare(right.version, undefined, {
            numeric: true,
          });
          break;
        case "channel":
          result = (left.channel ?? "").localeCompare(right.channel ?? "");
          break;
        case "bytes":
          result = left.bytes - right.bytes;
          break;
        default:
          result = (left.installedAt ?? 0) - (right.installedAt ?? 0);
          break;
      }
      return result * factor;
    });
  });

  const rows = $derived(
    sorted.map(
      (version): TableRow => ({
        id: version.hash,
        cells: {
          version: version.current
            ? `${version.version} · current`
            : version.version,
          channel: version.channel ?? "Not recorded",
          size: formatBytes(version.bytes),
          installed: formatDateTime(version.installedAt),
          hash: version.hash,
        },
      }),
    ),
  );

  const totalBytes = $derived(
    app.versions.reduce((sum, version) => sum + version.bytes, 0),
  );

  function onsort(key: string): void {
    if (sortKey === key) {
      sortDirection = sortDirection === "asc" ? "desc" : "asc";
    } else {
      sortKey = key;
      sortDirection = key === "installed" ? "desc" : "asc";
    }
  }

  async function browse(): Promise<void> {
    choosing = true;
    app.error = null;
    try {
      const folder = await chooseFolder(effectiveDir);
      if (folder) {
        pendingDir = folder;
      }
    } catch (cause) {
      app.error = errorMessage(cause, "The folder picker could not be opened.");
    } finally {
      choosing = false;
    }
  }

  async function applyDir(): Promise<void> {
    const target = pendingDir;
    if (target === undefined) {
      return;
    }
    const saved = await app.update({ installDir: target });
    if (saved) {
      pendingDir = undefined;
      app.showNotice("Install location updated.");
    }
  }
</script>

<Page title="Client" actions={commands} {animate}>
  <div class="stack">
    <SettingGroup title="Installation">
      <SettingRow
        id="setting-channel"
        icon="install"
        title="Update channel"
        description="The Roblox client version channel."
        highlighted={app.highlightId === "setting-channel"}
      >
        <Select
          options={channelOptions}
          value={view.channel}
          labelId="setting-channel-label"
          disabled={app.saving}
          onchange={(channel) => void app.update({ channel })}
        />
      </SettingRow>

      <SettingRow
        id="setting-install-dir"
        icon="folder"
        title="Install location"
        highlighted={app.highlightId === "setting-install-dir"}
      >
        <span class="path mono" title={effectiveDir}>{effectiveDir}</span>
        <Button
          variant="subtle"
          size="small"
          icon="folder"
          disabled={choosing || app.saving}
          onclick={() => void browse()}
        >
          Browse
        </Button>
        {#if view.installDirIsCustom}
          <Button
            variant="subtle"
            size="small"
            disabled={app.saving}
            onclick={() => (pendingDir = null)}
          >
            Default
          </Button>
        {/if}
      </SettingRow>
    </SettingGroup>

    {#if pendingDir !== undefined}
      <div class="confirm" role="group" aria-label="Confirm install location">
        <div class="confirm-text">
          <span>
            {pendingDir === null
              ? "Use the default folder for new installs?"
              : "Use this folder for new installs?"}
          </span>
          <span class="confirm-path mono" title={effectiveDir}>
            {effectiveDir}
          </span>
          <span class="confirm-note">
            Existing client files stay where they are.
          </span>
        </div>
        <div class="confirm-actions">
          <Button variant="subtle" size="small" onclick={() => (pendingDir = undefined)}>
            Cancel
          </Button>
          <Button
            size="small"
            disabled={app.saving}
            onclick={() => void applyDir()}
          >
            {pendingDir === null ? "Use default" : "Use folder"}
          </Button>
        </div>
      </div>
    {/if}

    {#if app.notice}
      <Note tone="success" role="status">{app.notice}</Note>
    {/if}
    {#if app.error}
      <Note>{app.error}</Note>
    {/if}
    {#if app.versionsError}
      <Note>{app.versionsError}</Note>
    {/if}

    <section class="versions" aria-labelledby="versions-heading">
      <div class="section-head">
        <h2 id="versions-heading">Installed versions</h2>
        <span class="summary mono">
          {app.versions.length}
          {app.versions.length === 1 ? "version" : "versions"}
          · {formatBytes(totalBytes)}
        </span>
      </div>
      <Table
        columns={[
          { key: "version", label: "Version", mono: true },
          { key: "channel", label: "Channel" },
          { key: "size", label: "Size", align: "end", mono: true },
          { key: "installed", label: "Installed" },
        ]}
        {rows}
        {sortKey}
        {sortDirection}
        {onsort}
        caption="Installed client versions"
      >
        {#snippet actions(row: TableRow)}
          <Tooltip
            text={row.cells.version?.includes("· current")
              ? "The current version cannot be removed."
              : "Remove this version"}
          >
            <Button
              variant="subtle"
              size="small"
              icon="remove"
              ariaLabel={`Remove version ${row.cells.version}`}
              disabled={row.cells.version?.includes("· current")}
              onclick={() => {
                const version = app.versions.find(
                  (item) => item.hash === row.cells.hash,
                );
                if (version) {
                  void app.removeOne(version.hash, version.version);
                }
              }}
            />
          </Tooltip>
        {/snippet}
        {#snippet empty()}
          {app.versionsLoading
            ? "Reading installed versions…"
            : "No client is installed. Use Install in the footer to download it."}
        {/snippet}
      </Table>
    </section>
  </div>
</Page>

<style>
  .stack {
    display: flex;
    max-width: 760px;
    flex-direction: column;
    gap: var(--space-4);
    padding-top: var(--space-2);
  }

  .path {
    display: block;
    min-width: 0;
    overflow: hidden;
    color: var(--text-secondary);
    direction: rtl;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .confirm {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
  }

  .confirm-text {
    display: flex;
    min-width: 0;
    flex-direction: column;
    gap: 2px;
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  .confirm-path {
    overflow: hidden;
    color: var(--text-primary);
    direction: rtl;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .confirm-note {
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .confirm-actions {
    display: flex;
    flex: none;
    gap: var(--space-2);
  }

  .section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-4);
    margin-bottom: var(--space-2);
  }

  h2 {
    margin: 0;
    color: var(--text-primary);
    font-size: var(--text-body-size);
    font-weight: 600;
    line-height: var(--text-body-line);
  }

  .summary {
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  @media (forced-colors: active) {
    .confirm {
      border-color: ButtonText;
      background: Canvas;
    }
  }
</style>
