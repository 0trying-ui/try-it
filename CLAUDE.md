# Aero: notes for Claude

Read this first. It sums up the earlier chat that built this project, so you can continue without it.

## The person and how to work with them
- Not a programmer. Use plain words, short explanations, no jargon. Explain *why* when something can't be done.
- They think visually. Show images (mockups, screenshots, GIFs) rather than describing.
- They build **one piece at a time** and check each piece before the next. Don't jump ahead with big unrequested features.
- When they say "give variants", make several **images** of options side by side and let them pick.
- For anything new they will see, don't wait to be asked: first ask how they want it (with picture examples), then show variants, then build the pick (skill `ask-then-variants`). Use installed skills on your own when they fit.
- They sometimes word placement loosely ("on the search bar" meant *above* it). If a layout request is ambiguous, show it rather than guess twice.
- Before anything outward-facing (pushing, creating repos), check they're OK with it.

## What Aero is
A fast, minimal web browser written in Rust, **Windows first** (developed and tested on Linux too). Its main aim (the person's words): small on disk and low on memory, lower than Chrome/Firefox, and fast.
Name history: Ferrum → Plume → **Aero** (the person picked "Aero", meaning light and airy).
Repo: `github.com/0trying-ui/try-it` (public since 18 Dec 2026, branch `main`, MIT licence).

## Design decisions (all chosen by the person)
- **Main reference: "Search"** (github.com/driceroland/Search, a small WebKit browser for macOS by Office Commun). The person called it "the best reference for us". Its idea: nothing in the way — one field, a row of tabs, the page; no toolbar, no start page, no account. Quiet greys, letter tiles, back/forward by keyboard rather than buttons. Helium (Chromium-based, ungoogled, uBlock built in) was also looked at.
- **Engine: WebView2** (Edge's engine, built into Windows), chosen over bundling Chromium (CEF, ~300 MB) to keep Aero small. Ad blocker: ads + trackers + cookie banners. Installer: simple per-user setup, no admin.
- **No background, no window frame.** The window is fully see-through; only one floating block is visible.
- **Window buttons inside the search bar, at its right end:** plain Windows-style minimize (−) and close (×) marks, light grey, dimmer when the window is not focused. No circles, no hover highlight, **no maximize button** (they replaced the macOS circles and the `Ctrl L` hint).
- Double-click-to-maximize on the search bar only works once a web page is open (`page_open` in `chrome.rs`).
- **Search bar:** dark, rounded (16px), "Search Google or type a URL", no key hint. Default search engine: **Google**.
- **With a page open: "one row" layout** (variant 1 of 3, `design/components/clean-1-one-row.png`): one 40px dark strip with profile picture (or white "Log in" button), tabs, address pill (lock + site name only, centred; full address when clicked), then − □ ×. Page below. Window grows smoothly from the floating block to 80% of the screen, centred.
- **Quieter look (Idea A, from Search + Helium's compact layout, `design/components/ideas-from-search-helium.png`):** thin 40px row, grey letter tiles (active a touch lighter), site name only in the pill. The "12 blocked" ad count from that mockup waits for the ad blocker.
- **Tabs: "attached" style** (variant 4 of 5): the tab strip hangs from the bottom of the search bar as one block. Equal-width tabs, active tab lighter with ×, + button at the end.
- Dark theme, font Inter (bundled, OFL licence). **No colour accent: white/black only** (the person removed the orange everywhere on 15 Dec 2026: focus ring, loading line, cursor, error-page buttons, icon).
- **App icon: "Floating A"** (option 2 of `design/components/logo-variants.png`): white A on a dark tile, its crossbar floated off as a dot.
- Mockups: `design/components/current-design.png` is the approved look. The other images there are the variants shown along the way.

## Code layout
| Path | What |
|---|---|
| `crates/aero-core` | Logic with no UI: `tabs.rs` (tab strip model), `address.rs` (typed text → URL or Google search; host/path split for the address pill), `session.rs` (open tabs saved as text), `sites.rs` (visited sites, for finishing their names), `logins.rs` (Firefox CSV, which login belongs to which site), `settings.rs` (saved settings), `extensions.rs` (list of extensions, reading .crx packages). Unit tests in each |
| `crates/aero-app/src/main.rs` | App start, window options, applies actions, grow/shrink between block and page window, per-tab page state (colour, loading, blocked count), saving tabs, crash log |
| `crates/aero-app/src/chrome.rs` | Draws and handles the block and the one-row page layout: window buttons, search bar, tabs (with slide/grow animations), address pill, "N blocked" label, loading line, shortcuts |
| `crates/aero-app/src/theme.rs` | Colours, sizes, fonts, `Palette::on(row colour)` (tested for 4.5:1 text contrast) |
| `crates/aero-app/src/platform.rs` | Windows: window styling (floating block vs page window), moving/resizing in one step, the invisible edges that resize the page window (`resize_edges`), message boxes, locking bytes to the Windows account (DPAPI) |
| `crates/aero-app/src/web.rs` | Pages through **WebView2** (`webview2-com`): one WebView2 per tab inside Aero's window, under the 40px row. Callbacks only queue notes; `Web::events()` acts on them each frame. Also: the script injected into pages (top-edge colour, cosmetic ad hiding, bridge for Aero's error pages), shortcuts from inside pages, popups → tabs, sleeping tabs. Stub on non-Windows |
| `crates/aero-app/src/blocker.rs` | Ad/tracker/cookie-banner blocker (Brave's `adblock` crate). Lists downloaded with Windows' own curl into `%LOCALAPPDATA%\Aero\Filters`, refreshed every 4 days; per-site off switch |
| `crates/aero-app/src/extensions.rs` | Downloads an extension from the Chrome Web Store, checks its key belongs to the id asked for, unpacks it with Windows' own tar |
| `crates/aero-app/src/pages.rs` | Aero's own error pages: offline, site not answering, page crashed, unsafe certificate |
| `crates/aero-app/src/install.rs` | Built-in installer/uninstaller (Windows) |
| `crates/aero-app/assets/` | `page.js` (the script injected into pages), `claude-shim.js`, Inter fonts, app icon (`aero.ico` for the exe via `build.rs` + `embed-resource`; `aero-64.rgba` for the window). Icon made by `design/components/app-icon.js` (Floating A) |
| `design/` | Mockup images and the Node + Playwright scripts that render them (they use the installed Chrome: `channel: 'chrome'`). `aero-vs-chrome.png` = measured memory/disk comparison |
| `docs/audit-2026-12-15.md` | Security and quality check-up: what was fixed, what is still open |
| `.cargo/config.toml` | Builds the C runtime into Aero.exe and loads Windows' libraries only from System32 |
| `.github/workflows/build.yml` | CI: Linux tests, and a Windows build that uploads `Aero.exe` and `AeroSetup.exe` as the artifact **Aero-windows-x64** |

UI is drawn natively with **egui/eframe 0.38** (glow renderer), not HTML. In egui 0.38 use `Id::unique(...)` (`Id::new` is deprecated) and the `App::ui(&mut self, ui, frame)` method.

## Build and run
```
cargo run -p aero-app            # one "New Tab" (plus last time's tabs)
cargo run -p aero-app -- --demo  # four sample tabs, as in the mockup; tabs aren't saved
cargo test --workspace
node crates/aero-app/tests/logins.mjs   # filling in logins, in headless Edge; needs nothing installed
```
**Testing by hand or script:** start the test copy with `LOCALAPPDATA` pointing at a scratch folder. Otherwise it shares the person's real tabs, logins and icons, and clearing `session.txt` between tests deletes their open tabs (this happened on 15 Dec 2026). Scripts that send keys must check that Aero is the front window first, and not take the screen while the person is using the PC.
**On Windows** you need Rust and the MSVC build tools (one-time, about 5–10 GB):
```
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```
Then open a new terminal and run `cargo run -p aero-app`. Nothing else to download: WebView2 comes with Windows 11 (Windows 10 may need the "WebView2 Runtime"; Aero says so if it's missing). The WebView2 loader is linked into the exe.

**Releases:** bump `version` in `Cargo.toml` (and `aero-core` in `crates/aero-app/Cargo.toml`), push, then push a tag `vX.Y.Z`: GitHub builds `AeroSetup.exe` + `AeroSetup.exe.sha256` and publishes the release (the tag must match the version). First release: v0.2.0, 18 Dec 2026. The installed Aero checks GitHub once a day (`update.rs`), downloads a newer release into `%LOCALAPPDATA%\Aero\Update`, checks the SHA-256, and installs it with `--install --quiet --after <pid>` when you close Aero. Not signed yet: Windows warns "unknown publisher". GitHub's build machine has no graphics (Aero needs OpenGL 2), so its check only proves the quiet install.

Release profile: `lto = "fat"`, `opt-level = "s"`, `panic = "abort"`, stripped → about 8 MB.

**Install:** `Aero.exe --install`, or rename/copy the exe to `AeroSetup.exe` and double-click it. It copies itself to `%LOCALAPPDATA%\Programs\Aero\Aero.exe`, adds Start menu and desktop shortcuts and an entry in Settings > Apps (Uninstall runs `Aero.exe --uninstall`, which asks whether to delete browsing data too). No admin rights. Installed on the person's PC on 15 Dec 2026. A local `dist/AeroSetup.exe` (git-ignored) is the file to share.

**Data** lives in `%LOCALAPPDATA%\Aero`: `WebView\` (WebView2 profile: cookies, logins, history), `Filters\` (ad lists), `session.txt` (open tabs), `Icons\` (one small picture per site, for the tabs), `sites.txt` (visited sites: count and name), `logins.dat` (saved passwords, locked with DPAPI), `never-save.txt` (sites not to ask about), `account.img` (your Google picture), `banner.img` (your background picture), `settings.txt`, `extensions.txt` and `Extensions\<id>\` (added extensions), `crash.log`. `User Data\` is the old Chromium (CEF) profile, no longer used.
Linux needs `libxkbcommon-x11-0` and OpenGL. Dragging only works under a window manager.

## What works now
- Search bar: type and press Enter (Ctrl+L focuses it). Addresses open directly, anything else searches Google. The engine starts only once you begin typing (no engine running while idle). The window grows smoothly (0.28 s, ease-out, one `SetWindowPos` per frame) from the block to 80% of the screen (or back to where the page window last was, maximized if it was), and the block turns into the one-row layout as it goes (`chrome::morph`, the person's design): the tab strip rises to become the row, the search bar slides behind it and fades fast, then the address, back and maximize fade in. Shrinking (0.42 s, eased in and out) plays it backwards, with the search bar coming back slowly from behind the tabs. Recorded frame by frame in `design/components/grow-shrink.gif`. While it grows, the page is already laid out at its final size just below the window (`preparing` in `window`), on the first frame before the motion starts (`Grow::prepared`); doing it on the last frame froze the end for 60–80 ms. The page moves to its place at once while the bookmarks row slides, rather than resizing every frame. To time animations: a test copy on a hidden desktop (`CreateDesktopW`) with a temporary frame recorder; its pauses read ~46 ms even when idle, so only compare work per frame there.
- **New tab shrinks to the block** (the person's choice): + or Ctrl+T with pages open shrinks the window back to the floating search block; Enter grows it again. Switching to a tab with a page grows it.
- Pages are hidden until they have something to show (350 ms after content starts arriving, or once parsed), with the row colour behind, so no white flash. A thin loading line (the row's text colour) runs along the bottom of the row while a page loads, then fills and fades.
- Adaptive row colour (from the Firefox add-on "Adaptive Tab Bar Color"): the injected page script reads the colour at the page's top edge (needs 5 of 7 sample points to agree) and posts it; the row eases to it over 0.25 s, per tab. Light rows get dark text.
- Site icons on tabs: WebView2 hands over each page's icon as a picture once the page has finished loading (`FaviconChanged`); until then, and for sites without one, the tab shows a letter tile. Saved per site in `Icons\`, so restored tabs show theirs at once. An icon that blends into the row (GitHub's white one on a white page) gets a small plate behind it (`ICON_PLATE_BELOW`).
- Drag a tab along the row to move it (`Action::MoveTab`); out of the row it gets its own window.
- Tabs animate: slide to new places, a new tab grows in, the active highlight slides (`TAB_SECS` 0.16 s).
- Ad blocker: EasyList + EasyPrivacy + Fanboy cookie list. Network requests blocked (403), plus cosmetic hiding of leftover ad boxes and cookie banners. "N blocked" label in the row; click it to turn blocking off for that site ("Blocking off"), saved in `Filters\off-sites.txt`.
- Error pages: offline, site not answering, page crashed (other tabs fine), unsafe certificate (Go back / quiet "Continue anyway"). Buttons carry a per-run secret so web pages can't press them. If the engine's main process dies, pages are remade when shown. Crash of Aero itself → message box + `crash.log`; tabs are saved every 3 s so they come back.
- Shortcuts, also while a page has the keyboard (WebView2 `AcceleratorKeyPressed`): Ctrl+T/W/L/Tab/Shift+Tab/1–9, Ctrl+Shift+T brings back closed tabs (up to 25, where they were), Ctrl+F finds in the page (the engine's own find; the box takes the address pill's place, Enter / Shift+Enter next / previous, Esc closes), Ctrl+L selects the whole address, Alt+← back, Alt+→ forward, F5 / Ctrl+R reload. No forward button on purpose (like Search).
- Finishes the name of a visited site while you type in the search bar or address (no list; the person's pick). The added part is selected: typing replaces it, Backspace drops it, Enter opens it. Learns only site names, from pages that loaded.
- Downloads: files go to Downloads; a small ring by the address fills, and stays full until clicked (opens the folder with the file selected). "!" = failed. A tab opened only for a download closes itself; closing a tab lets its download finish; closing Aero asks first.
- Saved logins: click an empty login box (or ↓) and the saved names show under it. **The list is Aero's own small window (`chrome::login_list`), never part of the page**: a page could otherwise hide it under a fake button and get the password (tested). With no logins yet it offers "Import from Firefox…" (a CSV the person exports; Aero offers to delete it after). Only https with a good certificate or this PC, exact site (with or without www), never in frames. Newly used passwords: after you log in, Aero asks "Save this password?" (`chrome::save_panel`; Save / Not now / Never here), or offers the new one when it changed. The page script reports a login on submit, Enter or a button (`used:`). WebView2's own saving is off; what it saved earlier still fills in.
- Password list (key icon, `chrome::passwords_panel`): find, show, copy (kept out of clipboard history, wiped after 30 s), add, change, delete, import from Firefox. Windows Hello first (`platform::is_it_you`), again after 5 minutes; PCs without Hello open it straight away. Passwords are in memory only while it's open.
- The panels (passwords, extensions, settings) and the save question close when you press anywhere else.
- Lock only for https with a good certificate; otherwise "Not secure" ("!" when narrow). Site names too long for the pill are cut at the start.
- The page window resizes by its edges and corners (7 px), no smaller than 716×320; in a narrow window the address shrinks, then "N blocked" goes.
- Settings (two-slider mark left of −, on the block and the page row): a small window of its own (`chrome::settings_panel`), kept on the current screen. Search engine (Google / DuckDuckGo / Bing), open last time's tabs or not, ad blocking for every site (open pages reload when next shown), import passwords. Your own background picture behind the block (Choose / Change / Remove, Darken, Position); it fades out as the window grows. Text over it stays readable: `theme::needed_dim` works out the least darkening per picture. "Use less memory" runs the engine with `--disable-gpu --enable-low-end-device-mode` from the next start, doesn't start it while you type, and lets go of all but the most recent hidden tab after 5 min.
- A light page that names no colour scheme is told it's light (`fixScrollbar` in the page script); otherwise the engine gives it a dark scrollbar when Windows is dark. The engine switch `UsedColorSchemeRootScrollbars` did not help.
- Memory by part (15 Dec 2026, as Task Manager counts it): no page 71 MB; example.com 168; Wikipedia 286 = Aero 75, engine 45, graphics 58, the page itself 108. With "Use less memory" 242. Merging engine processes or dropping the spare one saved nothing.
- Extensions (puzzle piece left of settings, on the block and the page row; `chrome::extensions_panel`): on an extension's Chrome Web Store page the list offers "Add …", and the store's own "Add to Chrome" button does the same (the page script answers the store's `chrome.webstorePrivate` calls; the engine would start the install and break it off). Aero downloads and unpacks it, says in plain words whether it can see every site, and asks. On/off, Open (its popup or options page, in a tab), Remove. `give_extensions` in `web.rs` makes the engine match `extensions.txt`; the engine also lists its own built-in ones, which are left alone (no folder in `Extensions\`). Updates: once a day Aero asks the store for newer versions, unpacks them into `Extensions\<id>.next` and puts them in place at the next start (`take_update`); one that newly wants to see every site is not taken. Not yet: popups that act on the current tab, per-extension buttons.
- Memory, total with the engine's helper programs (15 Dec 2026, evening; "before" is the same day). **Low memory is the person's main goal, and they look at WebView2's share, so always give totals with it**; measure before and after anything that could change it. Runs of the same page differ by up to 30 MB.

  | | at first | lighter drawing | + handing memory back (now) | Chrome |
  |---|---|---|---|---|
  | Nothing open (no engine) | 66–71 | 71 | 4–10 | 191 (its new tab) |
  | Google results | ~434 | ~373 | ~205 | not comparable (robot check) |
  | Wikipedia | ~275 | ~247 | ~115 | 226 |
  | Then a new tab (page hidden) | ~207 | 134–186 | 62–97 | |

  Handing back (`tidy_at` in `main.rs`, `platform::hand_back_memory`): 5 s after starting and after each page load, Aero and the engine's helpers (not the pages' own programs) give unused memory back to Windows. Aero's own 71 MB was 52 MB graphics driver, hardly touched after start-up. It lowers memory in use, what Task Manager shows; what's *reserved* stays (Aero ~104 MB). After 20 s of scrolling it was still 51–54 MB instead of 167, at 60 fps, worst frame 34 ms. With it, "Use less memory" no longer shows a gain with one page open; it still lets go of old tabs sooner.

  What helped: `--disable-gpu-rasterization` as standard (scrolling stays 60 fps), and hiding the page while minimized (`App::logic`, as `ui` doesn't run then). What didn't: asking the visible page for low memory, smaller or no JavaScript compilers, a small graphics budget, merging helper programs. The rest is the page itself. Allowing extensions costs nothing; a tiny one adds 10–15 MB.
- Only one Aero runs per data folder (`platform::OnlyAero`, a named lock): starting it again shows the open window, also when minimized. `--demo` is exempt, and a scratch `LOCALAPPDATA` has its own lock.
- Several windows: drag a tab out of the row (14 px) and it gets its own window, which goes on being dragged; drop a window held by its only tab on another window's row and the tab joins it. Ctrl+N opens an empty one. Pages move as they are (`Web::move_to`), never reloading. All windows are one process: `Aero` holds what's shared, `Win` one window's state, and `self.win` is swapped for each window's turn. egui needs its first window, so closing that one makes it take over another's tabs and place (`change_windows`). Ids in `chrome.rs` go through `uid()`, as egui has one memory for all windows. A closed window's tabs come back with Ctrl+Shift+T, and windows closed within 10 s of quitting are saved too; the next start puts all tabs in one window. Two tabs in two windows measured no more memory than in one.
- Side panel beside the page, made for Claude's extension (its picture appears in the row; Ctrl+E): `extensions::side` says which extension has one, `Web::open_side` opens its page as a second WebView. The panel must know the engine's number of the tab it's for, so it first opens the extension's `manifest.json`, finds the page by a mark Aero set on it (`FIND_TAB`), then goes to `sidepanel.html?tabId=…`. One panel per tab (`Aero::sides`); its edge drags, the width is saved. The page makes room at once and the panel slides in once it has something to show (the person's choice, 16 Dec 2026; a version outside the window is set aside in `git stash`). Pages being worked on are drawn below the window when another tab shows, or Claude couldn't photograph them. `assets/claude-shim.js` is put into Aero's copy of the extension (pages and service worker) and fills in tab groups and `tabs.create`, which WebView2 lacks. The engine remembers an extension's background script by version, so when the helper changes Aero has it load the extension again (`extensions::outdated`, marker `aero-loaded.txt`); without that the script never starts and signing in ends in "Authorization failed". The helper also answers "am I in a tab?" with no for the panel, or Claude says it "isn't available on this page"; and it takes the tab off messages the panel sends, or Claude doesn't trust them ("Can't reach Claude in Chrome"; `tests/claude-shim.mjs`). Extensions' tabs are each a "popup" window to the engine.
- With a panel open, the row's right end melts into the panel's own colour (the person's idea, after YouTube's ambient light): eased in behind the address, `chrome::side_glow`, and everything right of the address uses `side_palette`. The colour is read off the screen (`platform::shown_color`), as Claude's panel shows another site inside and its page names a different grey.
- Right-click menus are Aero's own dark window (`chrome::menu`; menu **B** of `design/components/menu-variants.png`, picked 18 Dec 2026): on the address, Copy address / Paste and go / Bookmark / Mute / Print / New private window. Right-click the side panel button to switch between ChatGPT and Claude (option **2**; saved as `panel=` in `settings.txt`). Claude uses its extension's panel when added, else claude.ai. The button shows the real marks without background (`assets/chatgpt-64.rgba`, white, drawn in the row's ink; `assets/claude-64.rgba`, made by `design/components/panel-icons.js`).
- Fixed from the recheck (`docs/recheck-report.md`, 18 Dec 2026): a grow or shrink turned round half way goes back from where it is (`Grow::time_at`); the row's colour fade starts from the plain row, not the last page's colour; Settings stays hidden until measured, then eases between page heights; the page/panel edge is a 6 px gap again (`theme::SIDE_EDGE`), dragged to set the width; right-click menus fade in (0.12 s).
- First start greets you (design **B** of `design/components/greeting-variants.png`, picked 18 Dec 2026; ideas from `docs/browser-ideas-report.md`): with no `settings.txt` yet, "Make Aero yours" opens under the block (`chrome::welcome_panel`, `Panel::Welcome`): search engine, ad blocking, Use less memory, Log in with Google, Import passwords (440 wide). "Start browsing" (or Log in) keeps the choices; Skip or Esc keeps the usual ones; clicking elsewhere does nothing. Either way settings are saved, so it shows once. Not in `--demo` or `--private`. Bookmark import (design C) may follow.
- Default browser: the first-start greeting has "Make Aero my default browser" (on by default; the person's pick, 20 Dec 2026). Start browsing then registers Aero as a browser for this Windows user (`install::make_default`: `StartMenuInternet\Aero`, `AeroURL`/`AeroHTML`, `RegisteredApplications`) and opens Windows' Default apps page at Aero, as Windows lets only the person set it. Uninstall removes those keys. Links Windows hands over (`Aero.exe <url or .html file>`) go into `open.txt`; a second Aero leaves them there and wakes the running one, which opens each in a new tab (`platform::OPEN_ASKED`).
- Aero Lite plan: `docs/lite-plan.md`.
- Zoom: Ctrl + / Ctrl − / Ctrl 0 (also while the page has the keyboard: Aero takes these keys from the engine), remembered per site in `zoom.txt`; "125%" in the address pill. `Web::zoom` reads the zoom back at once, as the engine never sends `ZoomFactorChanged` for zooms asked of it. Ctrl+mouse wheel zooms the page without Aero hearing of it.
- Changing the theme in Settings spreads the new colours in a circle from the button you pressed, over every Aero window (`chrome::reveal`, 0.55 s): each window is pictured in the old colours (egui's `request_screenshot`), the theme switches, and the old picture is laid on top with a growing hole. Off when "Smooth window motion" is off. Web pages themselves aren't in the picture.
- **Glass row** (variant **C** of `design/components/apple-variants.png`, picked 19 Dec 2026 after a recheck against Apple's design rules): with a page open, the row and bookmarks are painted at 72% (`chrome::glass`) over Windows 11's own Mica (`platform::style_window`, `DWMWA_SYSTEMBACKDROP_TYPE`); `platform::glass_tone` picks light or dark Mica to match the row colour. Where Mica isn't available (Windows 10, older 11) the row stays solid. Measured: no memory change (115–120 MB with Wikipedia either way). Mica only shows on screen, not in `PrintWindow` shots.
- Settings, Apple-style (variant **A** of `design/components/settings-apple-variants.png`, picked 20 Dec 2026): the three pages are one full-width pill (`segmented(.., wide)`), choices sit on rounded cards (`chrome::card`, 40 px rows, `hairline` between), and the window is frosted glass over Mica (`platform::glass_panel`, found by its title) with Windows' 8 px corners; solid with 16 px corners where Mica isn't available.
- Choice rows (`chrome::segmented`: search engine, Settings' pages) slide their highlight to the new pick (0.2 s, eased out).
- A page a site sends with an error code (Google's robot check is a 429) is shown, not replaced by Aero's "isn't answering" page.
- Back (a quiet grey ‹, dim when the page can't go back) and Reload (the person asked for it) left of the address pill.
- The page window is dragged by the empty part of the row only, never by tabs or the address; some empty row is always kept. Tests in `chrome.rs` move a pretend mouse over the row (flicker, dragging).
- A new page is drawn just below the window until it's ready, as hidden pages aren't drawn at all. Measured: first paint about 0.22 s after the request, scrolling 60 fps; the engine's own start takes about 1 s, once per run.
- Links that open a new window (`target=_blank`, sign-in popups) open as Aero tabs; one that closes itself takes its tab along, back to the tab before it; popups not started by a click are blocked (WebView2 has Edge's popup blocker off).
- Sleeping tabs: hidden tabs ask for low memory; after 5 min hidden they're paused, after 30 min let go (reload when opened). Not while playing sound.
- Remember tabs: open tabs come back on the next start (in the strip, not loaded until opened), with Aero starting as the block.
- White "Log in" button: opens Google sign-in in a new tab. Once you're signed in it becomes your round Google picture: the page script reads it from Google's own top bar on google.com pages (messages accepted only from https google.com pages, picture only from `lh3.googleusercontent.com`), Aero downloads it with curl and decodes it with Windows' own image decoders (WIC), saved as `account.img`. Signing out on a Google page brings "Log in" back. Password saving and autofill are on.
- See-through frameless window; drag by the search bar or empty tab-strip space. Window buttons: − and ×, plus □ with a page open. Many tabs scroll sideways with edge fades.
- Measured on the person's PC (15 Dec 2026, private memory incl. helpers): Wikipedia 204 MB vs Chrome 227; Wikipedia+GitHub 252 vs 304; CNN 591 vs 1156 (36 blocked); disk 8 MB vs 527 MB. Aero's own process is ~63 MB with no page (mostly the graphics driver for the bar; the ad lists cost almost nothing).

## Known gaps
- Grow target assumes the window is on the main monitor at (0,0).
- Pages only on Windows.
- Claude Security's commands only run when the person types them; the check-up in `docs/` was done with other tools.
- Passwords WebView2 saved before 15 Dec 2026 can't be seen or deleted in Aero's list.

## Not done yet (agreed plan, in order)
Designs picked on 18 Dec 2026 (pictures in `design/components/next-*.png`, made by `next-design-variants.html` and `private-variants.html`):
- **History B:** click the empty search bar on the block and the latest pages show under it; typing narrows them. Ctrl+H too.
- **Bookmarks C:** a slim second row of bookmarks (site icon + name) under the main row, 28 px.
- **Zoom A:** Ctrl + / Ctrl −, remembered per site; a small "125%" inside the address pill when not 100%, click it to reset.
- **Private window E + F:** opens as the block saying "Search privately · history isn't saved"; with a page, the row has faint diagonal stripes and a crossed-out eye with "Private" where Log in is. Ctrl+Shift+N. Black/white/grey only.
- **Aero Lite B:** a separate app, to be made after Aero is fixed (the person's choice, 19 Dec 2026): one quiet row (tabs as plain text, address, window buttons), no extensions, passwords, Claude panel or background picture; pages in background tabs let go at once. Its `--lite` mode was taken out of Aero; installing Aero now removes the old "Aero Lite" shortcut.
- Done (checked on screen 20 Dec 2026): Settings window variant **A** of `design/components/settings-variants.png` (picked 18 Dec 2026): ChatGPT's three pages (Appearance / Browsing / Privacy) kept as tabs on top, 16px corners, as tall as its page, grey headings above their controls, on/off switches (`chrome::switch`), a hand-drawn slider (`track_slider`), plain ×.

1. History, bookmarks, zoom, print, devtools.
2. Extensions: the first version is in (see above). Left: Firefox add-ons through a best-effort compatibility layer.
3. Private windows.
4. Profiles (the password manager is in); **own sync server** (the person chose this over folder sync).

Still to decide with the person: history on the start screen. (Decided: with a page open the address pill shows the page address, like Chrome.)
