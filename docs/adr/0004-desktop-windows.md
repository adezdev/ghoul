# 0004: Create desktop windows on demand

Status: accepted, 2026-12-09.

## Context

Ghoul starts in three ways: a game link, a normal start, and a headless install
or uninstall. A hidden home window would keep a webview alive during every game
launch, which conflicts with the idle footprint target.

## Decision

No window is declared in the Tauri configuration. The setup hook creates the
home window for a plain start, or the launch window for a link. Closing a
window destroys it, including its webview. The tray icon keeps the process
alive, and the tray can create the home window again.

The single instance guard lives in the application entry function, outside the
Tauri state. A dedicated thread receives forwarded links and starts the same
launch pipeline as a first invocation.

## Consequences

There is a small delay when opening the home window from the tray because the
webview is created again. The process uses no webview memory while only the
tray is visible. Window state such as scroll position is lost on close, which
is acceptable for a settings window that reads its values from disk.
