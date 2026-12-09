import { invoke } from "@tauri-apps/api/core";

import type { SettingsInput, SettingsView } from "./bindings";

export function settingsView(): Promise<SettingsView> {
  return invoke<SettingsView>("settings_view");
}

export function saveSettings(input: SettingsInput): Promise<SettingsView> {
  return invoke<SettingsView>("save_settings", { input });
}

export function play(): Promise<void> {
  return invoke("play");
}

export function quit(): Promise<void> {
  return invoke("quit");
}

export function splashReady(): Promise<void> {
  return invoke("splash_ready");
}
