<script lang="ts">
  import type { Action, ActionId, PageId } from "../actions";
  import Icon, { type IconName } from "./Icon.svelte";
  import NavItem from "./NavItem.svelte";
  import Tooltip from "./Tooltip.svelte";

  let {
    page,
    collapsed,
    actions,
    ontoggle,
    onnavigate,
  }: {
    page: PageId;
    collapsed: boolean;
    actions: Record<ActionId, Action>;
    ontoggle: () => void;
    onnavigate: (page: PageId) => void;
  } = $props();

  const items: { page: PageId; label: string; action: ActionId; icon: IconName }[] = [
    { page: "home", label: "Home", action: "go-home", icon: "home" },
    { page: "client", label: "Client", action: "go-client", icon: "client" },
    {
      page: "integrations",
      label: "Integrations",
      action: "go-integrations",
      icon: "integrations",
    },
    {
      page: "appearance",
      label: "Appearance",
      action: "go-appearance",
      icon: "appearance",
    },
    { page: "startup", label: "Startup", action: "go-startup", icon: "startup" },
    { page: "logs", label: "Logs", action: "go-logs", icon: "logs" },
  ];
</script>

<aside class="rail" class:collapsed aria-label="Navigation">
  <div class="top">
    <Tooltip text={collapsed ? "Expand navigation" : "Collapse navigation"}>
      <button
        type="button"
        class="toggle"
        aria-label={collapsed ? "Expand navigation" : "Collapse navigation"}
        aria-expanded={!collapsed}
        onclick={ontoggle}
      >
        <Icon name="menu" size={16} />
      </button>
    </Tooltip>
  </div>

  <nav class="items">
    {#each items as item (item.page)}
      <NavItem
        label={item.label}
        icon={item.icon}
        shortcut={actions[item.action].shortcut}
        {collapsed}
        selected={page === item.page}
        onclick={() => onnavigate(item.page)}
      />
    {/each}
  </nav>

  <div class="bottom">
    <NavItem
      label="About"
      icon="about"
      shortcut={actions["go-about"].shortcut}
      {collapsed}
      selected={page === "about"}
      onclick={() => onnavigate("about")}
    />
  </div>
</aside>

<style>
  .rail {
    display: flex;
    width: var(--rail-width);
    flex: none;
    flex-direction: column;
    padding: var(--space-1) var(--space-2) var(--space-2);
    border-right: 1px solid var(--stroke-divider);
    background: var(--surface-layer);
  }

  .rail.collapsed {
    width: var(--rail-width-collapsed);
  }

  .top {
    display: flex;
    height: var(--nav-height);
    flex: none;
    align-items: center;
    padding: 0 var(--space-2);
  }

  .toggle {
    display: inline-flex;
    width: 32px;
    height: 32px;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
  }

  .toggle:hover {
    background: var(--surface-subtle-hover);
    color: var(--text-primary);
  }

  .items {
    display: flex;
    min-height: 0;
    flex: 1;
    flex-direction: column;
    gap: 2px;
  }

  .bottom {
    flex: none;
    padding-top: var(--space-2);
    border-top: 1px solid var(--stroke-divider);
  }

  @media (forced-colors: active) {
    .rail {
      border-color: ButtonText;
      background: Canvas;
    }
  }
</style>
