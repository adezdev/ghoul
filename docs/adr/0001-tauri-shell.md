# 0001: Tauri 2 shell with a Svelte frontend

Status: accepted, 2026-12-09.

## Context

The bootstrapper needs a settings window, a splash window, a tray icon, native
Windows effects, and a small resident footprint while the client runs.

## Decision

Use Tauri 2 with a Svelte 5 and TypeScript frontend. Rust keeps the launch path
and protocol handling. The webview is created only while a window exists and is
destroyed when the window closes, so idle memory stays close to the Rust
process.

## Consequences

The app depends on WebView2, which ships with Windows 11 and is installed by
the bootstrapper on older systems. The frontend build adds pnpm and Node to the
toolchain. Capabilities stay limited to the commands the UI calls.
