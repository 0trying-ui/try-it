# Ideas from Search: plan (20 Dec 2026)

Looked at searchbrowser.app top to bottom (`design/components/search-site-tour.png`). Search is
a small WebKit browser for the Mac: 14.9 MB on disk, 42 MB at rest, one process, ads blocked,
no account, open source. Its site lists 12 main features and 41 more.

## What Aero already has
Ad blocking, Chrome extensions, page zoom per site, search engine choice, sleeping tabs (Search
lets a tab go after 30 minutes, Aero after 5 to 30), a private window, history, bookmarks, saved
passwords, muting a tab, no account and no AI by default. Aero with no page open is 4 to 10 MB
(no engine running), lower than Search's 42 MB; with pages, the engine (WebView2) is most of it.

## Worth taking (pictures: `design/components/search-ideas.png`)
| # | Idea | What it does | Size of work |
|---|---|---|---|
| 5 | Site shortcuts | "yt cats" searches YouTube, "w", "gh"…; your own list | small (`aero-core/address.rs`) |
| 2 | Hide anything | Click a box away for good on that site, with Undo | small to medium (page script + a per-site list next to the ad lists) |
| 3 | Floating video | A playing video keeps going in a small window over every app when you leave its tab | small, but check first: the engine may only allow it after a click on the page |
| 6 | Address commands | Type "clear history", "settings", "downloads", "print" into the address | small to medium |
| 1 | Reading mode | Just the article on calm paper, Ctrl+Shift+R | medium (needs an article-finding script, adds about 100 KB) |
| 4 | Split view | Two pages side by side under one row | large (two pages in one tab; the side panel's code helps) |

Suggested order: smallest and most used first — 5, 2, 3, 6, 1, 4. Each one: pick its look from
variants, build, check on screen, measure memory, then the next.

## Left out on purpose
Spaces, tab groups, pin and live folders, tabs down the side, the folding column, bringing Arc
over (Aero's idea is one quiet row); translate (WebView2 has no translator built in); passkeys
(WebView2 handles them already); its iPhone app; per-site CSS (for later, if wanted).
