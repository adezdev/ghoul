# Ghoul interface

The shell is Windows 11: Mica, a title bar, a collapsible navigation rail, a
page area and a footer. Density, keyboard behavior and restraint come from
VS Code and Zed. Fluent geometry wins where they conflict. Ghoul's identity is
one accent color, the ghost mark and the launch splash.

## Material and color

The window uses Mica through `window-vibrancy`. The webview and body are
transparent. Page surfaces are translucent fills over Mica. When Mica is not
available the same tokens render as opaque surfaces.

All color values come from the WinUI theme resources in
`Common_themeresources_any.xaml`.

| Token | Dark | Light |
| --- | --- | --- |
| `surface-base` | `#202020` | `#F3F3F3` |
| `surface-layer` | `#4C3A3A3A` | `#80FFFFFF` |
| `surface-alt` | `#0DFFFFFF` | `#FFFFFF` |
| `fill-control` | `#0FFFFFFF` | `#B3FFFFFF` |
| `fill-control-hover` | `#15FFFFFF` | `#80F9F9F9` |
| `fill-subtle-hover` | `#0FFFFFFF` | `#09000000` |
| `fill-subtle-pressed` | `#0AFFFFFF` | `#06000000` |
| `stroke-control` | `#12FFFFFF` | `#0F000000` |
| `stroke-control-strong` | `#18FFFFFF` | `#29000000` |
| `stroke-divider` | `#15FFFFFF` | `#0F000000` |
| `text-primary` | `#FFFFFF` | `#E4000000` |
| `text-secondary` | `#C5FFFFFF` | `#9E000000` |
| `text-disabled` | `#5DFFFFFF` | `#5C000000` |
| `status-success` | `#6CCB5F` | `#0F7B0F` |
| `status-caution` | `#FCE100` | `#9D5D00` |
| `status-critical` | `#FF99A4` | `#C42B1C` |
| `focus-outer` | `#FFFFFF` | `#E4000000` |
| `focus-inner` | `#B3000000` | `#B3FFFFFF` |

Text uses primary and secondary only. Disabled text is exempt from contrast.
Tertiary text is not used for information. The dark window scrim renders at
0.88 opacity so wallpaper variation cannot push secondary text below AA.

### Accent

The accent is the Windows accent color from
`HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent\AccentColorMenu`.
Focus rings, switches, the navigation pill and the primary button use it. The
frontend chooses black or white text by luminance, then lightens or darkens the
fill until the pair reaches 4.5:1. This keeps every system accent readable.

When the registry value is missing, the accent is the ghost mark's cyan
`#63C7E8`. That keeps identity when the system value is unavailable. A
`contrast.test.ts` check reads this CSS, composites alpha over both Mica
extremes and fails below 4.5:1 for text and 3:1 for focus and controls.

## Geometry and spacing

- Window and flyouts: 8px radius. Controls, rows, cards and progress bars: 4px.
- Spacing tokens: 2, 4, 8, 12, 16, 20, 24, 32px. Components use only these.
- Title bar 40px. Navigation rail 216px expanded, 52px collapsed. Footer 40px.
- Page title 20px semibold. Command bar sits on the title row, right aligned.
- Page content maximum width 1040px. Window minimum 860 by 560.
- Compact density: setting row 44px, 64px with a description. Table row 34px.
  Comfortable density: 48px, 72px and 40px. Navigation item 40px.

## Type

System stack only:
`"Segoe UI Variable Text", "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif`.
Monospace stack: `"Cascadia Mono", "Cascadia Code", Consolas, monospace`.

| Token | Size / line | Weight |
| --- | --- | --- |
| `caption` | 12 / 16 | 400 |
| `body` | 14 / 20 | 400 |
| `body-strong` | 14 / 20 | 600 |
| `subtitle` | 20 / 26 | 600 |
| `title` | 28 / 36 | 600 |
| `mono` | 12 / 18 | 400 |

Icons are Fluent System Icons at 16px in controls and 20px in settings rows.
The ghost mark is the only non-Fluent icon.

## Shell

1. Title bar: ghost mark, "Ghoul", a search button that opens the palette,
   portable text with a path tooltip, then caption buttons. The bar is the drag
   region and double-clicks to maximize.
2. Rail: icon and label rows. The selected row has a 3 by 16px accent pill on
   its left edge and a subtle fill. A hamburger toggles the rail; the state is
   stored in `localStorage`. Collapsed rows show tooltips. About is pinned at
   the bottom.
3. Page header: title left, command bar right. No subtitle, no hero.
4. Footer: state items left, Launch split button right. State items are
   version, channel, client state, update state and presence. Each links to the
   page that explains it. The split menu offers Launch and Repair and launch.

## Pages

| Page | Shortcut | Content |
| --- | --- | --- |
| Home `Ctrl+1` | Install version, channel, last check, update state, link state, game session with timer. Update progress appears in place with throughput and a sparkline. Command bar: Launch, Check for updates, Repair. |
| Client `Ctrl+,` | Channel, install location with Browse and inline confirm, installed versions table (version, channel, size, installed, remove) and total size. Command bar: Repair, Remove old versions, Open folder. |
| Integrations `Ctrl+3` | Discord presence, activity tracking. Command bar: Open Discord settings. |
| Startup `Ctrl+4` | Start with Windows, start in tray, game links. Appearance: theme and density. Command bar: Open Windows startup settings. |
| Logs `Ctrl+5` | Current log in monospace, level and text filters, bounded scroll and copy. Command bar: Open folder, Copy, Reveal file. |
| About `Ctrl+6` | Version, Ghoul update state and check, license, disclaimer, shortcuts, links. Command bar: Check for updates. |

No page has a save bar. Every control saves immediately and the six pages
refresh from the returned application state. Only the install location asks
for confirmation, inline.

## Components

`Button`, `SplitButton`, `NavItem`, `CommandBar`, `SettingRow`, `SettingGroup`,
`SettingExpander`, `Switch`, `Select`, `Table`, `Palette`, `StatusItem`,
`ProgressBar`, `Sparkline`, `Tooltip`, `Titlebar`. Buttons have primary,
standard and subtle variants with hover, pressed, focus-visible and disabled
states. Switch and Select follow Fluent geometry and keyboard behavior. The
Select is a custom listbox, not a native element.

## Actions and keyboard

One action registry supplies the command bars, footer, palette and tooltips.
Each setting row has a stable id for search.

| Keys | Action |
| --- | --- |
| `Ctrl+K` | Open the command palette |
| `Ctrl+1` to `Ctrl+6` | Home, Client, Integrations, Startup, Logs, About |
| `Ctrl+,` | Client |
| `Ctrl+L` | Launch |
| `F5` | Check for updates |
| `Esc` | Close the palette, flyout or dialog |

The palette searches actions, pages and setting rows with a subsequence match.
Selecting a setting opens its page, scrolls the row into view and highlights
it for 1.2 seconds. Shortcuts appear in tooltips and beside palette items.

## Motion

- Hover and pressed feedback: immediate, no transition on color.
- Page change: 120ms fade with 4px rise. No animation on the first Home paint.
- Flyout and palette: 120ms fade and 2px rise.
- Switch thumb: 150ms `cubic-bezier(0, 0, 0, 1)`.
- Determinate progress eases width at 150ms. Indeterminate progress uses one
  traveling bar, never a glow.
- `prefers-reduced-motion`: remove slide, shorten fade to 60ms, keep progress
  legible without travel.

## Themes and density

Light, Dark and High contrast are token sets on `data-theme`. System follows
`prefers-color-scheme` live. High contrast maps to system colors and also
honors `forced-colors`. A later user theme is one JSON file of overrides; no
theme import is built here. Density is `data-density` on the root.

## Voidstrap parity

| Capability | Status |
| --- | --- |
| Install, update and launch the client | Covered |
| Channel selection | Covered. One active version, old versions can be removed. |
| Discord presence | Covered, off by default |
| Startup and tray behavior | Covered |
| Protocol link handling | Covered, toggleable outside portable mode |
| Logs | Covered |
| Theme and density | Covered |
| Mods and extensions | Out of scope by project rule |
| FastFlags | Out of scope by project rule |
| Asset dumping and shader injection | Out of scope by project rule |
| Server browser and joining places | Deferred. It needs Roblox web endpoints outside the allowed network scope. |
| Account management and cookie storage | Deferred. Credentials are out of scope. |
| Custom theme import | Deferred to a later task, as specified. |
