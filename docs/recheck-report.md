# Aero recheck · 18 December 2026

**The most visible repeatable problems were a sudden window collapse and a white toolbar flash.** The most important wording issue was a private window promising that nothing is saved. A bookmark survived. No app fixes were made.

The release built successfully. [All 62 Rust tests passed](recheck/recheck-tests.log). Two local JavaScript checks also passed for simulated media tracks and the extension helper. None of those results establishes that the screen always displays the right picture.

## How to read the evidence

Every launch used a new, empty LOCALAPPDATA folder on a separate, invisible Windows desktop. No real profile, passwords, sign-ins or desktop input were used. I ran the unmodified release for idle memory. For the other runs I used copies with a timer, a recorder and direct calls to Aero's own commands. This exercises what the buttons do, while leaving their physical click targets and keyboard delivery untested. The steps below give the equivalent user actions.

Window measurements come from Windows. Pictures come directly from Aero's drawing code at 125% scaling. The videos show **only the top of the window**. The blank area below the toolbar is the background behind the web page. It cannot prove that a page went blank. Times are milliseconds from each run's start. Use the printed times because MP4 playback is rounded to video frames, and recording changes timing. The popup captures use a separate test build with recording added to a local copy of the drawing library.

## 1. Private window says “nothing is saved” but keeps bookmarks

**Breaks something · confirmed** — The private window promises more than it delivers. A page deliberately bookmarked there appeared in the normal window and stayed in the test profile. This test found no evidence that ordinary private visits were automatically saved.

**Repeat** — Keep a normal window open. Open a private window with Ctrl+Shift+N, visit a different page, press Ctrl+D, then close the private window. Look at the normal bookmarks row.

**Proof** — The picture shows the promise, the private tab and the bookmark in the normal window at 9,943 ms. The [saved file](recheck/test-bookmark.txt) contains the local page's name and address.

![Private bookmark in both windows](recheck/private.png)

**Likely location** — [chrome.rs line 165](../crates/aero-app/src/chrome.rs#L165) makes the promise. [main.rs lines 540–544](../crates/aero-app/src/main.rs#L540) and [734–738](../crates/aero-app/src/main.rs#L734) save the shared bookmark list. Keeping intentional bookmarks may be a design choice. The misleading promise is the problem.

## 2. Opening ChatGPT coincided with two long pauses

**Breaks something if visible on the main desktop · recorded twice, cause uncertain** — The recorder got no new Aero frame for 4.875 seconds in one run and 4.362 seconds in another. A scheduled close ran late both times. A separate run without the extra popup recorder did not show a comparable gap. This is a possible freeze, with no evidence of a crash.

**Repeat** — Open a page, open ChatGPT from the toolbar and try to close the panel about 2.7 seconds later. Repeat with the panel initially closed. No login is needed for the window timing test.

**Proof** — Consecutive times were [12,430 → 17,305 ms](recheck/panel-1-qa.log.txt) and [12,337 → 16,699 ms](recheck/panel-2-qa.log.txt). Both first recorded panel positions were already fully open at x=1,036 with width 500. No intermediate opening position was captured. [First position log](recheck/panel-1-side.log.txt) · [Second position log](recheck/panel-2-side.log.txt)

![Consecutive toolbar frames across the gaps](recheck/stall.png)

**Likely location to investigate** — [main.rs lines 2463–2492](../crates/aero-app/src/main.rs#L2463) waits for the panel and calculates its 200 ms slide. [web.rs lines 679–710](../crates/aero-app/src/web.rs#L679) moves and shows the web views. The gaps exceed the entire slide. These measurements cannot distinguish a browser delay from a WebView2 or recording delay.

## 3. Quickly closing a new tab makes the window collapse and bounce back

**Looks wrong · confirmed twice** — Reversing the shrink makes the window jump straight to the size of the small search block. It then grows back. The original page survived both times.

**Repeat** — In a normal, unmaximized window, open a page. Press Ctrl+T and then Ctrl+W within about 60–150 ms, before the window finishes shrinking.

**Proof** — At 2,585 → 2,603 ms the window fell from 1,476 × 805 to 800 × 128. At 14,607 → 14,633 ms it fell from 1,536 × 864 to 800 × 128. [Slow replay](recheck/snap.gif) · [Frame strip](recheck/snap.png) · [Windows measurements](recheck/ui.txt)

![Measured height before and after closing the tab](recheck/height.png)

**Likely location** — [main.rs lines 1634–1653](../crates/aero-app/src/main.rs#L1634) starts each growth at a fixed small size even when the previous shrink has barely begun. [Lines 1671–1677](../crates/aero-app/src/main.rs#L1671) apply that size to the window.

## 4. A dark page briefly gets a white toolbar

**Looks wrong · confirmed twice** — When going from a white page to a new dark page, the toolbar went dark, flashed bright white and then faded back to dark. This was visible in Aero's own toolbar pixels.

**Repeat** — Start in dark mode with page colours and motion enabled. Open a white page, let its toolbar turn white, open a new tab, wait for the small block, then open a page with a solid dark top edge. I used local pages with white and #141414 backgrounds.

**Proof** — At 5,073 ms the toolbar was dark. At 5,120 ms it was white, at 5,174 ms it was grey and by 5,410 ms it was dark again. The second run hit white at 13,659 ms and dark at 13,912 ms. [Slow replay](recheck/flash.gif) · [Second run measurements](recheck/more-frames.csv)

![Actual toolbar colours over time](recheck/flash.png)

**Likely location** — [main.rs lines 1705–1719](../crates/aero-app/src/main.rs#L1705) returns the default colour while the window is changing size. The next page can resume the old colour transition using the same saved value.

## 5. Settings opens too tall and then snaps shorter

**Looks wrong · confirmed** — On first opening, Settings had a large empty area below the last control. The window then lost 307 pixels of height in one step.

**Repeat** — Start with a fresh profile. Open Settings and watch the bottom edge of Appearance without changing any controls.

**Proof** — At 2,310 and 2,407 ms the window was 425 × 700. At 2,504 ms it was 425 × 393. A second opening on Browsing also changed height, from 393 to 480 pixels at 4,803 → 4,903 ms. [Popup recording](recheck/settings.gif)

![Settings before and after the first resize](recheck/settings.png)

**Likely location** — [chrome.rs lines 723–730](../crates/aero-app/src/chrome.rs#L723) chooses the starting size. [Lines 766–782](../crates/aero-app/src/chrome.rs#L766) measure the contents later. Both categories use the same remembered height.

## 6. The panel divider has no drag control

**Looks wrong · confirmed in code, physical drag untested** — The project notes say the divider drags and remembers its width. Aero draws the line, but the current code takes the width from Settings and has no drag handler on that line.

**Repeat** — Open the side panel beside a page. Try dragging the dividing line left or right. Compare with the width control in Settings → Browsing.

**Proof** — The recorded split was 1,035 pixels for the page, one for the line and 500 for the panel. The image combines the actual Settings frame with source excerpts and measured positions. The measurements document the split. The missing drag control is a code finding.

![Width calculation and settings control](recheck/divider.png)

**Likely location** — [main.rs lines 2463–2492](../crates/aero-app/src/main.rs#L2463) and [2107–2115](../crates/aero-app/src/main.rs#L2107). The only width adjustment found was the slider in [chrome.rs line 846](../crates/aero-app/src/chrome.rs#L846).

## 7. ChatGPT’s width setting says “Claude panel width”

**Small · confirmed** — The provider menu shows ChatGPT selected. The one shared width control still names Claude.

**Repeat** — With ChatGPT selected, open Settings → Browsing and look under Tabs.

**Proof** — These frames came from the same profile. The menu at 6,608 ms confirms the selection. No provider change occurred between the two pictures.

![ChatGPT selected and the Claude label](recheck/panel.png)

**Likely location** — [chrome.rs lines 844–847](../crates/aero-app/src/chrome.rs#L844) always use that label. [main.rs line 2470](../crates/aero-app/src/main.rs#L2470) reads the same value for both providers.

## 8. Right-click menus appear all at once

**Small · confirmed in the renderer** — Unlike the history list, the address and provider menus start fully drawn. This is a missing transition if smooth opening is intended. The approved still pictures do not specify a duration.

**Repeat** — With smooth motion on, right-click the address, then the panel button. Compare with opening history.

**Proof** — The address menu was full size and opaque from 5,404 ms through 5,547 ms. The provider menu was fully drawn at 6,608 ms. [Menu recording](recheck/menu.gif) · [History recording](recheck/history.gif) · [Side-by-side frame evidence](recheck/menus.png)

**Likely location** — [chrome.rs lines 2247–2280](../crates/aero-app/src/chrome.rs#L2247) draws the complete menu immediately. [Lines 1317–1324](../crates/aero-app/src/chrome.rs#L1317) apply motion and opacity to history.

## Memory including WebView2

I counted Aero and all its WebView2 descendants together. The main figure is private memory currently in RAM, in 1,048,576-byte units. The last column includes shared memory and can count the same memory in several processes. Compare the private column with the evening table in CLAUDE.md. These are individual samples from one machine.

| State | Sample | Helpers | Private total | Project reference | Total including shared |
|---|---:|---:|---:|---:|---:|
| Empty release after settling | 9.83 s | 0 | 2.6 MB | 4–10 MB | 7.5 MB |
| Wikipedia main page | 20.58 s | 6 | 113.1 MB | about 115 MB | 373.8 MB |
| New tab, Wikipedia hidden | 25.00 s | 6 | 92.9 MB | 62–97 MB | 318.0 MB |
| Wikipedia closed, empty tab left | 38.58 s | 0 | 6.3 MB | no separate target | 15.1 MB |

![Total private memory](recheck/memory.png)

The empty release used 64.1 MB at 1.42 s before returning memory. Wikipedia reached 142.1 MB at 21.08 s. The hidden total later dropped to 7.6 MB at 25.95 s while six helpers still existed. All six were gone at 31.64 s. **No persistent increase was demonstrated in this short run.** This cannot rule out a slow leak. The page run used a release copy with action logging and no screenshot recording.

[Empty release samples](recheck/qa-idle.csv) · [Page samples](recheck/qa-mem.csv) · [Page events](recheck/mem.txt). Columns in the sample files are seconds since launch, process count including Aero, Aero private MB, combined private MB and combined resident MB.

## Other checks and recordings

| Area | Result and evidence |
|---|---|
| Search block, first page, shrink and tabs | [Window video](recheck/ui.mp4) and [492 frame readings](recheck/ui-frames.csv). First navigation at 696 ms. Normal shrink began at 3,632 ms and reached 860 × 198 at 4,043 ms. Tab switch at 6,215 ms and reorder at 6,942 ms. Five new-tab commands from 15,503 to 15,649 ms grew the count from two to seven. Closing, reopening and detaching followed. The original window kept running. |
| Maximize and F11 | Maximized new tab at 8,243 ms, close at 9,062 ms. F11 at 9,814 ms, new tab at 10,631 ms, close at 11,423 ms and restore at 12,112 ms. The outer size stayed constant within each mode. Two F11 commands 44 ms apart returned to normal. [Full-size search block image](recheck/fullscreen.png) from the [motion-off run](recheck/capture-off.txt). The physical screen issue remains unverified. |
| Closing the last tab while growing | The [last-window trace](recheck/last.txt) ends at the close command, 833 ms into the test. No crash file was observed. |
| Address, find, zoom, bookmarks, reload, back, forward, blocking and panel toggles | [Tools video](recheck/extras.mp4) · [391 readings](recheck/extras-frames.csv) · [Selected frames](recheck/tools.png). Zoom returned to 100%, the bookmark row appeared, the blocker label changed and Back then Forward restored the white then dark local pages. Find commands ran. Match selection inside the page was outside the recording. |
| History, settings, extension list and menus | [Popup pictures](recheck/menus.png) and [second video](recheck/more.mp4). A local port with no server produced the expected “isn't answering” tab title. [447 readings](recheck/more-frames.csv). The menu was opened at a chosen screen position without moving the mouse. |
| Page colours, loading line, site icons | [Public-site video](recheck/sites.mp4) · [447 readings](recheck/sites-frames.csv) · [Toolbar pictures](recheck/sites.png). Google and GitHub had dark rows. YouTube and Wikipedia had light rows. The text changed with the background. The loading line and icons appeared. The page bodies were outside the capture, so exact colour agreement with those sites is unverified. |
| Approved designs | Compared the [start block](recheck/start.png) with [current design](../design/components/current-design.png), [menu B and provider choice 2](../design/components/menu-variants.png) and [Settings A](../design/components/settings-variants.png). The current block has login and utility buttons absent from the older picture. CLAUDE.md explicitly describes these newer controls. The provider mark is orange as supplied in the design. I did not count either difference as a defect. |
| Logic and code review | Reviewed layout, input, closing, panel and memory paths in main.rs, chrome.rs and web.rs. The automated suite covers URL handling, saved sessions, tab order and pins, simulated drag and address focus, single-instance locking, settings, history, zoom, saved login matching, filter rules, extension packages, updates, contrast and the sleeping-tab rule. [Build result](recheck/recheck-build.log) · [Individual tests](recheck/recheck-tests.log). |

## What I could not check

- I could not safely send real keys or clicks to a foreground test window on the hidden desktop. The timed commands do not verify every button under rapid clicking, mouse release during drags, joining windows by hand, tab scrolling, edge resizing, address selection and typing, autocomplete, clipboard actions, keyboard focus inside web pages, menu dismissal or every shortcut. I did not run the headless login script that dispatches mouse events.
- I could not see what a physical monitor shows when video fullscreen and F11 interact. A correct screenshot does not settle the earlier blank-screen report. I also could not confirm Windows shadow boxes, white flashes inside WebView2, real monitor smoothness, every animation frame, or every approved design and display scale. A window capture attempt returned part of Codex. I discarded those images and used only Aero's internal frames.
- The public sites chose their own themes. Google appeared dark and YouTube light. I did not force the opposite themes or verify every light and dark combination. I did not test custom background pictures, every search provider or every Settings combination.
- No Google, ChatGPT or Claude sign-in, live Claude extension, account pictures, real password handling, Hello, CSV import, external extension installation or updating, real media devices, screen sharing, printing or file downloads. Automatic approval review rejected a further combined private-window and assistant test because of the assistant action. I removed that action and completed the private bookmark check using localhost only.
- No deliberate browser or engine crashes, unsafe certificate bypass, full offline test, live popup permissions, real download cancellation, timed clipboard wipe, full session restart with the same profile, real repeated-instance handoff or long-running memory test. Sleep at 5 and 30 minutes, audio exceptions and low-memory mode remain unverified in a running browser. Code review was targeted and cannot rule out other crash or memory paths.
