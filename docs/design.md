# Ghoul interface

The shell is Windows 11: Mica, a title bar, a collapsible navigation rail, a page area and a footer. Density, keyboard behavior and restraint come from VS Code and Zed. Fluent geometry wins where they conflict. Ghoul's identity is one accent color, the ghost mark and the launch splash.

## Material and color

The window uses Mica through `window-vibrancy`. The webview, body, window shell, title bar and rail are transparent. The page area carries the surface: a translucent fill over Mica, `rgba(32,32,32,.88)` in dark and `rgba(243,243,243,.86)` in light. The footer is a translucent strip over Mica. Acrylic is tried when Mica fails, and the window uses `surface-solid` when both fail. The applied backdrop is `mica`, `acrylic` or `opaque`; it is logged and shown on the About page. The root attribute is `data-backdrop`. High contrast always uses solid system colors.

Values below are the implemented tokens in `apps/desktop/src/app.css`; color values come from the WinUI theme resources in `Common_themeresources_any.xaml`.

| Token | Dark | Light |
| --- | --- | --- |
| `surface-solid` | `#202020` | `#F3F3F3` |
| `surface-base` | `rgba(32,32,32,.88)` | `rgba(243,243,243,.92)` |
| `surface-base` over Mica | `rgba(32,32,32,.88)` | `rgba(243,243,243,.86)` |
| `surface-layer` | `rgba(58,58,58,.30)` | `rgba(255,255,255,.50)` |
| `surface-flyout` | `#2C2C2C` | `#FFFFFF` |
| `surface-control` | `rgba(255,255,255,.06)` | `rgba(255,255,255,.70)` |
| `surface-track` | `rgba(255,255,255,.07)` | `rgba(0,0,0,.059)` |
| `surface-subtle-hover` | `rgba(255,255,255,.06)` | `rgba(0,0,0,.035)` |
| `surface-selected` | `rgba(255,255,255,.05)` | `rgba(0,0,0,.04)` |
| `stroke-control` | `rgba(255,255,255,.38)` | `rgba(0,0,0,.45)` |
| `stroke-strong` | `rgba(255,255,255,.50)` | `rgba(0,0,0,.55)` |
| `stroke-divider` | `rgba(255,255,255,.08)` | `rgba(0,0,0,.059)` |
| `text-primary` | `#FFFFFF` | `rgba(0,0,0,.894)` |
| `text-secondary` | `rgba(255,255,255,.77)` | `rgba(0,0,0,.62)` |
| `text-disabled` | `rgba(255,255,255,.60)` | `rgba(0,0,0,.57)` |
| `status-success` | `#6CCB5F` | `#0F7B0F` |
| `status-caution` | `#FCE100` | `#8F5500` |
| `status-critical` | `#FF99A4` | `#C42B1C` |
| `close-hover` | `#CD3021` | `#C42B1C` |

Text uses primary and secondary for information. Tertiary text is not used for information. Disabled text keeps 4.5:1 even though WCAG exempts inactive controls. The dark window scrim renders at 0.88 opacity so wallpaper variation cannot push secondary text below AA. Semantic colors always appear next to text, never as color alone.

`contrast.test.ts` parses the tokens above, composites translucent values over each surface and checks every text token at 4.5:1 and focus rings, meaningful borders and state fills at 3:1. It repeats the audit for the Mica token set over a bright wallpaper color. High contrast is checked with the nominal Windows High Contrast Black system palette. Divider lines and passive hover fills are decorative; a control passes when either its fill or its 3:1 border defines the boundary.

### Accent

`accent` has two values. `ghoul`, the default, uses the ghost mark's cyan `#63C7E8`. `windows` reads the Windows accent color from `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent\AccentColorMenu` and falls back to the Ghoul cyan when the value is missing. Focus rings, switches, the navigation pill, the selected setting and the primary button use the result. For both values, `lib/theme.ts` chooses black or white text by luminance, then lightens or darkens the fill until text reaches 4.5:1 and the fill reaches 3:1 against the window surface. `theme.test.ts` checks sampled system colors in both themes. High contrast maps the accent to system `Highlight` and text to `HighlightText`.

## Geometry and spacing

- Window, dialogs, flyouts and expanders: 8px radius. Controls, rows, cards and progress bars: 4px.
- Spacing tokens: 2, 4, 8, 12, 16, 20, 24, 32px. Components use only these.
- Title bar 40px. Rail 216px expanded, 52px collapsed. Footer 40px. Page header 56px.
- Page content maximum width 1040px. Settings stacks use 760px so text lines stay readable.
- Window minimum 860 by 560. The launch splash is a fixed 420 by 244.
- Compact density: row 44px, two-line setting row 64px, table row 34px, navigation item 40px. Comfortable: 48px, 72px, 40px and 44px.
- Snap Layouts hover is not reproduced; see `docs/adr/0009-custom-caption-buttons.md`. Caption buttons, drag and double-click maximize work.

## Type

System stack only: `"Segoe UI Variable Text", "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif`. Monospace stack: `"Cascadia Mono", "Cascadia Code", Consolas, monospace`.

| Token | Size / line | Weight |
| --- | --- | --- |
| `caption` | 12 / 16 | 400 |
| `body` | 14 / 20 | 400 |
| `body-strong` | 14 / 20 | 600 |
| `subtitle` | 20 / 26 | 600 |
| `title` | 28 / 36 | 600 |
| `mono` | 12 / 18 | 400 |

Icons are Fluent System Icons at 14 to 16px in controls and 20px in settings rows. Every setting row has a distinct icon that describes its setting. The ghost mark is the only other icon.

## Shell

1. Title bar: ghost mark, "Ghoul", a centered search button that opens the palette, a portable label with the data directory in its tooltip, and minimize, maximize or restore, and close. The bar is the drag region and double-clicks to maximize.
2. Rail: icon and label rows. The selected row has a 3 by 16px accent pill at its left edge and a subtle fill. A hamburger toggles the rail; the `rail` setting remembers it, so the toggle and the Appearance page stay in sync. Collapsed rows show label and shortcut tooltips. About is pinned at the bottom.
3. Page header: title left, the page's command bar right. No subtitle, no hero.
4. Footer: version, channel, client state, update state and presence on the left. Status dots appear only for client state, update state and presence; version and channel are plain text. Each opens the page that explains it. A Launch split button on the right becomes Install when no client exists; its menu holds Repair and launch. Launch is visible on every page.

## Pages

| Page | Shortcut | Content and command bar |
| --- | --- | --- |
| Home | `Ctrl+1` | Install state, update state, game links, install location, and the live session timer or in-place update progress with throughput and sparkline. Actions: Launch client while a client exists, Check for updates, Repair client. |
| Client | `Ctrl+2` or `Ctrl+,` | Channel, install location with Browse and an inline confirm, the installed versions table (version, channel, size, installed, remove) and total size. Actions: Repair client, Remove old versions, Open install folder. |
| Integrations | `Ctrl+3` | Discord presence and game activity. Action: Open Discord activity settings. |
| Appearance | `Ctrl+4` | Theme, density, accent and the navigation rail state. No command bar. |
| Startup | `Ctrl+5` | Start with Windows, start in the tray and game links. No command bar. |
| Logs | `Ctrl+6` | Current log in monospace with level and text filters, bounded horizontal and vertical scroll, copied visible lines and file reveal. Actions: Open log folder, Copy visible log, Reveal log file. |
| About | `Ctrl+7` | Version, Ghoul update state and check, license, project links, keyboard list and the unofficial notice. The update row holds its own Check action; there is no command bar. |

No page has a save bar. Every control saves immediately and the view refreshes from the returned application state. Only the install location asks for confirmation, inline.

## Install progress

Install, Launch and Repair from the main window show their progress there: the footer button becomes Cancel, and Home shows a progress bar, bytes done of the total, throughput, a speed sparkline and its own Cancel button. A finish refreshes the Installed row. The install pipeline repeats its last snapshot every 10 seconds so the window never looks dead. When the downloaded size has not changed for 30 seconds the UI shows "No progress for 30 s" and keeps Cancel available. A rejected IPC command always shows an error state. Every network request has a connect timeout and a 30 second stall timeout; a stalled download fails with a clear message and Retry.

## Splash

The launch window is fixed at 420 by 244 and never resizes between states. It appears for `roblox-player:` launches and for launches from the tray. Install, Launch and Repair started in the main window do not show it; their progress stays on Home. It shows the ghost mark, one status line, a 3px Fluent progress bar, a detail line and a Cancel button. The detail line shows the version, bytes done of total and throughput when known, and holds its space when not. Determinate progress eases; resolving uses the indeterminate animation. A failure replaces the status with "Launch failed", a short cause, Retry and View log, and removes the progress track without moving the controls. A finished install shows the version and Starting Roblox, or Client ready for a repair without launch. The window fades in once. It applies the saved or system theme and follows system theme changes.

## Components

`Titlebar`, `NavRail`, `NavItem`, `Footer`, `Page`, `CommandBar`, `SettingRow`, `SettingGroup`, `SettingExpander`, `Switch`, `Select`, `Button`, `SplitButton`, `Table`, `Palette`, `StatusItem`, `ProgressBar`, `Sparkline`, `Note` and `Tooltip`. Buttons have primary, standard and subtle variants with hover, pressed, focus-visible and disabled states. Switch and Select follow Fluent geometry and keyboard behavior; Select is a custom listbox, not a native element. All components live in `apps/desktop/src/lib/ui/`.

## Actions and keyboard

One typed registry in `lib/actions.ts` supplies the page command bars, footer, palette and tooltips. Each setting row has a stable id for search.

| Keys | Action |
| --- | --- |
| `Ctrl+K` | Open or close the command palette |
| `Ctrl+1` to `Ctrl+7` | Home, Client, Integrations, Appearance, Startup, Logs, About |
| `Ctrl+,` | Client |
| `Ctrl+L` | Launch |
| `F5` | Check for updates |
| `Esc` | Close the palette, flyout or dialog |

The palette matches action titles and details, page names and every setting row. Enter runs the active result. Selecting a setting opens its page, scrolls the row into view and highlights it for 1.2 seconds. Shortcuts appear in tooltips, palette rows and the About list.

## Motion

- Hover and pressed feedback is immediate.
- Page change: 120ms fade with a 4px rise. The first Home paint does not animate.
- Palette and flyouts fade in for 120ms; no layout animation.
- Switch thumb: 150ms `cubic-bezier(0, 0, 0, 1)`.
- Determinate progress eases width at 150ms. Indeterminate progress is one traveling bar.
- `prefers-reduced-motion` removes page movement, shortens transitions and stops indeterminate travel; status text remains.

## Themes and density

Light, Dark and High contrast are token sets on `data-theme`. System follows `prefers-color-scheme` live, including the splash. High contrast maps to `Canvas`, `CanvasText`, `ButtonFace`, `ButtonText`, `Highlight` and `HighlightText`, disables Mica and honors `forced-colors`. Density is `data-density` on the root. The accent source and the rail state are saved in `settings.toml`. A later user theme can be one JSON file of token overrides; theme import is not built here.

## Screenshots

`docs/screenshots/` holds 1000 by 680 captures of the real portable window
at 100% scale on a bright desktop background, in light and dark, plus the
launch splash at 420 by 244. It covers Home empty, installed and idle,
updating and running, Client with two versions, High contrast, the splash
downloading and the splash error. Mica depends on Windows transparency
effects; when they are disabled, the captures show the solid fallback.

The live client states come from a debug-only fixture (`GHOUL_FIXTURE=1`
build, `GHOUL_UI_FIXTURE` at launch). `fixture.test.ts` builds the app and
proves the fixture marker is absent from the release bundle. Screenshot
footers show the released version.

## Voidstrap parity

| Capability | Status |
| --- | --- |
| Install, update and launch the client | Covered |
| Repair the current client | Covered |
| Remove old client versions | Covered |
| Channel selection | Covered; one active version at a time |
| Portable mode | Covered; login and protocol entries stay unchanged |
| Start with Windows and tray start | Covered; portable mode leaves the sign-in entry unchanged |
| `roblox-player` link handling | Covered with a toggle |
| Discord presence | Covered, off by default |
| Game activity and session timer | Covered from the local client log |
| Log viewer | Covered with filters, copy and reveal |
| Theme and density | Covered, including High contrast |
| Ghoul self-update | Covered; verified updates install on the next start |
| Server browser and joining places | Deferred; needs Roblox web endpoints outside the current network scope |
| Account management and cookies | Deferred; credentials are out of scope |
| Multiple accounts or concurrent clients | Not supported; the single-instance guard keeps one launch log and one install root |
| Mods and extensions | Out of scope by project rule |
| FastFlags | Out of scope by project rule |
| Asset dumping and shader injection | Out of scope by project rule |
| Custom theme import | Deferred to a later task; token structure is ready |
