<script lang="ts">
  import { getContext } from "svelte";

  import { CONTEXT, type AppContext } from "../context";
  import Note from "../ui/Note.svelte";
  import Page from "../ui/Page.svelte";
  import Select from "../ui/Select.svelte";
  import SettingGroup from "../ui/SettingGroup.svelte";
  import SettingRow from "../ui/SettingRow.svelte";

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
  const accents = [
    { value: "ghoul", label: "Ghoul" },
    { value: "windows", label: "Windows" },
  ];
  const rails = [
    { value: "expanded", label: "Expanded" },
    { value: "collapsed", label: "Collapsed" },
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

  function setAccent(value: string): void {
    if (value === "ghoul" || value === "windows") {
      void app.update({ accent: value });
    }
  }

  function setRail(value: string): void {
    if (value === "expanded" || value === "collapsed") {
      void app.update({ rail: value });
    }
  }
</script>

<Page title="Appearance" {animate}>
  <div class="stack">
    <SettingGroup title="Theme">
      <SettingRow
        id="setting-theme"
        icon="appearance"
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
        icon="appearance"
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

    <SettingGroup title="Color and layout">
      <SettingRow
        id="setting-accent"
        icon="appearance"
        title="Accent"
        description="Ghoul uses the ghost cyan. Windows follows your system accent."
        highlighted={app.highlightId === "setting-accent"}
      >
        <Select
          options={accents}
          value={view.accentPreference}
          labelId="setting-accent-label"
          disabled={app.saving}
          onchange={setAccent}
        />
      </SettingRow>

      <SettingRow
        id="setting-rail"
        icon="appearance"
        title="Navigation rail"
        description="Show labels, or icons only. The toggle above the rail changes it too."
        highlighted={app.highlightId === "setting-rail"}
      >
        <Select
          options={rails}
          value={view.rail}
          labelId="setting-rail-label"
          disabled={app.saving}
          onchange={setRail}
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
