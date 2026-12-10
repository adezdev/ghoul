import packageInfo from "../../package.json";

import type {
  AppView,
  InstalledVersion,
  LaunchDone,
  LaunchProgress,
  LogView,
} from "./bindings";
import type { PageId } from "./actions";
import { demoLog, demoVersions } from "./demo";

// Presence of this marker in a release bundle means the fixture shipped.
export const FIXTURE_MARKER = "ghoul-ui-fixture-v1";

export interface FixtureState {
  view: AppView;
  versions: InstalledVersion[];
  log: LogView;
  page: PageId;
  launching: boolean;
  progress: LaunchProgress | null;
  throughput: number[];
}

export interface SplashFixture {
  view: AppView;
  progress: LaunchProgress | null;
  failure: string | null;
  done: LaunchDone | null;
  speed: number;
}

function params(): URLSearchParams | null {
  if (!__GHOUL_FIXTURE__ || typeof window === "undefined") {
    return null;
  }
  return new URLSearchParams(window.location.search);
}

function fixtureName(): string | null {
  return params()?.get("fixture") ?? null;
}

function fixtureTheme(): AppView["theme"] {
  const value = params()?.get("theme");
  return value === "light" || value === "high-contrast" ? value : "dark";
}

function fixturePage(fallback: PageId): PageId {
  const value = params()?.get("page");
  const pages: PageId[] = [
    "home",
    "client",
    "integrations",
    "appearance",
    "startup",
    "logs",
    "about",
  ];
  return pages.includes(value as PageId) ? (value as PageId) : fallback;
}

function baseView(): AppView {
  const now = Date.now();
  return {
    version: packageInfo.version,
    portableDir: "C:\\GhoulPortable",
    portable: true,
    channel: "LIVE",
    installDir: "C:\\GhoulPortable",
    defaultInstallDir: "C:\\GhoulPortable",
    installDirIsCustom: false,
    presence: true,
    presenceAvailable: true,
    activity: true,
    launchAtLogin: false,
    startInTray: true,
    protocolRegistered: false,
    logsDir: "C:\\GhoulPortable\\logs",
    theme: fixtureTheme(),
    density: "compact",
    accentPreference: "ghoul",
    accent: "#63C7E8",
    rail: "expanded",
    backdrop: "mica",
    mica: true,
    client: {
      installedVersion: "0.750.0.7502041",
      installedHash: "version-70bb79661b974de9",
    },
    session: { running: false, startedAt: 0, inGame: false, placeId: 0 },
    update: {
      status: "current",
      version: "0.750.0.7502041",
      checkedAt: now,
      error: null,
    },
    appUpdate: { status: "current", version: null, checkedAt: now, error: null },
  };
}

function idleState(): FixtureState {
  const view = baseView();
  return {
    view,
    versions: demoVersions(),
    log: demoLog(),
    page: fixturePage("home"),
    launching: false,
    progress: null,
    throughput: [],
  };
}

export function fixtureState(): FixtureState | null {
  const name = fixtureName();
  if (!name) {
    return null;
  }
  const state = idleState();
  switch (name) {
    case "home-running": {
      state.view.session = {
        running: true,
        startedAt: Date.now() - 23 * 60_000 - 41_000,
        inGame: true,
        placeId: 1818,
      };
      state.view.update = {
        status: "available",
        version: "0.751.0.7512042",
        checkedAt: Date.now() - 2 * 60_000,
        error: null,
      };
      state.page = "home";
      return state;
    }
    case "home-updating": {
      state.view.session = { running: false, startedAt: 0, inGame: false, placeId: 0 };
      state.view.update = {
        status: "available",
        version: "0.751.0.7512042",
        checkedAt: Date.now() - 2 * 60_000,
        error: null,
      };
      state.page = "home";
      state.launching = true;
      state.progress = {
        stage: "downloading",
        percent: 42,
        downloaded: 106_611_606,
        total: 253_838_299,
      };
      state.throughput = [1.4e6, 2.2e6, 1.8e6, 2.8e6, 2.1e6, 2.6e6, 2.3e6];
      return state;
    }
    case "home-empty": {
      state.view.client = { installedVersion: null, installedHash: null };
      state.view.update = {
        status: "idle",
        version: null,
        checkedAt: 0,
        error: null,
      };
      state.versions = [];
      state.page = "home";
      return state;
    }
    case "client-two": {
      state.page = "client";
      return state;
    }
    default: {
      state.page = fixturePage("home");
      return state;
    }
  }
}

export function splashFixture(): SplashFixture | null {
  const name = fixtureName();
  if (!name?.startsWith("splash")) {
    return null;
  }
  const view = baseView();
  view.update = {
    status: "available",
    version: "0.750.0.7502041",
    checkedAt: Date.now(),
    error: null,
  };
  if (name === "splash-error") {
    return {
      view,
      progress: null,
      failure:
        "The download stalled for 30 s at package 3 of 22. Check the connection and retry.",
      done: null,
      speed: 0,
    };
  }
  return {
    view,
    progress: {
      stage: "downloading",
      percent: 42,
      downloaded: 106_611_606,
      total: 253_838_299,
    },
    failure: null,
    done: null,
    speed: 2.4e6,
  };
}
