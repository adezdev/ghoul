<script lang="ts">
  import Icon, { type IconName } from "./Icon.svelte";
  import Tooltip from "./Tooltip.svelte";

  let {
    label,
    icon,
    shortcut,
    collapsed,
    selected,
    onclick,
  }: {
    label: string;
    icon: IconName;
    shortcut?: string;
    collapsed: boolean;
    selected: boolean;
    onclick: () => void;
  } = $props();
</script>

<Tooltip text={label} {shortcut}>
  <button
    type="button"
    class="nav-item"
    class:collapsed
    class:selected
    aria-current={selected ? "page" : undefined}
    aria-label={collapsed ? label : undefined}
    {onclick}
  >
    <span class="pill" aria-hidden="true"></span>
    <Icon name={icon} size={16} />
    {#if !collapsed}
      <span class="label">{label}</span>
    {/if}
  </button>
</Tooltip>

<style>
  .nav-item {
    position: relative;
    display: flex;
    width: 100%;
    height: var(--nav-height);
    align-items: center;
    gap: var(--space-3);
    padding: 0 var(--space-3) 0 var(--space-4);
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
    text-align: left;
  }

  .nav-item:hover {
    background: var(--surface-subtle-hover);
    color: var(--text-primary);
  }

  .nav-item.selected {
    background: var(--surface-selected);
    color: var(--text-primary);
    font-weight: 600;
  }

  .nav-item.collapsed {
    justify-content: center;
    padding: 0;
  }

  .pill {
    position: absolute;
    left: var(--space-1);
    top: 50%;
    width: 3px;
    height: 16px;
    transform: translateY(-50%);
    border-radius: var(--radius-pill);
    background: transparent;
  }

  .nav-item.selected .pill {
    background: var(--accent);
  }

  .label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (forced-colors: active) {
    .nav-item.selected {
      background: Highlight;
      color: HighlightText;
    }

    .nav-item.selected .pill {
      background: HighlightText;
    }
  }
</style>
