import { describe, expect, it } from "vitest";

import { isActivationKey, nextIndex } from "./controls";

describe("controls", () => {
  it("wraps arrow navigation", () => {
    expect(nextIndex(4, 0, "ArrowDown")).toBe(1);
    expect(nextIndex(4, 3, "ArrowDown")).toBe(0);
    expect(nextIndex(4, 0, "ArrowUp")).toBe(3);
    expect(nextIndex(4, 2, "ArrowUp")).toBe(1);
  });

  it("starts at the first item when nothing is active", () => {
    expect(nextIndex(3, -1, "ArrowDown")).toBe(0);
    expect(nextIndex(3, -1, "ArrowUp")).toBe(2);
  });

  it("handles Home, End and unknown keys", () => {
    expect(nextIndex(5, 2, "Home")).toBe(0);
    expect(nextIndex(5, 2, "End")).toBe(4);
    expect(nextIndex(5, 2, "a")).toBeNull();
    expect(nextIndex(0, 0, "ArrowDown")).toBeNull();
  });

  it("recognizes activation keys", () => {
    expect(isActivationKey(" ")).toBe(true);
    expect(isActivationKey("Enter")).toBe(true);
    expect(isActivationKey("Escape")).toBe(false);
  });
});
