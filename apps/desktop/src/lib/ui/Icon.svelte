<script module lang="ts">
  import IconAbout from "~icons/fluent/info-24-regular";
  import IconAppearance from "~icons/fluent/paint-brush-24-regular";
  import IconChannel from "~icons/fluent/arrow-swap-24-regular";
  import IconColor from "~icons/fluent/color-24-regular";
  import IconDensity from "~icons/fluent/text-density-24-regular";
  import IconLink from "~icons/fluent/link-24-regular";
  import IconPerson from "~icons/fluent/person-24-regular";
  import IconPulse from "~icons/fluent/pulse-24-regular";
  import IconRail from "~icons/fluent/panel-left-24-regular";
  import IconTheme from "~icons/fluent/dark-theme-24-regular";
  import IconTray from "~icons/fluent/arrow-minimize-24-regular";
  import IconWindows from "~icons/fluent/window-new-24-regular";
  import IconCheck from "~icons/fluent/checkmark-24-regular";
  import IconChevronDown from "~icons/fluent/chevron-down-24-regular";
  import IconChevronRight from "~icons/fluent/chevron-right-24-regular";
  import IconChevronUp from "~icons/fluent/chevron-up-24-regular";
  import IconClient from "~icons/fluent/window-24-regular";
  import IconClose from "~icons/fluent/dismiss-24-regular";
  import IconCopy from "~icons/fluent/copy-24-regular";
  import IconExternal from "~icons/fluent/arrow-up-right-24-regular";
  import IconFolder from "~icons/fluent/folder-open-24-regular";
  import IconHome from "~icons/fluent/home-24-regular";
  import IconInfo from "~icons/fluent/info-24-regular";
  import IconInstall from "~icons/fluent/arrow-download-24-regular";
  import IconIntegrations from "~icons/fluent/plug-connected-24-regular";
  import IconLaunch from "~icons/fluent/play-24-filled";
  import IconLogs from "~icons/fluent/document-text-24-regular";
  import IconMaximize from "~icons/fluent/square-24-regular";
  import IconMenu from "~icons/fluent/navigation-24-regular";
  import IconMinimize from "~icons/fluent/subtract-24-regular";
  import IconRefresh from "~icons/fluent/arrow-clockwise-24-regular";
  import IconRemove from "~icons/fluent/delete-24-regular";
  import IconRepair from "~icons/fluent/wrench-24-regular";
  import IconRestore from "~icons/fluent/square-multiple-24-regular";
  import IconSearch from "~icons/fluent/search-24-regular";
  import IconSettings from "~icons/fluent/settings-24-regular";
  import IconSort from "~icons/fluent/arrow-sort-24-regular";
  import IconStartup from "~icons/fluent/power-24-regular";

  const icons = {
    about: IconAbout,
    appearance: IconAppearance,
    channel: IconChannel,
    check: IconCheck,
    chevronDown: IconChevronDown,
    chevronRight: IconChevronRight,
    chevronUp: IconChevronUp,
    client: IconClient,
    close: IconClose,
    color: IconColor,
    copy: IconCopy,
    density: IconDensity,
    external: IconExternal,
    folder: IconFolder,
    home: IconHome,
    info: IconInfo,
    install: IconInstall,
    integrations: IconIntegrations,
    launch: IconLaunch,
    license: IconLogs,
    link: IconLink,
    logs: IconLogs,
    maximize: IconMaximize,
    menu: IconMenu,
    minimize: IconMinimize,
    person: IconPerson,
    pulse: IconPulse,
    rail: IconRail,
    refresh: IconRefresh,
    remove: IconRemove,
    repair: IconRepair,
    restore: IconRestore,
    search: IconSearch,
    settings: IconSettings,
    sort: IconSort,
    startup: IconStartup,
    theme: IconTheme,
    tray: IconTray,
    windows: IconWindows,
  } as const;

  export type IconName = keyof typeof icons;
</script>

<script lang="ts">
  let {
    name,
    size = 16,
  }: {
    name: IconName;
    size?: number;
  } = $props();
</script>

<span class="icon" style={`--icon-size:${size}px`} aria-hidden="true">
  {#if name in icons}
    {@const Component = icons[name]}
    <Component width={size} height={size} />
  {/if}
</span>

<style>
  .icon {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: var(--icon-size, 16px);
    height: var(--icon-size, 16px);
    color: currentColor;
  }

  .icon :global(svg) {
    display: block;
  }
</style>
