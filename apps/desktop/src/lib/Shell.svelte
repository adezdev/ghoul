<script lang="ts">
  import { onDestroy, onMount, setContext } from "svelte";

  import { actionList, createActions, type PageId } from "./actions";
  import { AppStore } from "./app.svelte";
  import { copyText } from "./clipboard";
  import { CONTEXT, type AppContext } from "./context";
  import { errorMessage } from "./errors";
  import { openFolder, openLink, revealItem } from "./open";
  import { quit as quitApp } from "./ipc";
  import About from "./pages/About.svelte";
  import Appearance from "./pages/Appearance.svelte";
  import Client from "./pages/Client.svelte";
  import Home from "./pages/Home.svelte";
  import Integrations from "./pages/Integrations.svelte";
  import Logs from "./pages/Logs.svelte";
  import Startup from "./pages/Startup.svelte";
  import Button from "./ui/Button.svelte";
  import Footer from "./ui/Footer.svelte";
  import NavRail from "./ui/NavRail.svelte";
  import Palette from "./ui/Palette.svelte";
  import ProgressBar from "./ui/ProgressBar.svelte";
  import Titlebar from "./ui/Titlebar.svelte";
  import { closeWindow } from "./window";

  const app = new AppStore();
  const pages: PageId[] = [
    "home",
    "client",
    "integrations",
    "appearance",
    "startup",
    "logs",
    "about",
  ];

  function report(cause: unknown, fallback: string): void {
    app.error = errorMessage(cause, fallback);
  }

  function copyVisibleLog(): void {
    const text = app.visibleLog.join("\n");
    if (text.length === 0) {
      app.error = "There are no visible log lines to copy.";
      return;
    }
    void copyText(text).then((copied) => {
      if (copied) {
        app.showNotice("Log copied.");
      } else {
        app.error = "The log could not be copied.";
      }
    });
  }

  const actions = createActions({
    navigate: (page) => app.setPage(page),
    openPalette: () => app.openPalette(),
    launch: (repair, startClient) => void app.launch(repair, startClient),
    checkUpdates: () => void app.checkClientUpdates(),
    checkAppUpdate: () => void app.checkAppUpdates(),
    openInstallFolder: () => {
      const view = app.view;
      if (view) {
        void openFolder(view.installDir).catch((cause) =>
          report(cause, "The install folder could not be opened."),
        );
      }
    },
    removeOldVersions: () => void app.removeOld(),
    openLogsFolder: () => {
      const view = app.view;
      if (view) {
        void openFolder(view.logsDir).catch((cause) =>
          report(cause, "The log folder could not be opened."),
        );
      }
    },
    copyLog: copyVisibleLog,
    revealLog: () => {
      const reveal = (path: string) => {
        void revealItem(path).catch((cause) =>
          report(cause, "The log file could not be shown."),
        );
      };
      const path = app.log?.path;
      if (path) {
        reveal(path);
      } else {
        void app.loadLog().then(() => {
          const next = app.log?.path;
          if (next) {
            reveal(next);
          }
        });
      }
    },
    openDiscord: () => {
      void openLink("https://discord.com/settings/game-activity").catch((cause) =>
        report(cause, "The Discord settings could not be opened."),
      );
    },
    quit: () => {
      if (app.view) {
        void quitApp().catch(console.error);
      }
    },
    isLaunching: () => app.launching,
    oldVersionCount: () => app.oldVersionCount,
    hasLog: () => app.visibleLog.length > 0,
    hasLogPath: () => Boolean(app.log?.path),
  });

  setContext<AppContext>(CONTEXT, {
    app,
    actions,
    go: (page) => app.setPage(page),
    openPalette: () => app.openPalette(),
    goSetting: (entry) => void app.goSetting(entry),
  });

  onMount(() => {
    void app.init();
  });

  onDestroy(() => app.destroy());

  function onkeydown(event: KeyboardEvent): void {
    if (!app.view) {
      return;
    }
    const ctrl = event.ctrlKey || event.metaKey;
    if (
      ctrl &&
      !event.altKey &&
      !event.shiftKey &&
      event.key.toLowerCase() === "k"
    ) {
      event.preventDefault();
      if (app.paletteOpen) {
        app.closePalette();
      } else {
        app.openPalette();
      }
      return;
    }
    if (app.paletteOpen) {
      if (event.key === "Escape") {
        event.preventDefault();
        app.closePalette();
      }
      return;
    }
    if (event.defaultPrevented) {
      return;
    }
    if (ctrl && !event.altKey && !event.shiftKey) {
      if (event.key === ",") {
        event.preventDefault();
        app.setPage("client");
        return;
      }
      const index = Number(event.key);
      if (Number.isInteger(index) && index >= 1 && index <= pages.length) {
        event.preventDefault();
        app.setPage(pages[index - 1]);
        return;
      }
      if (event.key.toLowerCase() === "l") {
        event.preventDefault();
        actions.launch.run();
        return;
      }
    }
    if (event.key === "F5") {
      event.preventDefault();
      actions["check-updates"].run();
    }
  }

  function retryBoot(): void {
    app.bootError = null;
    app.booting = true;
    void app.init();
  }
</script>

<svelte:window {onkeydown} />

{#if app.view}
  <div class="window">
    <Titlebar
      portableDir={app.view.portableDir}
      onsearch={() => app.openPalette()}
    />

    <div class="body">
      <NavRail
        page={app.page}
        collapsed={app.navCollapsed}
        {actions}
        ontoggle={() => app.toggleNav()}
        onnavigate={(page) => app.setPage(page)}
      />
      <main class="content">
        {#if app.page === "home"}
          <Home animate={app.hasNavigated} />
        {:else if app.page === "client"}
          <Client animate={app.hasNavigated} />
        {:else if app.page === "integrations"}
          <Integrations animate={app.hasNavigated} />
        {:else if app.page === "appearance"}
          <Appearance animate={app.hasNavigated} />
        {:else if app.page === "startup"}
          <Startup animate={app.hasNavigated} />
        {:else if app.page === "logs"}
          <Logs animate={app.hasNavigated} />
        {:else if app.page === "about"}
          <About animate={app.hasNavigated} />
        {/if}
      </main>
    </div>

    <Footer {app} {actions} />

    <Palette
      open={app.paletteOpen}
      actions={actionList(actions)}
      onclose={() => app.closePalette()}
      onaction={(action) => {
        app.closePalette();
        action.run();
      }}
      onsetting={(entry) => void app.goSetting(entry)}
    />
  </div>
{:else}
  <div class="window">
    <Titlebar
      mode="splash"
      onclose={() => void closeWindow()}
    />
    <div class="boot">
      {#if app.bootError}
        <div class="boot-error">
          <h1>Ghoul could not start</h1>
          <p role="alert">{app.bootError}</p>
          <Button onclick={retryBoot}>Retry</Button>
        </div>
      {:else}
        <ProgressBar indeterminate label="Starting Ghoul" />
      {/if}
    </div>
  </div>
{/if}

<style>
  .body {
    display: flex;
    min-height: 0;
    flex: 1;
  }

  .content {
    min-width: 0;
    flex: 1;
    overflow: hidden;
  }

  .boot {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    padding: var(--space-8);
  }

  .boot :global(.track) {
    width: 180px;
  }

  .boot-error {
    display: flex;
    max-width: 420px;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .boot-error h1 {
    margin: 0;
    color: var(--text-primary);
    font-size: var(--text-subtitle-size);
    font-weight: 600;
    line-height: var(--text-subtitle-line);
  }

  .boot-error p {
    margin: 0 0 var(--space-2);
    color: var(--text-secondary);
    font-size: var(--text-body-size);
    line-height: var(--text-body-line);
  }

  @media (forced-colors: active) {
    .content {
      background: Canvas;
    }
  }
</style>
