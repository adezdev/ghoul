<script lang="ts">
  import { getContext } from "svelte";

  import { CONTEXT, type AppContext } from "../context";
  import Note from "../ui/Note.svelte";
  import Page from "../ui/Page.svelte";
  import SettingExpander from "../ui/SettingExpander.svelte";
  import SettingGroup from "../ui/SettingGroup.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import Switch from "../ui/Switch.svelte";

  let { animate = false }: { animate?: boolean } = $props();

  const { app, actions } = getContext<AppContext>(CONTEXT);
  const view = $derived(app.view!);
  const commands = [actions["open-discord"]];

  const presenceDescription = $derived.by(() => {
    if (!view.presenceAvailable) {
      return "Presence is not available in this build.";
    }
    if (!view.activity) {
      return "Turn on game activity first.";
    }
    return "Show the current place as your Discord activity.";
  });
</script>

<Page title="Integrations" actions={commands} {animate}>
  <div class="stack">
    <SettingGroup title="Discord">
      <SettingRow
        id="setting-presence"
        icon="integrations"
        title="Discord presence"
        description={presenceDescription}
        highlighted={app.highlightId === "setting-presence"}
      >
        <Switch
          checked={view.presence}
          labelId="setting-presence-label"
          disabled={!view.presenceAvailable || !view.activity || app.saving}
          onchange={(presence) => void app.update({ presence })}
        />
      </SettingRow>
    </SettingGroup>

    <SettingExpander
      icon="settings"
      title="Activity tracking"
      description="Session state from the local client log."
      open
    >
      <SettingRow
        id="setting-activity"
        icon="logs"
        title="Track game activity"
        description="Reads the local client log. It never leaves this computer."
        highlighted={app.highlightId === "setting-activity"}
      >
        <Switch
          checked={view.activity}
          labelId="setting-activity-label"
          disabled={app.saving || app.launching}
          onchange={(activity) => {
            if (!activity && view.presence) {
              void app.update({ activity, presence: false });
            } else {
              void app.update({ activity });
            }
          }}
        />
      </SettingRow>
    </SettingExpander>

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
