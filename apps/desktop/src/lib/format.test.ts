import { describe, expect, it } from "vitest";

import { formatBytes, stageLabel } from "./format";

describe("stageLabel", () => {
  it("names every stage", () => {
    expect(stageLabel("resolving")).toBe("Checking for updates");
    expect(stageLabel("downloading")).toBe("Downloading the client");
    expect(stageLabel("finishing")).toBe("Installing the client");
    expect(stageLabel("starting")).toBe("Starting the client");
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
