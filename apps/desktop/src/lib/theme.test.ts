import { describe, expect, it } from "vitest";

import {
  contrast,
  parseColor,
  readableAccent,
  resolveTheme,
} from "./theme";

describe("theme", () => {
  it("resolves the system preference", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("high-contrast", false)).toBe("high-contrast");
  });

  it("parses supported colors", () => {
    expect(parseColor("#0078D4")).toEqual({ r: 0, g: 120, b: 212 });
    expect(parseColor("rgba(32, 32, 32, 0.88)")).toEqual({
      r: 32,
      g: 32,
      b: 32,
    });
    expect(parseColor("not a color")).toBeNull();
  });

  it("keeps every sampled accent readable in both themes", () => {
    const samples = ["#0078D4", "#FFFF00", "#C42B1C", "#63C7E8", "#000000", "#FFFFFF"];
    for (const value of samples) {
      for (const theme of ["light", "dark"] as const) {
        const accent = readableAccent(value, theme);
        const fill = parseColor(accent.accent);
        const text = parseColor(accent.onAccent);
        const base = parseColor(theme === "dark" ? "#202020" : "#f3f3f3");
        expect(fill).not.toBeNull();
        expect(text).not.toBeNull();
        expect(base).not.toBeNull();
        if (fill && text && base) {
          expect(
            contrast(fill, text),
            `${value} text on ${accent.accent} in ${theme}`,
          ).toBeGreaterThanOrEqual(4.5);
          expect(
            contrast(fill, base),
            `${value} fill on ${theme} surface`,
          ).toBeGreaterThanOrEqual(3);
          const link = parseColor(accent.text);
          if (link) {
            expect(contrast(link, base)).toBeGreaterThanOrEqual(4.5);
          }
        }
      }
    }
  });
});
