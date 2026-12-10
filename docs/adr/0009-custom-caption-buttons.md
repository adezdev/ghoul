# 0009: Custom caption buttons and Snap Layouts

Status: accepted, 2026-12-10.

## Context

The redesign uses a custom title bar with a title-bar search field and a
portable-mode label. Tauri draws the window without system decorations so the
webview can own the title bar. Windows 11 shows the Snap Layouts flyout when
the pointer rests on the system maximize button, which is drawn by the window
manager, not the webview.

## Decision

Keep custom caption buttons. Minimize, maximize or restore, and close call the
Tauri window commands. The drag region uses Tauri's drag attribute and
double-click maximizes. Windows keyboard snapping (`Win+Z` and the snap keys)
still works because the window is a normal top-level window.

The hover flyout is not guaranteed. Reproducing it needs a custom window
procedure that answers `WM_NCHITTEST` with `HTMAXBUTTON` for the webview-drawn
button, which Tauri does not expose. A native caption would remove the search
field and the portable label from the title bar.

## Consequences

All three caption actions and the drag region are available, but the hover
flyout may not appear over the maximize button. This is a known limitation and
is listed in the final report.
