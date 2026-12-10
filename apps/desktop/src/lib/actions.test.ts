import { describe, expect, it, vi } from "vitest";

import {
  actionList,
  createActions,
  fuzzyScore,
  rankedActions,
  type ActionContext,
} from "./actions";

function context(overrides: Partial<ActionContext> = {}): ActionContext {
  return {
    navigate: vi.fn(),
    openPalette: vi.fn(),
    launch: vi.fn(),
    checkUpdates: vi.fn(),
    checkAppUpdate: vi.fn(),
    openInstallFolder: vi.fn(),
    removeOldVersions: vi.fn(),
    openLogsFolder: vi.fn(),
    copyLog: vi.fn(),
    revealLog: vi.fn(),
    openDiscord: vi.fn(),
    quit: vi.fn(),
    isLaunching: () => false,
    oldVersionCount: () => 0,
    hasLog: () => false,
    hasLogPath: () => false,
    ...overrides,
  };
}

describe("action registry", () => {
  it("defines each action once with a matching id", () => {
    const actions = createActions(context());
    const entries = Object.entries(actions);
    expect(entries).toHaveLength(20);
    for (const [id, action] of entries) {
      expect(action.id).toBe(id);
    }
    expect(new Set(actionList(actions).map((action) => action.id)).size).toBe(20);
  });

  it("delegates client actions with the right flags", () => {
    const calls = context();
    const actions = createActions(calls);
    actions.launch.run();
    expect(calls.launch).toHaveBeenCalledWith(false, true);
    actions.repair.run();
    expect(calls.launch).toHaveBeenLastCalledWith(true, false);
    actions["repair-launch"].run();
    expect(calls.launch).toHaveBeenLastCalledWith(true, true);
  });

  it("disables launch actions while a launch runs", () => {
    const actions = createActions(context({ isLaunching: () => true }));
    expect(actions.launch.enabled()).toBe(false);
    expect(actions.repair.enabled()).toBe(false);
    expect(actions["check-updates"].enabled()).toBe(false);
    expect(actions["open-folder"].enabled()).toBe(true);
  });

  it("uses live state for conditional actions", () => {
    let old = 0;
    let log = false;
    const actions = createActions(
      context({
        oldVersionCount: () => old,
        hasLog: () => log,
        hasLogPath: () => log,
      }),
    );
    expect(actions["remove-old"].enabled()).toBe(false);
    expect(actions["copy-log"].enabled()).toBe(false);
    old = 2;
    log = true;
    expect(actions["remove-old"].enabled()).toBe(true);
    expect(actions["copy-log"].enabled()).toBe(true);
    expect(actions["reveal-log"].enabled()).toBe(true);
  });

  it("navigates from page actions", () => {
    const calls = context();
    const actions = createActions(calls);
    actions["go-logs"].run();
    expect(calls.navigate).toHaveBeenCalledWith("logs");
    actions["go-client"].run();
    expect(calls.navigate).toHaveBeenLastCalledWith("client");
    actions["go-appearance"].run();
    expect(calls.navigate).toHaveBeenLastCalledWith("appearance");
    expect(actions["go-home"].shortcut).toBe("Ctrl+1");
    expect(actions["go-client"].shortcut).toBe("Ctrl+2");
    expect(actions["go-client"].alternateShortcut).toBe("Ctrl+,");
    expect(actions["go-appearance"].shortcut).toBe("Ctrl+4");
    expect(actions["go-startup"].shortcut).toBe("Ctrl+5");
    expect(actions["go-logs"].shortcut).toBe("Ctrl+6");
    expect(actions["go-about"].shortcut).toBe("Ctrl+7");
  });
});

describe("fuzzy search", () => {
  it("matches characters in order and rejects misses", () => {
    expect(fuzzyScore("repair", "Repair client")).not.toBeNull();
    expect(fuzzyScore("rc", "Repair client")).not.toBeNull();
    expect(fuzzyScore("repair", "Remove old versions")).toBeNull();
    expect(fuzzyScore("zzz", "Repair client")).toBeNull();
    expect(fuzzyScore("", "Repair client")).toBe(0);
  });

  it("ranks only enabled actions and keeps order for an empty query", () => {
    const actions = createActions(context());
    const all = rankedActions(actionList(actions), "");
    expect(all.every((action) => action.enabled())).toBe(true);
    const found = rankedActions(actionList(actions), "discord");
    expect(found[0]?.id).toBe("open-discord");
  });
});
