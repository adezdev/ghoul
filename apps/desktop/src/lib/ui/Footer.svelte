<script lang="ts">
  import type { Action, ActionId } from "../actions";
  import type { AppStore } from "../app.svelte";
  import Button from "./Button.svelte";
  import type { IconName } from "./Icon.svelte";
  import SplitButton from "./SplitButton.svelte";
  import StatusItem from "./StatusItem.svelte";

  let {
    app,
    actions,
  }: {
    app: AppStore;
    actions: Record<ActionId, Action>;
  } = $props();

  const view = $derived(app.view);
  const clientState = $derived(
    app.launching
      ? app.stalled
        ? "No progress"
        : app.progress?.stage === "starting"
          ? "Starting"
          : "Updating"
      : view?.session.running
        ? "Running"
        : "Idle",
  );
  const clientTone = $derived(
    clientState === "Running"
      ? "success"
      : clientState === "Idle"
        ? "neutral"
        : "caution",
  );
  const update = $derived(view?.update);
  const updateLabel = $derived.by(() => {
    switch (update?.status) {
      case "checking":
        return "Checking updates";
      case "available":
        return "Client update available";
      case "current":
        return "Client up to date";
      case "downloading":
      case "ready":
        return "Client update ready";
      case "failed":
        return "Update check failed";
      default:
        return "Client not checked";
    }
  });
  const updateTone = $derived(
    update?.status === "available"
      ? "caution"
      : update?.status === "failed"
        ? "critical"
        : update?.status === "current"
          ? "success"
          : "neutral",
  );
  const presenceLabel = $derived(
    !view?.presenceAvailable
      ? "Presence unavailable"
      : view.presence
        ? "Presence on"
        : "Presence off",
  );
  const presenceTone = $derived(
    view?.presence && view.presenceAvailable ? "success" : "neutral",
  );
  const launchLabel = $derived(
    app.launching ? "Installing" : app.installed ? "Launch" : "Install",
  );
  const launchIcon: IconName = $derived(app.installed ? "launch" : "install");
</script>

{#if view}
  <footer class="footer">
    <div class="status">
      <StatusItem
        label={`v${view.version}`}
        dot={false}
        title="About Ghoul"
        onclick={() => app.setPage("about")}
      />
      {#if view.appUpdate.status === "unpublished"}
        <StatusItem
          label="No updates published"
          title="Ghoul update status"
          onclick={() => app.setPage("about")}
        />
      {/if}
      <StatusItem
        label={view.channel}
        dot={false}
        title="Client channel"
        onclick={() => app.setPage("client")}
      />
      <StatusItem
        label={clientState}
        tone={clientTone}
        title="Client state"
        onclick={() => app.setPage("home")}
      />
      <StatusItem
        label={updateLabel}
        tone={updateTone}
        title="Client update state"
        onclick={() => app.setPage("home")}
      />
      <StatusItem
        label={presenceLabel}
        tone={presenceTone}
        title="Discord presence"
        onclick={() => app.setPage("integrations")}
      />
    </div>

    <div class="launch">
      {#if app.launching}
        <Button icon="close" onclick={() => void app.cancel()}>Cancel</Button>
      {:else}
        <SplitButton
          label={launchLabel}
          icon={launchIcon}
          shortcut={actions.launch.shortcut}
          disabled={!actions.launch.enabled()}
          onprimary={() => actions.launch.run()}
          options={[
            {
              id: "repair-launch",
              label: actions["repair-launch"].title,
              run: () => actions["repair-launch"].run(),
              disabled: !actions["repair-launch"].enabled(),
            },
          ]}
        />
      {/if}
    </div>
  </footer>
{/if}

<style>
  .footer {
    display: flex;
    height: var(--footer-height);
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: 0 var(--space-3) 0 var(--space-2);
    border-top: 1px solid var(--stroke-divider);
    background: var(--surface-base);
  }

  .status {
    display: flex;
    min-width: 0;
    align-items: center;
    gap: var(--space-1);
    overflow: hidden;
  }

  .launch {
    flex: none;
  }

  @media (forced-colors: active) {
    .footer {
      border-color: ButtonText;
      background: Canvas;
    }
  }
</style>
