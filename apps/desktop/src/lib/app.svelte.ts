import { isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { tick } from "svelte";

import type {
  AppView,
  InstalledVersion,
  LaunchDone,
  LaunchFailure,
  LaunchProgress,
  LogView,
  SettingsInput,
} from "./bindings";
import type { PageId } from "./actions";
import { errorMessage } from "./errors";
import {
  appView,
  cancelLaunch,
  checkAppUpdate,
  checkUpdates,
  installedVersions,
  play as playClient,
  readLog,
  removeOldVersions,
  removeVersion,
  saveSettings,
  setLinkRegistration,
} from "./ipc";
import type { SettingEntry } from "./settings";
import { applyAppearance } from "./theme";
import { refreshMaterial } from "./ipc";

export type SettingsPatch = Partial<SettingsInput>;

// How long an install may run without new bytes before the UI asks for a cancel.
export const STALL_AFTER_MS = 30_000;

export class AppStore {
  view = $state<AppView | null>(null);
  booting = $state(true);
  bootError = $state<string | null>(null);
  page = $state<PageId>("home");
  hasNavigated = $state(false);
  paletteOpen = $state(false);
  navCollapsed = $state(false);
  saving = $state(false);
  linkSaving = $state(false);
  error = $state<string | null>(null);
  notice = $state<string | null>(null);
  versions = $state<InstalledVersion[]>([]);
  versionsLoading = $state(false);
  versionsError = $state<string | null>(null);
  log = $state<LogView | null>(null);
  visibleLog = $state<string[]>([]);
  logLoading = $state(false);
  logError = $state<string | null>(null);
  launching = $state(false);
  stalled = $state(false);
  progress = $state<LaunchProgress | null>(null);
  launchFailure = $state<string | null>(null);
  throughput = $state<number[]>([]);
  highlightId = $state<string | null>(null);

  private unlisteners: UnlistenFn[] = [];
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;
  private highlightTimer: ReturnType<typeof setTimeout> | undefined;
  private watchdogTimer: ReturnType<typeof setInterval> | undefined;
  private lastProgressAt: number | null = null;
  private progressKey = "";
  private lastSample: { bytes: number; at: number } | null = null;

  get installed(): boolean {
    return Boolean(this.view?.client.installedVersion);
  }

  get oldVersionCount(): number {
    return Math.max(0, this.versions.length - 1);
  }

  async init(): Promise<void> {
    if (__GHOUL_FIXTURE__) {
      const fixture = await import("./fixture");
      const state = fixture.fixtureState();
      if (state) {
        this.view = state.view;
        this.versions = state.versions;
        this.log = state.log;
        this.page = state.page;
        this.navCollapsed = state.view.rail === "collapsed";
        this.launching = state.launching;
        this.progress = state.progress;
        this.throughput = state.throughput;
        applyAppearance(state.view);
        this.booting = false;
        return;
      }
    }

    if (!isTauri()) {
      if (import.meta.env.DEV) {
        const demo = await import("./demo");
        this.view = demo.demoView();
        this.navCollapsed = this.view.rail === "collapsed";
        this.versions = demo.demoVersions();
        this.log = demo.demoLog();
        applyAppearance(this.view);
        const initial = demo.previewPage();
        if (initial && isPage(initial)) {
          this.page = initial;
        }
        if (demo.previewUpdating()) {
          this.launching = true;
          this.progress = {
            stage: "downloading",
            percent: 42,
            downloaded: 12 * 1024 * 1024,
            total: 29 * 1024 * 1024,
          };
          this.throughput = [1.4e6, 2.2e6, 1.8e6, 2.8e6, 2.1e6, 2.6e6, 2.3e6];
        }
        this.booting = false;
        return;
      }
      this.bootError =
        "This page runs only inside the Ghoul desktop application.";
      this.booting = false;
      return;
    }

    try {
      await this.refreshView();
      await this.bindEvents();
    } catch (cause) {
      this.bootError = errorMessage(
        cause,
        "The application state could not be read.",
      );
    } finally {
      this.booting = false;
    }
  }

  destroy(): void {
    for (const unlisten of this.unlisteners) {
      unlisten();
    }
    this.unlisteners = [];
    clearTimeout(this.noticeTimer);
    clearTimeout(this.highlightTimer);
    this.stopWatchdog();
  }

  private async bindEvents(): Promise<void> {
    const on = async <T>(name: string, handler: (payload: T) => void) => {
      this.unlisteners.push(
        await listen<T>(name, (event) => {
          handler(event.payload);
        }),
      );
    };

    await on<void>("app:changed", () => {
      void this.refreshView();
    });
    await on<LaunchProgress>("launch:progress", (progress) => {
      this.launching = true;
      this.launchFailure = null;
      this.progress = progress;
      this.sampleThroughput(progress);
      const key = `${progress.stage}:${progress.downloaded}:${progress.total}`;
      if (key !== this.progressKey) {
        this.progressKey = key;
        this.lastProgressAt = Date.now();
        this.stalled = false;
      }
    });
    await on<LaunchFailure>("launch:error", (failure) => {
      this.launching = false;
      this.launchFailure = failure.message;
      this.progress = null;
      this.stopWatchdog();
    });
    await on<LaunchDone>("launch:done", (done) => {
      this.launching = false;
      this.progress = null;
      this.stopWatchdog();
      if (!done.started) {
        this.showNotice(`Client ${done.version} is ready.`);
      }
      void this.refreshView();
    });
    await on<void>("launch:cancelled", () => {
      this.launching = false;
      this.progress = null;
      this.throughput = [];
      this.lastSample = null;
      this.stopWatchdog();
    });
    await on<string>("navigate", (page) => {
      if (isPage(page)) {
        this.setPage(page);
      }
    });

    if (typeof window.matchMedia === "function") {
      const media = window.matchMedia("(prefers-color-scheme: light)");
      const listener = () => {
        if (this.view && this.view.theme === "system") {
          applyAppearance(this.view);
          void refreshMaterial().catch(() => undefined);
          void this.refreshView();
        }
      };
      media.addEventListener("change", listener);
      this.unlisteners.push(() => media.removeEventListener("change", listener));
    }
  }

  async refreshView(): Promise<void> {
    if (!isTauri()) {
      return;
    }
    try {
      const next = await appView();
      const previous = this.view;
      this.view = next;
      this.navCollapsed = next.rail === "collapsed";
      applyAppearance(next);
      if (previous && previous.theme !== next.theme) {
        void refreshMaterial().catch(() => undefined);
      }
      if (this.page === "client" && !this.versionsLoading) {
        void this.loadVersions();
      }
    } catch (cause) {
      this.error = errorMessage(cause, "The application state could not be read.");
    }
  }

  async loadVersions(): Promise<void> {
    if (!isTauri()) {
      return;
    }
    this.versionsLoading = true;
    this.versionsError = null;
    try {
      this.versions = await installedVersions();
    } catch (cause) {
      this.versionsError = errorMessage(
        cause,
        "The installed versions could not be read.",
      );
    } finally {
      this.versionsLoading = false;
    }
  }

  async loadLog(silent = false): Promise<void> {
    if (__GHOUL_FIXTURE__ && this.log) {
      return;
    }
    if (!isTauri()) {
      return;
    }
    if (!silent) {
      this.logLoading = true;
    }
    this.logError = null;
    try {
      this.log = await readLog();
    } catch (cause) {
      this.logError = errorMessage(cause, "The log could not be read.");
    } finally {
      this.logLoading = false;
    }
  }

  setPage(page: PageId): void {
    if (this.page === page) {
      this.paletteOpen = false;
      return;
    }
    this.page = page;
    this.hasNavigated = true;
    this.paletteOpen = false;
    this.error = null;
    if (page === "client") {
      void this.loadVersions();
    }
    if (page === "logs") {
      void this.loadLog();
    }
  }

  toggleNav(): void {
    if (this.saving) {
      return;
    }
    const previous = this.navCollapsed;
    this.navCollapsed = !previous;
    if (!isTauri()) {
      return;
    }
    void this.update({
      rail: this.navCollapsed ? "collapsed" : "expanded",
    }).then((saved) => {
      if (!saved) {
        this.navCollapsed = previous;
      }
    });
  }

  openPalette(): void {
    this.paletteOpen = true;
  }

  closePalette(): void {
    this.paletteOpen = false;
  }

  async goSetting(entry: SettingEntry): Promise<void> {
    this.paletteOpen = false;
    this.page = entry.page;
    this.hasNavigated = true;
    if (entry.page === "client") {
      void this.loadVersions();
    }
    if (entry.page === "logs") {
      void this.loadLog();
    }
    this.highlightId = entry.id;
    clearTimeout(this.highlightTimer);
    await tick();
    document.getElementById(entry.id)?.scrollIntoView({ block: "center" });
    this.highlightTimer = setTimeout(() => {
      if (this.highlightId === entry.id) {
        this.highlightId = null;
      }
    }, 1200);
  }

  async update(patch: SettingsPatch): Promise<boolean> {
    const view = this.view;
    if (!view || this.saving) {
      return false;
    }
    this.saving = true;
    this.error = null;
    try {
      const next = await saveSettings(inputFrom(view, patch));
      this.view = next;
      this.navCollapsed = next.rail === "collapsed";
      applyAppearance(next);
      if (view.theme !== next.theme) {
        void refreshMaterial().catch(() => undefined);
      }
      return true;
    } catch (cause) {
      this.error = errorMessage(cause, "The settings could not be saved.");
      await this.refreshView();
      return false;
    } finally {
      this.saving = false;
    }
  }

  async setLinks(enabled: boolean): Promise<void> {
    if (this.linkSaving) {
      return;
    }
    this.linkSaving = true;
    this.error = null;
    try {
      this.view = await setLinkRegistration(enabled);
      applyAppearance(this.view);
    } catch (cause) {
      this.error = errorMessage(
        cause,
        "The game link registration could not be changed.",
      );
    } finally {
      this.linkSaving = false;
    }
  }

  async launch(repair = false, startClient = true): Promise<void> {
    if (this.launching) {
      return;
    }
    this.launching = true;
    this.launchFailure = null;
    this.progress = null;
    this.stalled = false;
    this.progressKey = "";
    this.throughput = [];
    this.lastSample = null;
    this.startWatchdog();
    try {
      await playClient(repair, startClient);
    } catch (cause) {
      this.launching = false;
      this.progress = null;
      this.stopWatchdog();
      this.launchFailure = errorMessage(cause, "The launch could not start.");
    }
  }

  async cancel(): Promise<void> {
    if (!this.launching) {
      return;
    }
    try {
      await cancelLaunch();
    } catch (cause) {
      this.error = errorMessage(cause, "The launch could not be cancelled.");
    }
  }

  async checkClientUpdates(): Promise<void> {
    this.error = null;
    try {
      await checkUpdates();
    } catch (cause) {
      this.error = errorMessage(cause, "The update check could not start.");
    }
  }

  async checkAppUpdates(): Promise<void> {
    this.error = null;
    try {
      await checkAppUpdate();
    } catch (cause) {
      this.error = errorMessage(cause, "The update check could not start.");
    }
  }

  async removeOne(hash: string, version: string): Promise<void> {
    this.versionsError = null;
    try {
      await removeVersion(hash);
      this.showNotice(`Removed ${version}.`);
      await this.loadVersions();
      await this.refreshView();
    } catch (cause) {
      this.versionsError = errorMessage(
        cause,
        "The version could not be removed.",
      );
    }
  }

  async removeOld(): Promise<void> {
    this.versionsError = null;
    try {
      const removed = await removeOldVersions();
      this.showNotice(
        removed === 1
          ? "Removed 1 old version."
          : `Removed ${removed} old versions.`,
      );
      await this.loadVersions();
      await this.refreshView();
    } catch (cause) {
      this.versionsError = errorMessage(
        cause,
        "The old versions could not be removed.",
      );
    }
  }

  showNotice(message: string): void {
    this.notice = message;
    clearTimeout(this.noticeTimer);
    this.noticeTimer = setTimeout(() => {
      this.notice = null;
    }, 2500);
  }

  private sampleThroughput(progress: LaunchProgress): void {
    if (progress.stage !== "downloading" || progress.downloaded <= 0) {
      return;
    }
    if (this.lastSample && this.lastSample.bytes === progress.downloaded) {
      return;
    }
    const now = Date.now();
    if (this.lastSample) {
      const seconds = (now - this.lastSample.at) / 1000;
      const bytes = progress.downloaded - this.lastSample.bytes;
      if (seconds > 0 && bytes > 0) {
        this.throughput = [
          ...this.throughput.slice(-23),
          bytes / seconds,
        ];
      }
    }
    this.lastSample = { bytes: progress.downloaded, at: now };
  }

  private startWatchdog(): void {
    this.stopWatchdog();
    this.lastProgressAt = Date.now();
    this.watchdogTimer = setInterval(() => {
      if (!this.launching) {
        return;
      }
      const last = this.lastProgressAt ?? Date.now();
      this.stalled = Date.now() - last >= STALL_AFTER_MS;
    }, 1000);
  }

  private stopWatchdog(): void {
    clearInterval(this.watchdogTimer);
    this.watchdogTimer = undefined;
    this.stalled = false;
  }
}

function inputFrom(view: AppView, patch: SettingsPatch): SettingsInput {
  return {
    installDir:
      "installDir" in patch
        ? (patch.installDir ?? null)
        : view.installDirIsCustom
          ? view.installDir
          : null,
    channel: patch.channel ?? view.channel,
    presence: patch.presence ?? view.presence,
    activity: patch.activity ?? view.activity,
    launchAtLogin: patch.launchAtLogin ?? view.launchAtLogin,
    startInTray: patch.startInTray ?? view.startInTray,
    theme: patch.theme ?? view.theme,
    density: patch.density ?? view.density,
    accent: patch.accent ?? view.accentPreference,
    rail: patch.rail ?? view.rail,
  };
}

function isPage(value: string): value is PageId {
  return (
    value === "home" ||
    value === "client" ||
    value === "integrations" ||
    value === "appearance" ||
    value === "startup" ||
    value === "logs" ||
    value === "about"
  );
}
