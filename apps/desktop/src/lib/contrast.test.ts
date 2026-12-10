import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { contrast, parseColor, readableAccent } from "./theme";

interface Rgba {
  r: number;
  g: number;
  b: number;
  a: number;
}

type Tokens = Map<string, string>;
type ThemeName = "light" | "dark" | "high-contrast";
type Backdrop = "solid" | "mica";

// A bright wallpaper stands in for what Mica samples behind the window.
const MICA_BASE = rgb(0xb9, 0xc9, 0xd6);

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

// Nominal Windows High Contrast Black values. The CSS uses system color
// keywords, so the audit needs concrete colors for the same roles.
const SYSTEM_COLORS: Record<string, Rgba> = {
  canvas: rgb(0, 0, 0),
  canvastext: rgb(255, 255, 255),
  buttonface: rgb(26, 26, 26),
  buttontext: rgb(255, 255, 255),
  highlight: rgb(0, 120, 212),
  highlighttext: rgb(255, 255, 255),
  graytext: rgb(179, 179, 179),
  linktext: rgb(121, 184, 255),
};

function rgb(r: number, g: number, b: number): Rgba {
  return { r, g, b, a: 1 };
}

function parse(value: string): Rgba {
  const text = value.trim().toLowerCase();
  const system = SYSTEM_COLORS[text];
  if (system) {
    return system;
  }
  const hex = /^#([0-9a-f]{6})$/.exec(text);
  if (hex?.[1]) {
    const number = Number.parseInt(hex[1], 16);
    return rgb((number >> 16) & 0xff, (number >> 8) & 0xff, number & 0xff);
  }
  const rgba = /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*([\d.]+))?\s*\)$/.exec(
    text,
  );
  if (rgba?.[1] && rgba[2] && rgba[3]) {
    return {
      r: Number(rgba[1]),
      g: Number(rgba[2]),
      b: Number(rgba[3]),
      a: rgba[4] === undefined ? 1 : Number(rgba[4]),
    };
  }
  throw new Error(`Unsupported color in app.css: ${value}`);
}

function composite(foreground: Rgba, background: Rgba): Rgba {
  const alpha = foreground.a + background.a * (1 - foreground.a);
  return {
    r: (foreground.r * foreground.a + background.r * background.a * (1 - foreground.a)) / alpha,
    g: (foreground.g * foreground.a + background.g * background.a * (1 - foreground.a)) / alpha,
    b: (foreground.b * foreground.a + background.b * background.a * (1 - foreground.a)) / alpha,
    a: alpha,
  };
}

function solid(color: Rgba): Rgba {
  return { ...color, a: 1 };
}

function ratio(text: Rgba, background: Rgba): number {
  const visible = composite(text, solid(background));
  const first = parseColor(
    `#${[visible.r, visible.g, visible.b]
      .map((part) => Math.round(part).toString(16).padStart(2, "0"))
      .join("")}`,
  );
  const second = parseColor(
    `#${[background.r, background.g, background.b]
      .map((part) => Math.round(part).toString(16).padStart(2, "0"))
      .join("")}`,
  );
  if (!first || !second) {
    throw new Error("Could not convert a color for contrast");
  }
  return contrast(first, second);
}

function block(selector: string, end: string): string {
  const start = css.indexOf(selector);
  if (start === -1) {
    throw new Error(`Missing CSS block: ${selector}`);
  }
  const open = css.indexOf("{", start);
  const close = css.indexOf(end, open);
  if (open === -1 || close === -1) {
    throw new Error(`Unclosed CSS block: ${selector}`);
  }
  return css.slice(open + 1, close);
}

function tokens(source: string): Tokens {
  const result: Tokens = new Map();
  for (const match of source.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) {
    if (match[1] && match[2]) {
      result.set(match[1], match[2].trim());
    }
  }
  return result;
}

const micaTokens: Record<"light" | "dark", Tokens> = {
  dark: tokens(
    block(
      ':root[data-backdrop="mica"] {',
      ':root[data-backdrop="mica"][data-theme="light"]',
    ),
  ),
  light: tokens(
    block(
      ':root[data-backdrop="mica"][data-theme="light"] {',
      ':root[data-theme="high-contrast"]',
    ),
  ),
};

const themeTokens: Record<ThemeName, Tokens> = {
  dark: tokens(
    block(
      ':root,\n:root[data-theme="dark"]',
      '@media (prefers-color-scheme: light)',
    ),
  ),
  light: tokens(
    block(
      ':root[data-theme="light"]',
      ':root[data-theme="high-contrast"]',
    ),
  ),
  "high-contrast": tokens(
    block(
      ':root[data-theme="high-contrast"]',
      ":root {\n  --space-0-5",
    ),
  ),
};

interface Surfaces {
  window: Rgba;
  base: Rgba;
  layer: Rgba;
  flyout: Rgba;
  control: Rgba;
  controlHover: Rgba;
  selected: Rgba;
}

interface AuditTheme {
  name: ThemeName;
  surfaces: Surfaces;
  token: (name: string) => Rgba;
  accent: Rgba;
  onAccent: Rgba;
  accentText: Rgba;
}

function auditTheme(name: ThemeName, backdrop: Backdrop = "solid"): AuditTheme {
  const values = new Map(themeTokens[name]);
  if (backdrop === "mica" && name !== "high-contrast") {
    for (const [tokenName, value] of micaTokens[name]) {
      values.set(tokenName, value);
    }
  }
  const token = (tokenName: string): Rgba => {
    const value = values.get(tokenName);
    if (value === undefined) {
      throw new Error(`${name} is missing ${tokenName}`);
    }
    return parse(value);
  };
  const window =
    backdrop === "mica" && name !== "high-contrast"
      ? MICA_BASE
      : solid(token("--surface-solid"));
  const base = composite(token("--surface-base"), window);
  const layer = composite(token("--surface-layer"), base);
  const flyout = solid(token("--surface-flyout"));
  const surfaces = {
    window,
    base,
    layer,
    flyout,
    control: composite(token("--surface-control"), layer),
    controlHover: composite(token("--surface-control-hover"), layer),
    selected: composite(token("--surface-selected"), layer),
  };
  if (name === "high-contrast") {
    return {
      name,
      surfaces,
      token,
      accent: token("--accent"),
      onAccent: token("--on-accent"),
      accentText: token("--accent-text"),
    };
  }
  const accent = readableAccent("#63C7E8", name);
  return {
    name,
    surfaces,
    token,
    accent: parse(accent.accent),
    onAccent: parse(accent.onAccent),
    accentText: parse(accent.text),
  };
}

const THEMES: ThemeName[] = ["light", "dark", "high-contrast"];

// Disabled text is included even though WCAG 1.4.3 exempts inactive controls:
// the interface uses it for explanations too.
const TEXT_TOKENS = [
  "--text-primary",
  "--text-secondary",
  "--text-disabled",
  "--status-success",
  "--status-caution",
  "--status-critical",
] as const;

const SURFACE_NAMES = [
  "base",
  "layer",
  "flyout",
  "control",
  "controlHover",
  "selected",
] as const;

const BORDER_TOKENS = ["--stroke-control", "--stroke-strong"] as const;

function results(name: ThemeName, backdrop: Backdrop = "solid") {
  const theme = auditTheme(name, backdrop);
  const failures: string[] = [];
  const assertValue = (label: string, value: number, minimum: number) => {
    if (value < minimum) {
      failures.push(`${label}: ${value.toFixed(2)}:1 < ${minimum}:1`);
    }
  };
  const check = (
    label: string,
    foreground: Rgba,
    background: Rgba,
    minimum: number,
  ) => {
    assertValue(label, ratio(foreground, background), minimum);
  };

  for (const token of TEXT_TOKENS) {
    for (const surface of SURFACE_NAMES) {
      check(
        `${token} on ${surface}`,
        theme.token(token),
        theme.surfaces[surface],
        4.5,
      );
    }
  }

  for (const token of BORDER_TOKENS) {
    for (const surface of ["base", "layer", "flyout"] as const) {
      check(
        `${token} boundary on ${surface}`,
        theme.token(token),
        theme.surfaces[surface],
        3,
      );
    }
  }

  for (const surface of ["base", "layer", "flyout", "control"] as const) {
    check(
      `accent focus ring on ${surface}`,
      theme.accent,
      theme.surfaces[surface],
      3,
    );
  }
  for (const surface of SURFACE_NAMES) {
    check(
      `accent text on ${surface}`,
      theme.accentText,
      theme.surfaces[surface],
      4.5,
    );
  }

  // WCAG 1.4.11 needs a 3:1 boundary for a control, not both a fill and a
  // border. These fills are translucent, so the border carries the boundary;
  // the check still fails if a later token change removes both.
  const border = theme.token("--stroke-control");
  for (const token of [
    "--surface-control",
    "--surface-control-hover",
    "--surface-control-pressed",
    "--surface-selected",
  ]) {
    for (const surface of ["base", "layer", "flyout"] as const) {
      const fill = ratio(theme.token(token), theme.surfaces[surface]);
      const edge = ratio(border, theme.surfaces[surface]);
      assertValue(
        `${token} or border boundary on ${surface}`,
        Math.max(fill, edge),
        3,
      );
    }
  }

  // Primary and close buttons use their fill alone, so the fill must reach 3:1.
  check("accent fill on base", theme.accent, theme.surfaces.base, 3);
  check("on-accent text on accent", theme.onAccent, theme.accent, 4.5);
  check("switch knob on accent fill", theme.onAccent, theme.accent, 4.5);
  // The close control is an icon button: the glyph identifies it, and the red
  // fill is only a hover affordance, so the glyph must stay visible.
  check(
    "close icon on close fill",
    theme.token("--on-close-hover"),
    theme.token("--close-hover"),
    4.5,
  );

  return failures;
}

describe("WCAG token audit", () => {
  for (const name of THEMES) {
    it(`keeps text and controls readable in ${name}`, () => {
      expect(results(name), `${name} token failures`).toEqual([]);
    });
  }

  for (const name of ["light", "dark"] as const) {
    it(`keeps text and controls readable in ${name} over Mica`, () => {
      expect(
        results(name, "mica"),
        `${name} Mica token failures`,
      ).toEqual([]);
    });
  }
});

describe("primary accent foreground", () => {
  const buttonCss = readFileSync(
    new URL("./ui/Button.svelte", import.meta.url),
    "utf8",
  );
  const splitCss = readFileSync(
    new URL("./ui/SplitButton.svelte", import.meta.url),
    "utf8",
  );
  const switchCss = readFileSync(
    new URL("./ui/Switch.svelte", import.meta.url),
    "utf8",
  );

  it("uses the on-accent token for buttons and the switch knob", () => {
    expect(buttonCss).toContain("var(--on-accent)");
    expect(splitCss).toContain("var(--on-accent)");
    expect(switchCss).toContain("var(--on-accent)");
    expect(switchCss).toMatch(
      /\.track\.on \.thumb\s*\{[^}]*background: var\(--on-accent\);/,
    );
  });
});
