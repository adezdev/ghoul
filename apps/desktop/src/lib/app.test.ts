import { describe, expect, it, vi } from "vitest";

import { AppStore, STALL_AFTER_MS } from "./app.svelte";
import { demoView } from "./demo";

const ipc = vi.hoisted(() => ({
  appView: vi.fn(),
  saveSettings: vi.fn(),
  setLinkRegistration: vi.fn(),
  play: vi.fn(),
  cancelLaunch: vi.fn(),
  retryLaunch: vi.fn(),
  checkUpdates: vi.fn(),
  checkAppUpdate: vi.fn(),
  installedVersions: vi.fn(),
  removeVersion: vi.fn(),
  removeOldVersions: vi.fn(),
  readLog: vi.fn(),
  openLogs: vi.fn(),
  splashReady: vi.fn(),
  refreshMaterial: vi.fn(),
  quit: vi.fn(),
}));

vi.mock("./ipc", () => ipc);

function store(): AppStore {
  const app = new AppStore();
  app.view = demoView();
  return app;
}

describe("install state", () => {
  it("shows a stall after 30 seconds without progress", async () => {
    vi.useFakeTimers();
    ipc.play.mockResolvedValueOnce(undefined);
    const app = store();
    await app.launch();
    expect(app.launching).toBe(true);
    expect(app.stalled).toBe(false);

    await vi.advanceTimersByTimeAsync(STALL_AFTER_MS - 1);
    expect(app.stalled).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(app.stalled).toBe(true);

    app.destroy();
    vi.useRealTimers();
  });

  it("surfaces a rejected play command", async () => {
    ipc.play.mockRejectedValueOnce("The install could not start.");
    const app = store();
    await app.launch();
    expect(app.launching).toBe(false);
    expect(app.stalled).toBe(false);
    expect(app.launchFailure).toBe("The install could not start.");
  });

  it("cancels an install in progress", async () => {
    ipc.play.mockResolvedValueOnce(undefined);
    ipc.cancelLaunch.mockResolvedValueOnce(undefined);
    const app = store();
    await app.launch();
    await app.cancel();
    expect(ipc.cancelLaunch).toHaveBeenCalledOnce();
    app.launching = false;
    await app.cancel();
    expect(ipc.cancelLaunch).toHaveBeenCalledOnce();
  });
});
