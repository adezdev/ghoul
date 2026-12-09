import { describe, expect, it } from "vitest";

import { isAbsoluteWindowsPath } from "./paths";

describe("isAbsoluteWindowsPath", () => {
  it("accepts drive and UNC paths", () => {
    expect(isAbsoluteWindowsPath("D:\\Games\\Ghoul")).toBe(true);
    expect(isAbsoluteWindowsPath("C:/Ghoul")).toBe(true);
    expect(isAbsoluteWindowsPath("\\\\server\\share\\Ghoul")).toBe(true);
  });

  it("rejects relative and incomplete paths", () => {
    expect(isAbsoluteWindowsPath("Games\\Ghoul")).toBe(false);
    expect(isAbsoluteWindowsPath("C:Ghoul")).toBe(false);
    expect(isAbsoluteWindowsPath("\\\\server")).toBe(false);
    expect(isAbsoluteWindowsPath("/unix/path")).toBe(false);
    expect(isAbsoluteWindowsPath("")).toBe(false);
  });
});
