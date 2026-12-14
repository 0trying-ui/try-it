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
- **Main reference: "Search"** (github.com/driceroland/Search, a small WebKit browser for macOS by Office Commun). The person called it "the best reference for us". Its idea: nothing in the way — one field, a row of tabs, the page; no toolbar, no start page, no account. Quiet greys, letter tiles, back/forward by keyboard rather than buttons. Helium (Chromium-based, ungoogled, uBlock built in) was also looked at.
- **No background, no window frame.** The window is fully see-through; only one floating block is visible.
- **Window buttons inside the search bar, at its right end:** plain Windows-style minimize (−) and close (×) marks, light grey, dimmer when the window is not focused. No circles, no hover highlight, **no maximize button** (they replaced the macOS circles and the `Ctrl L` hint).
- Double-click-to-maximize on the search bar only works once a web page is open (`page_open` in `chrome.rs`).
- **Search bar:** dark, rounded (16px), "Search Google or type a URL", no key hint. Default search engine: **Google**.
- **With a page open: "one row" layout** (variant 1 of 3, `design/components/clean-1-one-row.png`): one 40px dark strip with profile picture (or white "Log in" button), tabs, address pill (lock + site name only, centred; full address when clicked), then − □ ×. Page below. Window grows smoothly from the floating block to 80% of the screen, centred.
- **Quieter look (Idea A, from Search + Helium's compact layout, `design/components/ideas-from-search-helium.png`):** thin 40px row, grey letter tiles (active a touch lighter), site name only in the pill. The "12 blocked" ad count from that mockup waits for the ad blocker.
- **Tabs: "attached" style** (variant 4 of 5): the tab strip hangs from the bottom of the search bar as one block. Equal-width tabs, active tab lighter with ×, + button at the end.
- Dark theme, font Inter (bundled, OFL licence), accent orange `#E8743B`.
- Mockups: `design/components/current-design.png` is the approved look. The other images there are the variants shown along the way.

## Code layout
| Path | What |
|---|---|
| `crates/aero-core` | Logic with no UI: `tabs.rs` (tab strip model), `address.rs` (typed text → URL or Google search; host/path split for the address pill). 13 unit tests |
| `crates/aero-app/src/main.rs` | App start, window options (transparent, no decorations), applies actions |
| `crates/aero-app/src/chrome.rs` | Draws and handles the block: window buttons, search bar, tab strip, shortcuts |
| `crates/aero-app/src/theme.rs` | Colours, sizes, fonts |
| `crates/aero-app/src/platform.rs` | Windows: floating block = Windows 11 shadow/border/rounding off; page window = rounding and shadow on |
| `crates/aero-app/src/web.rs` | Chromium (CEF): one child window per tab with a page, placed under the 48px row; titles/addresses flow back as events. CEF runs its own thread (`multi_threaded_message_loop`). Stub on non-Windows (no pages) |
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

**Chromium (CEF 158.0.7):** the first Windows build downloads it (~500 MB unpacked) into `third_party/cef/` (set in `.cargo/config.toml`, git-ignored) and copies `libcef.dll` etc. next to the exe. Building it needs **CMake and Ninja on PATH**; on the person's PC they come with VS Build Tools:
```
$cm = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake"
$env:PATH = "$cm\CMake\bin;$cm\Ninja;$env:PATH"
```
The CEF sandbox is off (`default-features = false`): on Windows it needs a separate bootstrap.exe. Browser profile (cookies, logins) is kept in `%LOCALAPPDATA%\Aero\User Data`.
Linux needs `libxkbcommon-x11-0` and OpenGL. Dragging only works under a window manager.

## What works now
- Search bar: type and press Enter (Ctrl+L focuses it). Addresses open directly, anything else searches Google. The window then grows smoothly (0.28 s, ease-out) from the block to 80% of the screen, and switches to the one-row layout with the real page under it. Address pill shows the page's address; click it to type a new one. Tabs take the page's title. Maximize □ appears with a page open. Closing every page tab shrinks back to the block.
- Adaptive row colour (the person's request, from the Firefox add-on "Adaptive Tab Bar Color"): with a page open the top row takes the colour of the page's top edge, read from the screen 4× a second (`platform::page_top_color`, only while Aero is in front) and eased in over 0.25 s. Light rows get dark text. All row colours come from `theme::Palette::on(colour)`; the block stays dark.
- Aero's shortcuts (Ctrl+T/W/L/Tab/1-9, Alt+←) work while a page has the keyboard: CEF's keyboard handler passes them to Aero. Pages use CEF's plain "Alloy" style; Chrome style opened its own windows on Ctrl+T and brought them back on the next start.
- Back: a quiet grey ‹ left of the address pill; dim when the page can't go back, brighter when it can (CEF `on_loading_state_change`). Alt+← does the same.
- White "Log in" button (where the magnifier was): opens Google sign-in in a new tab. No Aero account or profile picture yet.
- The dark-rectangle issue on Windows is fixed (seen on the person's PC).
- See-through frameless window; drag it by the search bar or empty tab-strip space.
- Window buttons: minimize and close, plus maximize with a page open.
- Tabs: click to switch; ×, middle-click or Ctrl+W to close; +, Ctrl+T or double-click empty strip for a new tab; closing the last tab closes the window. Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+1…9.
- Many tabs: tabs stop shrinking at 110px (`MIN_TAB_W`) and the strip scrolls sideways with the mouse wheel or touchpad; the active tab always scrolls into view; + stays at the right end. Each edge fades out (36px) when tabs are hidden past it.

## Known gaps
- Grow target assumes the window is on the main monitor at (0,0).
- Links that open a new window (`target=_blank`) open as a separate plain Chromium window, not an Aero tab.
- No forward/reload buttons yet (on purpose for now: Search, the reference, has none on screen either); no page loading indicator; tab icons are letter tiles, not favicons.
- Pages only on Windows.

## Not done yet (agreed plan, in order)
1. History, bookmarks, downloads, find in page, zoom, print, devtools.
2. Extensions: install from the Chrome Web Store, plus Firefox add-ons (AMO) through a best-effort compatibility layer (manifest translation and a `browser.*` → `chrome.*` shim).
3. Ad/tracker blocking (Brave's `adblock` crate), private windows.
4. Profiles and a password manager; **own sync server** (the person chose this over folder sync).
5. Speed work and a Windows installer.

Still to decide with the person: extension buttons and history on the start screen. (Decided: with a page open the address pill shows the page address, like Chrome.)
