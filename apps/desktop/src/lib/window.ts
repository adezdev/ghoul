import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export async function minimizeWindow(): Promise<void> {
  if (isTauri()) {
    await getCurrentWindow().minimize();
  }
}

export async function closeWindow(): Promise<void> {
  if (isTauri()) {
    await getCurrentWindow().close();
  }
}
