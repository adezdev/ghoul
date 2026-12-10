<script lang="ts">
  import { getContext } from "svelte";

  import { CONTEXT, type AppContext } from "../context";
  import { errorMessage } from "../errors";
  import { formatRelative } from "../format";
  import { openLink } from "../open";
  import Button from "../ui/Button.svelte";
  import Note from "../ui/Note.svelte";
  import Page from "../ui/Page.svelte";
  import SettingGroup from "../ui/SettingGroup.svelte";
  import SettingRow from "../ui/SettingRow.svelte";

  let { animate = false }: { animate?: boolean } = $props();

  const { app, actions } = getContext<AppContext>(CONTEXT);
  const view = $derived(app.view!);

  const shortcuts = [
    { label: "Command palette", keys: "Ctrl+K" },
    { label: "Home", keys: "Ctrl+1" },
    { label: "Client", keys: "Ctrl+2 / Ctrl+," },
    { label: "Integrations", keys: "Ctrl+3" },
    { label: "Appearance", keys: "Ctrl+4" },
    { label: "Startup", keys: "Ctrl+5" },
    { label: "Logs", keys: "Ctrl+6" },
    { label: "About", keys: "Ctrl+7" },
    { label: "Launch client", keys: "Ctrl+L" },
    { label: "Check for updates", keys: "F5" },
    { label: "Close palette or flyout", keys: "Esc" },
  ];

  const materialText = $derived.by(() => {
    switch (view.backdrop) {
      case "mica":
        return "Mica samples the desktop wallpaper.";
      case "acrylic":
        return "Mica is unavailable, so Acrylic is applied.";
      default:
        return "Solid surfaces. Windows transparency effects may be off.";
    }
  });

  const update = $derived(view.appUpdate);
  const updateText = $derived.by(() => {
    switch (update.status) {
      case "checking":
        return "Checking for a newer release.";
      case "unpublished":
        return "No updates published";
      case "available":
        return `Version ${update.version ?? ""} is available. It installs on the next start.`;
      case "downloading":
        return "Downloading the new version.";
      case "ready":
        return "Ready to install on the next start.";
      case "current":
        return `Up to date. Checked ${formatRelative(update.checkedAt).toLowerCase()}.`;
      case "failed":
        return update.error ?? "The update check failed.";
      default:
        return "Not checked since this start.";
    }
  });

  function open(url: string): void {
    void openLink(url).catch((cause) => {
      app.error = errorMessage(cause, "The link could not be opened.");
    });
  }
</script>

<Page title="About" {animate}>
  <div class="stack">
    <SettingGroup title="Application">
      <SettingRow id="about-version" icon="about" title="Version">
        <span class="value mono">{view.version}</span>
      </SettingRow>
      <SettingRow
        id="about-backdrop"
        icon="theme"
        title="Window material"
        description={materialText}
      >
        <span class="value mono">{view.backdrop}</span>
      </SettingRow>
      <SettingRow id="about-update" icon="refresh" title="Updates" description={updateText}>
        <Button
          variant="subtle"
          size="small"
          icon="refresh"
          disabled={update.status === "checking"}
          onclick={() => actions["check-app-update"].run()}
        >
          Check
        </Button>
      </SettingRow>
      <SettingRow
        id="about-license"
        icon="license"
        title="License"
        description="MIT or Apache-2.0, at your choice."
      >
        <Button
          variant="subtle"
          size="small"
          onclick={() => open("https://github.com/adezdev/ghoul/blob/main/LICENSE-MIT")}
        >
          MIT
        </Button>
        <Button
          variant="subtle"
          size="small"
          onclick={() => open("https://github.com/adezdev/ghoul/blob/main/LICENSE-APACHE")}
        >
          Apache-2.0
        </Button>
      </SettingRow>
      <SettingRow
        id="about-project"
        icon="external"
        title="Project"
        description="Source code and issue tracker."
      >
        <Button
          variant="subtle"
          size="small"
          icon="external"
          onclick={() => open("https://github.com/adezdev/ghoul")}
        >
          Source
        </Button>
        <Button
          variant="subtle"
          size="small"
          icon="external"
          onclick={() => open("https://github.com/adezdev/ghoul/issues")}
        >
          Issues
        </Button>
      </SettingRow>
    </SettingGroup>

    <SettingGroup title="Keyboard">
      {#each shortcuts as shortcut (shortcut.keys)}
        <div class="shortcut">
          <span>{shortcut.label}</span>
          <kbd>{shortcut.keys}</kbd>
        </div>
      {/each}
    </SettingGroup>

    <section class="notice" aria-labelledby="notice-heading">
      <h2 id="notice-heading">Notice</h2>
      <p>
        Ghoul is unofficial and is not affiliated with, endorsed by, or
        sponsored by Roblox Corporation. Roblox is a trademark of Roblox
        Corporation.
      </p>
    </section>

    {#if app.error}
      <Note>{app.error}</Note>
    {/if}
    {#if app.notice}
      <Note tone="success" role="status">{app.notice}</Note>
    {/if}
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

  .value {
    color: var(--text-secondary);
  }

  .shortcut {
    display: flex;
    min-height: var(--row-height);
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: 0 var(--space-4);
    color: var(--text-primary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  .shortcut + .shortcut {
    border-top: 1px solid var(--stroke-divider);
  }

  kbd {
    padding: 1px var(--space-2);
    border: 1px solid var(--stroke-control);
    border-radius: var(--radius-control);
    color: var(--text-secondary);
    font-family: var(--font-mono);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .notice {
    padding: var(--space-4);
    border: 1px solid var(--stroke-divider);
    border-radius: var(--radius-window);
    background: var(--surface-layer);
  }

  h2 {
    margin: 0 0 var(--space-2);
    color: var(--text-primary);
    font-size: var(--text-body-size);
    font-weight: 600;
    line-height: var(--text-body-line);
  }

  .notice p {
    margin: 0;
    color: var(--text-secondary);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  @media (forced-colors: active) {
    .notice,
    .shortcut + .shortcut {
      border-color: ButtonText;
      background: Canvas;
    }
  }
</style>
