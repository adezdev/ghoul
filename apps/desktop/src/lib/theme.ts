import type { AppView } from "./bindings";

export type ResolvedTheme = "light" | "dark" | "high-contrast";

interface Rgb {
  r: number;
  g: number;
  b: number;
}

const GHOST_ACCENT = "#63c7e8";
const WHITE: Rgb = { r: 255, g: 255, b: 255 };
const BLACK: Rgb = { r: 0, g: 0, b: 0 };
// Worst-case surfaces: --surface-base composited over a bright Mica wallpaper.
// Accents and their text must stay readable on both Mica and solid surfaces.
const DARK_BASE: Rgb = { r: 50, g: 52, b: 54 };
const LIGHT_BASE: Rgb = { r: 235, g: 236, b: 237 };

export function parseColor(value: string): Rgb | null {
  const text = value.trim();
  const hex = /^#([0-9a-f]{6})$/i.exec(text);
  if (hex?.[1]) {
    const number = Number.parseInt(hex[1], 16);
    return {
      r: (number >> 16) & 0xff,
      g: (number >> 8) & 0xff,
      b: number & 0xff,
    };
  }
  const rgba = /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i.exec(text);
  if (rgba?.[1] && rgba[2] && rgba[3]) {
    return {
      r: clamp(Number(rgba[1])),
      g: clamp(Number(rgba[2])),
      b: clamp(Number(rgba[3])),
    };
  }
  return null;
}

function clamp(value: number): number {
  return Math.min(255, Math.max(0, Math.round(value)));
}

function toHex(color: Rgb): string {
  const part = (value: number) => clamp(value).toString(16).padStart(2, "0");
  return `#${part(color.r)}${part(color.g)}${part(color.b)}`;
}

function channel(value: number): number {
  const unit = value / 255;
  return unit <= 0.04045 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4;
}

export function relativeLuminance(color: Rgb): number {
  return (
    0.2126 * channel(color.r) +
    0.7152 * channel(color.g) +
    0.0722 * channel(color.b)
  );
}

export function contrast(left: Rgb, right: Rgb): number {
  const first = relativeLuminance(left);
  const second = relativeLuminance(right);
  const light = Math.max(first, second);
  const dark = Math.min(first, second);
  return (light + 0.05) / (dark + 0.05);
}

function mix(from: Rgb, to: Rgb, amount: number): Rgb {
  return {
    r: from.r + (to.r - from.r) * amount,
    g: from.g + (to.g - from.g) * amount,
    b: from.b + (to.b - from.b) * amount,
  };
}

function distance(left: Rgb, right: Rgb): number {
  return (
    Math.abs(left.r - right.r) +
    Math.abs(left.g - right.g) +
    Math.abs(left.b - right.b)
  );
}

export function resolveTheme(
  preference: AppView["theme"],
  systemDark: boolean,
): ResolvedTheme {
  if (preference === "system") {
    return systemDark ? "dark" : "light";
  }
  return preference;
}

export function systemPrefersDark(): boolean {
  if (typeof window === "undefined" || !window.matchMedia) {
    return true;
  }
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export interface Accent {
  accent: string;
  onAccent: string;
  hover: string;
  pressed: string;
  stroke: string;
  text: string;
}

function candidate(original: Rgb, base: Rgb, minimumBase: number): Rgb {
  let best: { color: Rgb; score: number } | null = null;
  for (let step = 0; step <= 40; step += 1) {
    for (const target of [BLACK, WHITE]) {
      const color = mix(original, target, step / 40);
      const baseRatio = contrast(color, base);
      const bestText = Math.max(contrast(color, WHITE), contrast(color, BLACK));
      if (baseRatio < minimumBase || bestText < 4.5) {
        continue;
      }
      const score = distance(color, original);
      if (!best || score < best.score) {
        best = { color, score };
      }
    }
    if (best) {
      return best.color;
    }
  }
  return original;
}

function accentText(original: Rgb, base: Rgb): Rgb {
  let best = original;
  for (let step = 0; step <= 40; step += 1) {
    for (const target of [BLACK, WHITE]) {
      const color = mix(original, target, step / 40);
      if (contrast(color, base) >= 4.5) {
        return color;
      }
    }
    best = original;
  }
  return best;
}

export function readableAccent(
  value: string,
  theme: "light" | "dark",
): Accent {
  const original = parseColor(value) ?? parseColor(GHOST_ACCENT) ?? BLACK;
  const base = theme === "light" ? LIGHT_BASE : DARK_BASE;
  const adjusted = candidate(original, base, 3);
  const onWhite = contrast(adjusted, WHITE);
  const onBlack = contrast(adjusted, BLACK);
  const onAccent = onWhite >= onBlack ? WHITE : BLACK;
  const hover = mix(adjusted, theme === "dark" ? WHITE : BLACK, 0.1);
  const pressed = mix(adjusted, theme === "dark" ? WHITE : BLACK, 0.2);
  return {
    accent: toHex(adjusted),
    onAccent: toHex(onAccent),
    hover: toHex(hover),
    pressed: toHex(pressed),
    stroke: rgba(adjusted, 0.36),
    text: toHex(accentText(adjusted, base)),
  };
}

function rgba(color: Rgb, alpha: number): string {
  return `rgba(${clamp(color.r)}, ${clamp(color.g)}, ${clamp(color.b)}, ${alpha})`;
}

export function applyAccent(value: string, theme: ResolvedTheme): void {
  if (typeof document === "undefined") {
    return;
  }
  if (theme === "high-contrast") {
    return;
  }
  const accent = readableAccent(value, theme);
  const style = document.documentElement.style;
  style.setProperty("--accent", accent.accent);
  style.setProperty("--on-accent", accent.onAccent);
  style.setProperty("--accent-hover", accent.hover);
  style.setProperty("--accent-pressed", accent.pressed);
  style.setProperty("--accent-stroke", accent.stroke);
  style.setProperty("--accent-text", accent.text);
}

export function applyAppearance(view: AppView): ResolvedTheme {
  if (typeof document === "undefined") {
    return "dark";
  }
  const theme = resolveTheme(view.theme, systemPrefersDark());
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.dataset.density = view.density;
  const backdrop =
    theme === "high-contrast" || view.backdrop === "opaque"
      ? "opaque"
      : view.backdrop;
  root.dataset.backdrop = backdrop;
  applyAccent(view.accent || GHOST_ACCENT, theme);
  return theme;
}
