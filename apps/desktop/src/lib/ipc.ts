import { invoke } from "@tauri-apps/api/core";

import type { AppInfo } from "./bindings";

export function appInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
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
