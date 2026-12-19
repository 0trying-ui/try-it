# Prompt for Codex: learn from other browsers

Copy everything below the line into Codex.

---

You are reviewing other web browsers to find ideas for **Aero**, a small browser in this repo. **Do not change any code.** Your job is research and a written report with pictures.

## First, read about Aero

Read `CLAUDE.md` in the repo root from top to bottom. It explains what Aero is, every design decision the owner has made, what already works, and what is planned. Also look at `design/components/current-design.png` (the approved look) and the `design/components/next-*.png` pictures (features already planned).

Key facts, in short:
- Aero is written in Rust and runs on Windows. It shows web pages through WebView2 (Edge's engine) and draws its own small interface with egui.
- **The owner's main goal is low memory and small size**: lower than Chrome and Firefox, and fast. Every idea must say what it costs in memory and disk.
- The look is copied in spirit from **"Search"** (github.com/driceroland/Search): nothing in the way. One search field, one row of tabs, then the page. No toolbar, no start page full of tiles, no account required. Grey and black and white only, no colour accent.
- The owner is not a programmer. They think in pictures and build one small piece at a time.

## What to do

1. **Look at these browsers**, using their websites, docs, release notes, reviews and screenshots or videos of them in use:
   Chrome, Edge, Firefox, Safari, Brave, Vivaldi, Opera / Opera GX, Arc, Dia, Zen, Floorp, Orion, Helium, Search (driceroland), Min, SigmaOS, Ladybird, and any other small or new browser you find worth a look.

2. **Study these moments and parts in each one:**
   - **The very first start.** What the person sees the first time they open it: welcome or greeting screen, quick setup questions (theme, search engine, ad blocking, layout), importing bookmarks, passwords and history from another browser, asking to become the default browser, sign-in offers. How many steps, how long it takes, what can be skipped. This is the most important part of the review.
   - The new tab and start screen.
   - Tabs: grouping, sleeping, pinning, vertical tabs, closing many at once, searching open tabs.
   - Command bar or quick search ("type to do anything").
   - Privacy and blocking: how it is shown and switched per site.
   - Memory and battery saving: what they do, and how they tell the person.
   - Settings: how they are laid out and how quick they are to find.
   - Small touches people love: shortcuts, gestures, split view, picture-in-picture, reading mode, notes, screenshot tools, link preview, etc.
   - Updates and "what's new" messages.

3. **Pick the ideas that fit Aero.** Throw out anything that goes against the owner's choices in `CLAUDE.md` (extra toolbars, colour accents, required accounts, heavy start pages) unless you can make a quiet version of it. Skip anything already done or already in the "Not done yet" list in `CLAUDE.md`, but say if another browser does a planned feature in a better way.

4. **For the first-start greeting, design 3 versions for Aero** that fit its look: the floating dark search block, Inter font, grey/black/white, 16 px corners. Keep it short: at most 3 to 4 screens, every one skippable. Ideas to consider: search engine choice, ad blocking on/off, import from Chrome/Edge/Firefox, background picture, "use less memory", make Aero the default browser. Draw each version as a picture. Use HTML rendered with Playwright, the way the existing scripts in `design/components/*.js` do it (they use the installed Chrome: `channel: 'chrome'`). Save the pictures as `design/components/greeting-variants.png` and the script as `design/components/greeting-variants.js`.

## What to hand back

Write the report to `docs/browser-ideas-report.md`, in **plain, simple English** with short sentences and no jargon. Explain any technical word the first time you use it.

Use this structure:

1. **Summary**: the 5 best ideas for Aero, one line each.
2. **First start: how others do it.** A short table: browser, number of steps, what it asks, can it be skipped, time to finish. Then what works and what annoys people. Quote real user complaints or praise if you find them, with links.
3. **Greeting for Aero.** Your 3 versions, with the picture, and what each one asks and why.
4. **Other ideas**, grouped by area (tabs, privacy, memory, etc.). For each idea:
   - **What**: one or two sentences.
   - **Seen in**: which browsers, with a link to a source.
   - **Why it fits Aero**: one sentence.
   - **Cost**: a guess at the extra memory and disk, and whether it would make Aero start slower.
   - **Work**: small, medium or large, and whether WebView2 can do it at all. If WebView2 cannot, say so plainly.
   - **Picture**: only where a picture helps. Save it in `design/components/` and link it.
5. **Ideas rejected**, one line each with the reason (to show they were considered).
6. **Sources**: every link you used.

Rank the ideas in each group, best for Aero first. Be honest: if something is only good in a big browser, say it does not fit. Do not invent facts about a browser. If you can't check something, say so.

When you are done, list the files you created. Do not edit `CLAUDE.md` or any code, and do not commit or push.
