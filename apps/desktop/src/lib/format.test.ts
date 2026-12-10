import { describe, expect, it } from "vitest";

import {
  filterLines,
  formatBytes,
  formatDuration,
  formatRelative,
  formatSpeed,
  stageLabel,
} from "./format";

describe("stageLabel", () => {
  it("names every stage", () => {
    expect(stageLabel("resolving")).toBe("Checking for updates");
    expect(stageLabel("downloading")).toBe("Downloading");
    expect(stageLabel("finishing")).toBe("Installing");
    expect(stageLabel("starting")).toBe("Starting Roblox");
  });
});

describe("formatBytes", () => {
  it("formats zero and small sizes", () => {
    expect(formatBytes(0)).toBe("0 MB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");
  });

  it("formats large sizes", () => {
    expect(formatBytes(42 * 1024 * 1024)).toBe("42 MB");
    expect(formatBytes(2 * 1024 * 1024 * 1024)).toBe("2.0 GB");
  });
});

describe("formatSpeed", () => {
  it("uses megabytes per second", () => {
    expect(formatSpeed(0)).toBe("0 MB/s");
    expect(formatSpeed(2.5 * 1024 * 1024)).toBe("2.5 MB/s");
    expect(formatSpeed(20 * 1024 * 1024)).toBe("20 MB/s");
  });
});

describe("formatDuration", () => {
  it("formats a session timer", () => {
    expect(formatDuration(null, 0)).toBe("0:00");
    expect(formatDuration(1000, 66_000)).toBe("1:05");
    expect(formatDuration(0, 3_725_000)).toBe("1:02:05");
  });
});

describe("formatRelative", () => {
  it("uses short relative times", () => {
    const now = 10_000_000;
    expect(formatRelative(null, now)).toBe("Not checked");
    expect(formatRelative(now - 10_000, now)).toBe("Just now");
    expect(formatRelative(now - 120_000, now)).toBe("2 min ago");
    expect(formatRelative(now - 7_200_000, now)).toBe("2 h ago");
  });
});

describe("filterLines", () => {
  const lines = [
    "2026-12-10T10:00:00Z  INFO ghoul: started",
    "2026-12-10T10:00:01Z DEBUG ghoul: detail",
    "2026-12-10T10:00:02Z  WARN ghoul: careful",
  ];

  it("filters by level and text", () => {
    expect(filterLines(lines, "warn", "")).toHaveLength(1);
    expect(filterLines(lines, "all", "detail")).toHaveLength(1);
    expect(filterLines(lines, "info", "detail")).toHaveLength(0);
  });
});
