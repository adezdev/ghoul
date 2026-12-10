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

export async function isMaximized(): Promise<boolean> {
  if (!isTauri()) {
    return false;
  }
  return getCurrentWindow().isMaximized();
}

export async function toggleMaximizeWindow(): Promise<void> {
  if (!isTauri()) {
    return;
  }
  const window = getCurrentWindow();
  if (await window.isMaximized()) {
    await window.unmaximize();
  } else {
    await window.maximize();
  }
}

export async function onWindowResized(
  handler: () => void,
): Promise<() => void> {
  if (!isTauri()) {
    return () => {};
  }
  return getCurrentWindow().onResized(() => {
    handler();
  });
}
