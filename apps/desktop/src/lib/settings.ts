import type { PageId } from "./actions";

export interface SettingEntry {
  id: string;
  title: string;
  description: string;
  page: PageId;
  keywords: string[];
}

export const SETTINGS: SettingEntry[] = [
  {
    id: "setting-channel",
    title: "Update channel",
    description: "LIVE is the public client.",
    page: "client",
    keywords: ["channel", "live", "canary", "integration"],
  },
  {
    id: "setting-install-dir",
    title: "Install location",
    description: "The folder that holds installed client versions.",
    page: "client",
    keywords: ["folder", "path", "storage", "directory"],
  },
  {
    id: "setting-presence",
    title: "Discord presence",
    description: "Show the current game in Discord.",
    page: "integrations",
    keywords: ["discord", "rich presence", "status"],
  },
  {
    id: "setting-activity",
    title: "Game activity",
    description: "Read the local client log for the current place and session.",
    page: "integrations",
    keywords: ["activity", "session", "timer", "log"],
  },
  {
    id: "setting-start-login",
    title: "Start with Windows",
    description: "Start Ghoul when you sign in.",
    page: "startup",
    keywords: ["login", "startup", "sign in", "automatic"],
  },
  {
    id: "setting-start-tray",
    title: "Start in the tray",
    description: "A manual start shows only the tray icon.",
    page: "startup",
    keywords: ["tray", "minimized", "startup"],
  },
  {
    id: "setting-links",
    title: "Game links",
    description: "Open roblox-player links with Ghoul.",
    page: "startup",
    keywords: ["protocol", "links", "roblox-player", "handler"],
  },
  {
    id: "setting-theme",
    title: "Theme",
    description: "Follow Windows, or use Light, Dark or High contrast.",
    page: "appearance",
    keywords: ["appearance", "color", "dark", "light", "contrast", "mode"],
  },
  {
    id: "setting-density",
    title: "Density",
    description: "Compact or standard Fluent row heights.",
    page: "appearance",
    keywords: ["appearance", "rows", "compact", "comfortable", "spacing"],
  },
  {
    id: "setting-accent",
    title: "Accent",
    description: "Use the Ghoul accent or follow the Windows accent.",
    page: "appearance",
    keywords: ["appearance", "color", "windows", "ghoul", "cyan"],
  },
  {
    id: "setting-rail",
    title: "Navigation rail",
    description: "Show the rail labels or icons only.",
    page: "appearance",
    keywords: ["appearance", "sidebar", "collapsed", "expanded", "nav"],
  },
];

export function searchSettings(query: string): SettingEntry[] {
  const text = query.trim().toLowerCase();
  if (!text) {
    return SETTINGS;
  }
  return SETTINGS.filter((entry) =>
    `${entry.title} ${entry.description} ${entry.keywords.join(" ")}`
      .toLowerCase()
      .includes(text),
  );
}

export function settingById(id: string): SettingEntry | undefined {
  return SETTINGS.find((entry) => entry.id === id);
}
