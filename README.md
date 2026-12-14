# Ferrum

A fast, minimal browser written in Rust.

**Status:** early. The window, search bar (not working yet), window buttons and tabs work.
Web pages (Chromium engine through CEF) come next.

## Run

```bash
cargo run -p ferrum-app            # one "New Tab"
cargo run -p ferrum-app -- --demo  # the four tabs from the design mockup
```

Linux needs `libxkbcommon-x11-0` and an OpenGL driver.

## What works

- See-through, frameless window: only the floating block is visible.
- Drag the window by the search bar or by empty space in the tab strip.
- Window buttons (Windows order, macOS look): minimize, maximize/restore, close.
  Symbols appear on hover; buttons turn grey when the window is not focused.
- Tabs: click to switch, × or middle-click to close, + or double-click empty strip space for a new tab.
  Closing the last tab closes the window.
- Shortcuts: Ctrl+T, Ctrl+W, Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+1…8, Ctrl+9.

## Layout

| Path | What |
|---|---|
| `crates/ferrum-core` | Browser logic without UI (tab model + tests) |
| `crates/ferrum-app` | The app window (Rust, egui) |
| `design/` | Mockups and the scripts that render them |

Fonts: Inter, SIL Open Font License (`crates/ferrum-app/assets/fonts/OFL.txt`).
