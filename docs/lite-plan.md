# Aero Lite: plan (20 Dec 2026)

A second, separate app beside Aero, for the least memory. Design **B, "One quiet row"**
(`design/components/next-lite.png`, picked 18 Dec 2026): one row with tabs as plain text,
the address, and − □ ×. Same engine (WebView2), so a page costs the same as in Aero; Lite
saves by keeping only the page you look at, and by leaving out everything optional.

## What Lite has
- Starts as Aero's floating search block, which grows into the window when a page opens.
- One 40px row: tabs as plain text (active one on a light pill), address pill (site name,
  full address when clicked), − □ ×. Drag the window by the empty row.
- Type an address or a search in the pill. Back with Alt+←, reload with F5.
- Shortcuts: Ctrl+T/W/L/Tab/1–9, Ctrl+Shift+T, Ctrl+F, zoom.
- The ad blocker (it saves memory on ad-heavy pages and costs about 1 MB).
- Tabs remembered for next time, not loaded until opened.
- Its own installer, Start menu entry, uninstall entry and self-update.

## What Lite leaves out
Extensions, the Claude/ChatGPT side panel, saved passwords and the password list, the
background picture, the theme reveal, bookmarks row, glass, the Log in picture, history list.

## How it saves memory
- Hidden tabs are let go **at once** (Aero waits 5 to 30 minutes). Going back to one reloads it.
- The engine starts without extension support and with Aero's "Use less memory" switches on.
- No engine at all until the first page is opened (as in Aero).
- Goal to measure against Aero: Wikipedia + 3 hidden tabs, total with the engine's helpers.

## Steps (one at a time, each checked before the next)
1. **Share Aero's engine parts.** Aero's `web.rs`, `platform.rs`, `blocker.rs`, `pages.rs`,
   `theme.rs`, `install.rs`, `update.rs` move behind a small library inside `aero-app`, so
   both apps use the same code. Aero itself must not change: same tests, same size, same memory.
2. **New app `crates/aero-lite`.** Its own short `main.rs` and row drawing, using the shared
   parts and `aero-core` (tabs, address, session, settings). First goal: the row and one page.
3. **Tabs**: plain-text tabs, switching, closing, remembered tabs, hidden tabs let go at once.
4. **Its own identity**: name "Aero Lite", data in `%LOCALAPPDATA%\AeroLite` (its own cookies
   and tabs, so both apps can run at once), its own icon (picture variants first), its own
   installer and uninstall entry.
5. **Releases**: GitHub builds `AeroLiteSetup.exe` next to `AeroSetup.exe` from the same tag;
   Lite updates itself like Aero.
6. **Measure** memory and disk against Aero and Chrome, and write the numbers down.

## Decided (20 Dec 2026)
- Ad blocker: kept in Lite.
- With no page open: Aero's floating block, growing into the window like Aero.
- Data: apart from Aero (`%LOCALAPPDATA%\AeroLite`), so both can run at once.
