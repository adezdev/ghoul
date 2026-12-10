import type { IconName } from "./ui/Icon.svelte";

export type PageId =
  | "home"
  | "client"
  | "integrations"
  | "appearance"
  | "startup"
  | "logs"
  | "about";

export type ActionCategory = "Page" | "Client" | "Logs" | "Application";

export interface Action {
  id: ActionId;
  title: string;
  detail?: string;
  category: ActionCategory;
  icon: IconName;
  shortcut?: string;
  alternateShortcut?: string;
  enabled: () => boolean;
  run: () => void;
}

export type ActionId =
  | "launch"
  | "repair"
  | "repair-launch"
  | "check-updates"
  | "check-app-update"
  | "open-folder"
  | "remove-old"
  | "open-logs-folder"
  | "copy-log"
  | "reveal-log"
  | "open-palette"
  | "open-discord"
  | "quit"
  | "go-home"
  | "go-client"
  | "go-integrations"
  | "go-appearance"
  | "go-startup"
  | "go-logs"
  | "go-about";

export interface ActionContext {
  navigate: (page: PageId) => void;
  openPalette: () => void;
  launch: (repair: boolean, startClient: boolean) => void;
  checkUpdates: () => void;
  checkAppUpdate: () => void;
  openInstallFolder: () => void;
  removeOldVersions: () => void;
  openLogsFolder: () => void;
  copyLog: () => void;
  revealLog: () => void;
  openDiscord: () => void;
  quit: () => void;
  isLaunching: () => boolean;
  oldVersionCount: () => number;
  hasLog: () => boolean;
  hasLogPath: () => boolean;
}

const ALWAYS = () => true;

export function createActions(context: ActionContext): Record<ActionId, Action> {
  return {
    launch: {
      id: "launch",
      title: "Launch client",
      detail: "Install the current version, then start Roblox.",
      category: "Client",
      icon: "launch",
      shortcut: "Ctrl+L",
      enabled: () => !context.isLaunching(),
      run: () => context.launch(false, true),
    },
    repair: {
      id: "repair",
      title: "Repair client",
      detail: "Remove the current client files and install them again.",
      category: "Client",
      icon: "repair",
      enabled: () => !context.isLaunching(),
      run: () => context.launch(true, false),
    },
    "repair-launch": {
      id: "repair-launch",
      title: "Repair and launch",
      detail: "Reinstall the current client, then start Roblox.",
      category: "Client",
      icon: "repair",
      enabled: () => !context.isLaunching(),
      run: () => context.launch(true, true),
    },
    "check-updates": {
      id: "check-updates",
      title: "Check for updates",
      detail: "Ask Roblox for the current client version.",
      category: "Client",
      icon: "refresh",
      shortcut: "F5",
      enabled: () => !context.isLaunching(),
      run: () => context.checkUpdates(),
    },
    "check-app-update": {
      id: "check-app-update",
      title: "Check for Ghoul updates",
      detail: "Ask GitHub for a newer Ghoul release.",
      category: "Application",
      icon: "refresh",
      enabled: ALWAYS,
      run: () => context.checkAppUpdate(),
    },
    "open-folder": {
      id: "open-folder",
      title: "Open install folder",
      category: "Client",
      icon: "folder",
      enabled: ALWAYS,
      run: () => context.openInstallFolder(),
    },
    "remove-old": {
      id: "remove-old",
      title: "Remove old versions",
      category: "Client",
      icon: "remove",
      enabled: () => context.oldVersionCount() > 0,
      run: () => context.removeOldVersions(),
    },
    "open-logs-folder": {
      id: "open-logs-folder",
      title: "Open log folder",
      category: "Logs",
      icon: "folder",
      enabled: ALWAYS,
      run: () => context.openLogsFolder(),
    },
    "copy-log": {
      id: "copy-log",
      title: "Copy visible log",
      category: "Logs",
      icon: "copy",
      enabled: () => context.hasLog(),
      run: () => context.copyLog(),
    },
    "reveal-log": {
      id: "reveal-log",
      title: "Reveal log file",
      category: "Logs",
      icon: "external",
      enabled: () => context.hasLogPath(),
      run: () => context.revealLog(),
    },
    "open-palette": {
      id: "open-palette",
      title: "Open command palette",
      category: "Application",
      icon: "search",
      shortcut: "Ctrl+K",
      enabled: ALWAYS,
      run: () => context.openPalette(),
    },
    "open-discord": {
      id: "open-discord",
      title: "Open Discord activity settings",
      category: "Application",
      icon: "external",
      enabled: ALWAYS,
      run: () => context.openDiscord(),
    },
    quit: {
      id: "quit",
      title: "Quit Ghoul",
      category: "Application",
      icon: "close",
      enabled: ALWAYS,
      run: () => context.quit(),
    },
    "go-home": {
      id: "go-home",
      title: "Go to Home",
      category: "Page",
      icon: "home",
      shortcut: "Ctrl+1",
      enabled: ALWAYS,
      run: () => context.navigate("home"),
    },
    "go-client": {
      id: "go-client",
      title: "Go to Client",
      category: "Page",
      icon: "client",
      shortcut: "Ctrl+2",
      alternateShortcut: "Ctrl+,",
      enabled: ALWAYS,
      run: () => context.navigate("client"),
    },
    "go-integrations": {
      id: "go-integrations",
      title: "Go to Integrations",
      category: "Page",
      icon: "integrations",
      shortcut: "Ctrl+3",
      enabled: ALWAYS,
      run: () => context.navigate("integrations"),
    },
    "go-appearance": {
      id: "go-appearance",
      title: "Go to Appearance",
      category: "Page",
      icon: "appearance",
      shortcut: "Ctrl+4",
      enabled: ALWAYS,
      run: () => context.navigate("appearance"),
    },
    "go-startup": {
      id: "go-startup",
      title: "Go to Startup",
      category: "Page",
      icon: "startup",
      shortcut: "Ctrl+5",
      enabled: ALWAYS,
      run: () => context.navigate("startup"),
    },
    "go-logs": {
      id: "go-logs",
      title: "Go to Logs",
      category: "Page",
      icon: "logs",
      shortcut: "Ctrl+6",
      enabled: ALWAYS,
      run: () => context.navigate("logs"),
    },
    "go-about": {
      id: "go-about",
      title: "Go to About",
      category: "Page",
      icon: "about",
      shortcut: "Ctrl+7",
      enabled: ALWAYS,
      run: () => context.navigate("about"),
    },
  };
}

export function actionList(
  actions: Record<ActionId, Action>,
): Action[] {
  return Object.values(actions);
}

export function fuzzyScore(query: string, text: string): number | null {
  const needle = query.trim().toLowerCase();
  const haystack = text.toLowerCase();
  if (needle.length === 0) {
    return 0;
  }
  let score = 0;
  let position = 0;
  let previous = -2;
  for (const character of needle) {
    const found = haystack.indexOf(character, position);
    if (found === -1) {
      return null;
    }
    score += 1;
    if (found === previous + 1) {
      score += 4;
    }
    if (found === 0 || /[\s\-_/]/.test(haystack[found - 1] ?? "")) {
      score += 3;
    }
    score -= Math.min(found - position, 4) * 0.1;
    previous = found;
    position = found + 1;
  }
  return score;
}

export function rankedActions(actions: Action[], query: string): Action[] {
  const text = query.trim();
  if (!text) {
    return actions.filter((action) => action.enabled());
  }
  return actions
    .filter((action) => action.enabled())
    .map((action) => ({
      action,
      score: fuzzyScore(text, `${action.title} ${action.detail ?? ""}`),
    }))
    .filter(
      (entry): entry is { action: Action; score: number } =>
        entry.score !== null,
    )
    .sort((left, right) => right.score - left.score)
    .map((entry) => entry.action);
}

export function shortcutFor(
  actions: Record<ActionId, Action>,
  id: ActionId,
): string | undefined {
  return actions[id].shortcut;
}
