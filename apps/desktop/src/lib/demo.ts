import packageInfo from "../../package.json";
import type { AppView, InstalledVersion, LogView } from "./bindings";

const now = Date.now();
const minute = 60_000;

function previewParams(): URLSearchParams | null {
  return typeof window === "undefined"
    ? null
    : new URLSearchParams(window.location.search);
}

export function previewPage(): string | null {
  return previewParams()?.get("page") ?? null;
}

export function previewUpdating(): boolean {
  return previewParams()?.get("state") === "updating";
}

function previewTheme(): AppView["theme"] {
  const value = previewParams()?.get("theme");
  if (value === "light" || value === "dark" || value === "high-contrast") {
    return value;
  }
  return "dark";
}

function previewDensity(): AppView["density"] {
  return previewParams()?.get("density") === "comfortable"
    ? "comfortable"
    : "compact";
}

function previewEmpty(): boolean {
  return previewParams()?.get("state") === "empty";
}

export function demoView(): AppView {
  const empty = previewEmpty();
  return {
    version: packageInfo.version,
    portableDir: "C:\\GhoulTest\\debug",
    portable: true,
    channel: "LIVE",
    installDir: "C:\\GhoulTest\\debug",
    defaultInstallDir: "C:\\GhoulTest\\debug",
    installDirIsCustom: false,
    presence: true,
    presenceAvailable: true,
    activity: true,
    launchAtLogin: false,
    startInTray: true,
    protocolRegistered: false,
    logsDir: "C:\\GhoulTest\\debug\\logs",
    theme: previewTheme(),
    density: previewDensity(),
    accentPreference: "ghoul",
    accent: "#63C7E8",
    rail: "expanded",
    backdrop: "mica",
    mica: true,
    client: empty
      ? { installedVersion: null, installedHash: null }
      : {
          installedVersion: "0.750.0.7502041",
          installedHash: "version-70bb79661b974de9",
        },
    session: empty
      ? { running: false, startedAt: 0, inGame: false, placeId: 0 }
      : {
          running: true,
          startedAt: now - 23 * minute - 41_000,
          inGame: true,
          placeId: 1818,
        },
    update: empty
      ? { status: "idle", version: null, checkedAt: 0, error: null }
      : {
          status: "available",
          version: "0.751.0.7512042",
          checkedAt: now - 2 * minute,
          error: null,
        },
    appUpdate: {
      status: "current",
      version: null,
      checkedAt: now - 5 * minute,
      error: null,
    },
  };
}

export function demoVersions(): InstalledVersion[] {
  if (previewEmpty()) {
    return [];
  }
  return [
    {
      version: "0.750.0.7502041",
      hash: "version-70bb79661b974de9",
      channel: "LIVE",
      bytes: 2_284_862_208,
      installedAt: now - 26 * 60 * minute,
      current: true,
    },
    {
      version: "0.749.0.7491832",
      hash: "version-5e2a1d8b4f9c3a70",
      channel: "LIVE",
      bytes: 2_198_732_800,
      installedAt: now - 9 * 24 * 60 * minute,
      current: false,
    },
  ];
}

export function demoLog(): LogView {
  const time = (seconds: number) =>
    new Date(now - 120_000 + seconds * 1000).toISOString();
  return {
    path: "C:\\GhoulTest\\debug\\logs\\ghoul.log.2026-12-10",
    truncated: true,
    lines: [
      `${time(0)}  INFO ghoul: Ghoul starting version="${packageInfo.version}" portable=true`,
      `${time(1)}  INFO ghoul_desktop::updates: update check finished version="${packageInfo.version}"`,
      `${time(2)}  INFO ghoul_desktop::presence: connected to Discord IPC`,
      `${time(3)} DEBUG ghoul_activity::tail: opened client log 0.750.0.7502041_20261210T184402Z_Player_7A3E1_last.log`,
      `${time(4)}  INFO ghoul_activity::event: joined place 1818`,
      `${time(5)} DEBUG ghoul_desktop::state: saved settings path="C:\\GhoulTest\\debug\\settings.toml"`,
      `${time(6)}  WARN ghoul_desktop::updates: update check timed out`,
      `${time(7)}  INFO ghoul_desktop::client_update: client version check finished version="0.751.0.7512042" current=false`,
      `${time(8)} DEBUG ghoul_platform::appearance: accent color #63C7E8`,
      `${time(9)}  INFO ghoul_desktop::launch: client started version="0.750.0.7502041"`,
    ],
  };
}
