<script lang="ts">
  import { getContext } from "svelte";

  import { CONTEXT, type AppContext } from "../context";
  import Note from "../ui/Note.svelte";
  import Page from "../ui/Page.svelte";
  import Select from "../ui/Select.svelte";
  import SettingGroup from "../ui/SettingGroup.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import Switch from "../ui/Switch.svelte";

  let { animate = false }: { animate?: boolean } = $props();

  const { app } = getContext<AppContext>(CONTEXT);
  const view = $derived(app.view!);

  const themes = [
    { value: "system", label: "Use system setting" },
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
    { value: "high-contrast", label: "High contrast" },
  ];
  const densities = [
    { value: "compact", label: "Compact" },
    { value: "comfortable", label: "Comfortable" },
  ];

  function setTheme(value: string): void {
    if (
      value === "system" ||
      value === "light" ||
      value === "dark" ||
      value === "high-contrast"
    ) {
      void app.update({ theme: value });
    }
  }

  function setDensity(value: string): void {
    if (value === "compact" || value === "comfortable") {
      void app.update({ density: value });
    }
  }
</script>

<Page title="Startup" {animate}>
  <div class="stack">
    <SettingGroup title="At sign-in">
      <SettingRow
        id="setting-start-login"
        icon="startup"
        title="Start with Windows"
        description={view.portable
          ? "Portable mode does not change the sign-in entry."
          : "Start Ghoul when you sign in."}
        highlighted={app.highlightId === "setting-start-login"}
      >
        <Switch
          checked={view.launchAtLogin}
          labelId="setting-start-login-label"
          disabled={view.portable || app.saving}
          onchange={(launchAtLogin) => void app.update({ launchAtLogin })}
        />
      </SettingRow>

      <SettingRow
        id="setting-start-tray"
        icon="client"
        title="Start in the tray"
        description="A manual start opens only the tray icon. Game links still show the launch window."
        highlighted={app.highlightId === "setting-start-tray"}
      >
        <Switch
          checked={view.startInTray}
          labelId="setting-start-tray-label"
          disabled={app.saving}
          onchange={(startInTray) => void app.update({ startInTray })}
        />
      </SettingRow>
    </SettingGroup>

    <SettingGroup title="Links">
      <SettingRow
        id="setting-links"
        icon="external"
        title="Game links"
        description={view.portable
          ? "Portable mode leaves the system handler unchanged."
          : "Open roblox-player links with Ghoul."}
        highlighted={app.highlightId === "setting-links"}
      >
        <Switch
          checked={view.protocolRegistered}
          labelId="setting-links-label"
          disabled={view.portable || app.linkSaving}
          onchange={(enabled) => void app.setLinks(enabled)}
        />
      </SettingRow>
    </SettingGroup>

    <SettingGroup title="Appearance">
      <SettingRow
        id="setting-theme"
        icon="settings"
        title="Theme"
        description="Follow Windows until you choose a theme."
        highlighted={app.highlightId === "setting-theme"}
      >
        <Select
          options={themes}
          value={view.theme}
          labelId="setting-theme-label"
          disabled={app.saving}
          onchange={setTheme}
        />
      </SettingRow>

      <SettingRow
        id="setting-density"
        icon="settings"
        title="Density"
        description="Row height for lists and settings."
        highlighted={app.highlightId === "setting-density"}
      >
        <Select
          options={densities}
          value={view.density}
          labelId="setting-density-label"
          disabled={app.saving}
          onchange={setDensity}
        />
      </SettingRow>
    </SettingGroup>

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
</style>
