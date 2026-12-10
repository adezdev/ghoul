import { isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath, openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";

export async function chooseFolder(
  defaultPath?: string,
): Promise<string | null> {
  if (!isTauri()) {
    return null;
  }
  const result = await open({
    directory: true,
    multiple: false,
    defaultPath,
  });
  return typeof result === "string" ? result : null;
}

export async function openFolder(path: string): Promise<void> {
  if (isTauri()) {
    await openPath(path);
  }
}

export async function revealItem(path: string): Promise<void> {
  if (isTauri()) {
    await revealItemInDir(path);
  }
}

export async function openLink(url: string): Promise<void> {
  if (isTauri()) {
    await openUrl(url);
    return;
  }
  window.open(url, "_blank", "noopener");
}
