# Prompt: full recheck of Aero

Copy everything below the line into the other model.

---

You are checking a web browser called **Aero** for problems. Find them, prove each one, and report. **Do not fix anything** unless I say so afterwards.

## What Aero is

- A small, fast Windows browser written in Rust.
- Its own buttons and rows are drawn with egui 0.38. The web pages are shown by WebView2, Edge's engine.
- The code is in `C:\.aero`. **Read `C:\.aero\CLAUDE.md` first.** It describes every feature, every design decision and how to test. The design pictures I approved are in `design/components/`. The main one is `current-design.png`.
- I am not a programmer. Write the report in plain words, and show pictures, GIFs or short videos of each problem.

## Safety rules (must follow)

1. **Never run Aero with my real data.** Start every test copy with `LOCALAPPDATA` pointing at a new empty folder. Otherwise you share my real tabs, logins and passwords, and you could delete my open tabs.
   PowerShell:
   `$env:LOCALAPPDATA = "C:\aero-test\data"; Start-Process C:\.aero\target\release\aero-app.exe`
2. Build it with `cargo build --release -p aero-app` and run the tests with `cargo test --workspace`.
3. Before a script sends keys or clicks, check that the Aero test window is the front window. Don't take over the screen while I'm using the PC.
4. Don't push, publish or sign in to any account. Don't type real passwords.

## What to check

Go through **every** feature listed in CLAUDE.md, under "What works now". For each one:

- **Does it work?** Try it the normal way and the unusual way.
- **Animations:** record a video and look at it frame by frame. Is any frame missing, does anything jump, flash white, stutter or freeze, or is an animation missing where one should be? Check it in all of these situations:
  - growing from the search block to a page window, and shrinking back
  - new tab (+ / Ctrl+T) and closing a tab, in a normal, a maximized and a fullscreen window (F11)
  - switching tabs, and dragging a tab along the row and out of it into a new window
  - the bookmarks row, the side panel (ChatGPT / Claude) and the Settings window opening
  - the history list under the search bar, and the right-click menus
  - the loading line, and the row's colour changing to match each page's top colour
- **Fast clicking:** click every button many times very fast, and press shortcuts while an animation is still running. Examples: Ctrl+T then Ctrl+W at once, + five times quickly, F11 twice quickly, opening and closing the side panel quickly, closing the last tab while the window is growing. Look for crashes, stuck windows, wrong sizes, a frozen page or a blank page.
- **Looks:** does everything match the approved pictures in `design/components/`? Look for text you can't read, things that overlap, wrong colours (Aero uses black, white and grey only, with no colour accent), and the pop-up windows (menus, lists, Settings) with grey or black boxes around them.
- **Light and dark pages:** visit white sites (Wikipedia, Google) and dark sites (GitHub in dark mode, YouTube). The top row must take the page's colour, with readable text.
- **Memory:** low memory use is the main goal. Measure the total memory of Aero **and all its WebView2 helper programs** together, with nothing open, with Wikipedia open, and after closing tabs. Compare with the numbers in CLAUDE.md.
- **Code:** read `crates/aero-app/src/main.rs`, `chrome.rs` and `web.rs`, looking for bugs that the tests above might miss: things that can crash, leak memory, or get stuck.

## Report

For each problem:

1. **What happens:** one or two plain sentences.
2. **How to make it happen:** exact steps.
3. **Proof:** a screenshot, GIF or video file, and the frame times if it's an animation.
4. **How bad it is:** breaks something / looks wrong / small.
5. **Where in the code it probably is:** file and line.

List the worst problems first. At the end, list what you could not check. Save the report as `C:\.aero\docs\recheck-report.md`, with the pictures in `C:\.aero\docs\recheck\`.
