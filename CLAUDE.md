# Aero: notes for Claude

Read this first. It sums up the earlier chat that built this project, so you can continue without it.

## The person and how to work with them
- Not a programmer. Use plain words, short explanations, no jargon. Explain *why* when something can't be done.
- They think visually. Show images (mockups, screenshots, GIFs) rather than describing.
- They build **one piece at a time** and check each piece before the next. Don't jump ahead with big unrequested features.
- When they say "give variants", make several **images** of options side by side and let them pick.
- They sometimes word placement loosely ("on the search bar" meant *above* it). If a layout request is ambiguous, show it rather than guess twice.
- Before anything outward-facing (pushing, creating repos), check they're OK with it.

## What Aero is
A fast, minimal web browser written in Rust, **Windows first** (developed and tested on Linux too).
Name history: Ferrum → Plume → **Aero** (the person picked "Aero", meaning light and airy).
Repo: `github.com/0trying-ui/try-it` (private, branch `main`).

## Design decisions (all chosen by the person)
- **No background, no window frame.** The window is fully see-through; only one floating block is visible.
- **Window buttons above the search bar, at its right edge.** Windows order (minimize, maximize, close at the far right) but **macOS look**: yellow/green/red 14px circles; − □ × symbols appear on hover; grey when the window is not focused.
- **No maximize (green) button while only the search bar shows** (no web page open). It returns when a page is open (`page_open` in `chrome.rs`). Double-click-to-maximize is also off in that state.
- **Search bar:** dark, rounded (16px), "Search Google or type a URL", `Ctrl L` hint. Default search engine: **Google**.
- **Tabs: "attached" style** (variant 4 of 5): the tab strip hangs from the bottom of the search bar as one block. Equal-width tabs, active tab lighter with ×, + button at the end.
- Dark theme, font Inter (bundled, OFL licence), accent orange `#E8743B`.
- Mockups: `design/components/current-design.png` is the approved look. The other images there are the variants shown along the way.

## Code layout
| Path | What |
|---|---|
| `crates/aero-core` | Logic with no UI: `tabs.rs` (tab strip model, 10 unit tests) |
| `crates/aero-app/src/main.rs` | App start, window options (transparent, no decorations), applies actions |
| `crates/aero-app/src/chrome.rs` | Draws and handles the block: window buttons, search bar, tab strip, shortcuts |
| `crates/aero-app/src/theme.rs` | Colours, sizes, fonts |
| `crates/aero-app/src/platform.rs` | Windows only: turns off the Windows 11 shadow, border and rounded corners behind the frameless window |
| `design/` | Mockup images and the Node + Playwright scripts that render them |
| `.github/workflows/build.yml` | CI: Linux tests and a Windows build that uploads `Aero.exe` as the artifact **Aero-windows-x64** |

UI is drawn natively with **egui/eframe 0.38** (glow renderer), not HTML. In egui 0.38 use `Id::unique(...)` (`Id::new` is deprecated) and the `App::ui(&mut self, ui, frame)` method.

## Build and run
```
cargo run -p aero-app            # one "New Tab"
cargo run -p aero-app -- --demo  # four sample tabs, as in the mockup
cargo test --workspace
```
**On Windows** you need Rust and the MSVC build tools (one-time, about 5–10 GB):
```
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```
Then open a new terminal and run `cargo run -p aero-app`.
Linux needs `libxkbcommon-x11-0` and OpenGL. Dragging only works under a window manager.

## What works now
- See-through frameless window; drag it by the search bar or empty tab-strip space.
- Window buttons: minimize, close (and maximize/restore once pages exist).
- Tabs: click to switch; ×, middle-click or Ctrl+W to close; +, Ctrl+T or double-click empty strip for a new tab; closing the last tab closes the window. Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+1…9.

## Open issue to check first
The person's first Windows screenshot showed a **dark translucent rectangle with a thin top line** behind the bar: Windows 11's system shadow and border on frameless windows. `platform.rs` now turns these off (undecorated shadow off, DWM border colour none, no rounded corners). **This fix has not been seen on Windows yet.** Run the app on their PC and confirm only the floating block is visible. If a dark area remains, the next suspects are the glow clear colour or DWM blur-behind handling in winit's transparent windows.

## Not done yet (agreed plan, in order)
1. **Typing in the search bar** (the person said "working search later"): URL vs search detection, Google search.
2. **Web pages:** the plan is Chromium through CEF (the `cef` crate, tauri-apps/cef-rs) for web compatibility and Chrome extensions. Pages appear below the block when a tab has a URL, and the window then grows. CEF binaries download from `cef-builds.spotifycdn.com`.
3. History, bookmarks, downloads, find in page, zoom, print, devtools.
4. Extensions: install from the Chrome Web Store, plus Firefox add-ons (AMO) through a best-effort compatibility layer (manifest translation and a `browser.*` → `chrome.*` shim).
5. Ad/tracker blocking (Brave's `adblock` crate), private windows.
6. Profiles and a password manager; **own sync server** (the person chose this over folder sync).
7. Speed work and a Windows installer.

Still to decide with the person: extension buttons and history on the start screen, and whether the search bar also shows the page address when a page is open (like Chrome) or whether there's a separate URL bar.
