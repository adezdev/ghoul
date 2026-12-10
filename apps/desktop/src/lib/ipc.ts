import { invoke } from "@tauri-apps/api/core";

import type {
  AppView,
  InstalledVersion,
  LogView,
  SettingsInput,
} from "./bindings";

export function appView(): Promise<AppView> {
  return invoke<AppView>("app_view");
}

export function saveSettings(input: SettingsInput): Promise<AppView> {
  return invoke<AppView>("save_settings", { input });
}

export function setLinkRegistration(enabled: boolean): Promise<AppView> {
  return invoke<AppView>("set_link_registration", { enabled });
}

export function play(repair = false, startClient = true): Promise<void> {
  return invoke("play", { repair, startClient });
}

export function cancelLaunch(): Promise<void> {
  return invoke("cancel_launch");
}

export function retryLaunch(): Promise<void> {
  return invoke("retry_launch");
}

export function checkUpdates(): Promise<void> {
  return invoke("check_updates");
}

export function checkAppUpdate(): Promise<void> {
  return invoke("check_app_update");
}

export function installedVersions(): Promise<InstalledVersion[]> {
  return invoke<InstalledVersion[]>("installed_versions");
}

export function removeVersion(hash: string): Promise<void> {
  return invoke("remove_version", { hash });
}

export function removeOldVersions(): Promise<number> {
  return invoke<number>("remove_old_versions");
}

export function readLog(): Promise<LogView> {
  return invoke<LogView>("read_log");
}

export function openLogs(): Promise<void> {
  return invoke("open_logs");
}

export function splashReady(): Promise<void> {
  return invoke("splash_ready");
}

export function refreshMaterial(): Promise<void> {
  return invoke("refresh_material");
}

export function quit(): Promise<void> {
  return invoke("quit");
}
