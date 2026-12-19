# Ideas for Aero

## 1. Summary

1. **Open straight into search.** Show one removable welcome row. Typing should work on the first keystroke.
2. **Find a tab before opening another copy.** Put “Switch to tab” beside an exact match in the existing search list.
3. **Let people free memory now.** Offer “Unload tab” for a background page and explain what will reload.
4. **Try a site without blocking once.** Restore protection automatically when the test ends.
5. **Preview a bookmark import.** Show how many links are new and how many Aero will skip before saving anything.

**Build A first.** Let “Set up Aero” open the existing Settings window until there is a reason to build B. That would make the first screen useful even if nothing else in this report ships.

## 2. First start across browsers

I compared official guides, published setup screens, browser source files, reviews and release notes. I did not run timed installations. A first run can change with the country, operating system, previous browser and version. For example, Brave can add a profile picker when it finds several people using the old browser.

**How to read the table.** A prompt is one decision. Several prompts can share a screen. Counts labelled “topics” describe what the sources show, not required clicks. Times marked ~ are my planning estimates for reading the named prompts and accepting the obvious choices, about 5–10 seconds per simple decision. They exclude installation, signing in, file transfer and Windows settings. A dash means the evidence was too thin for a useful estimate. No time here is a stopwatch result.

| Browser | What I could count | What someone sees or chooses | Can they skip? | Estimated time |
|---|---|---|---|---|
| [Chrome][chrome] | Intro plus conditional steps | Sign-in choice. Some regions also get a search choice. | [Sign-in is optional][google]. Other steps vary. | ~5–20 s for those choices |
| [Edge][edge] | Several screens, at least 3 topics | Account data, moving history, appearance. | [Managed PCs can hide the flow][edgepolicy]. No universal one-click skip verified. | ~15–30 s for those topics |
| [Firefox][ff] | Varies by installation | Quick setup, import, language or a backup if found. A returning user can get different screens. | Some screens have Skip. [Import is available later][ffimport]. | — |
| [Safari on Mac][safari] | 1 conditional prompt | After Chrome or Firefox, a question at the bottom of the start page about keeping imported data. | Can remove it or decide later. | ~5–10 s |
| [Brave][brave] | 3 core screens in the documented design, up to 2 extra | Default browser, import or theme, diagnostics. Choosing a profile and confirming import can add screens. | Default and import can be skipped. This is a documented build. | ~15–50 s |
| [Vivaldi][vivaldi] | 4 setup topics in a [reviewed version][vivaldireview] | Import, blocking, theme and tab position. An [earlier version][vivaldi4] offered three layout presets. | Can customize later. Whole-flow skip unclear. | ~20–40 s for the four |
| [Opera][opera] | 1 optional Easy Setup panel | Start-page shortcuts, appearance and browser preferences. | Can leave the panel closed. Full first-run count unknown. | — |
| [Opera GX][gx] | 4+ topics in a pictured walkthrough | Theme, sounds and visual effects, gaming controls, ad blocking. | Yes, a Skip tutorial link. | ~5 s to skip, ~20–40 s for four choices |
| [Arc][arc] | New account path closed in the cited notice | The help centre says existing users can download it but new accounts cannot be created. | No current new-account flow to compare. | — |
| [Dia][dia] | 3 guide steps, 2 about setup | Account, optional import, then a suggested first chat. The guide is not a screen count. | Import yes. Account skip unverified. | — |
| [Zen][zen] | 3 documented choices | Import bookmarks, make default, choose search. | Skip unclear in the reviewed build. | ~15–30 s |
| [Floorp][floorpreview] | Quick setup pictured | A short setup wizard. [Bookmarks and history can come later][floorp]. | No account needed for import. Full skip unclear. | — |
| [Orion][orionreview] | 1 video and a search choice | Introduction and search provider list. [File import is available separately][orionimport]. | Video skip unverified. | — |
| [Helium][heliumsetup] | 1 shortcut or a longer route | Defaults or detailed setup. Services, search, import permission, password manager and default browser appear in the setup text. | Defaults skips details and enables Helium services. | ~5–10 s to choose defaults |
| [Search][search] | Welcome screen confirmed | Includes an iCloud sync switch on new installs. No separate Search account. | Full sequence unclear. | — |
| [Min][min] | 1 published tour page | The tour explains the search field, tabs and groups called Tasks. | I could not verify if this page always opens. | — |
| [SigmaOS][sigma] | — | The product page explains workspaces and separate sign-ins. I could not verify a fresh setup sequence. | Unknown | — |
| [Ladybird][lady] | — | The public alpha, an early test version, covers macOS and Linux. I found no reliable Windows setup walkthrough. | Unknown | — |
| [DuckDuckGo for Windows][duck] | Welcome and 2 optional decisions in a walkthrough | Privacy introduction, import and default browser. | Can browse without importing or changing the default. | ~10–20 s for those decisions |

### What helps and what gets in the way

- **Keep the exit beside the choice.** A [Zen user][zenuser] asked for a way to skip setup “with some default settings”. Another person in the same thread wanted more search choices. A short route and a detailed route solve different problems.
- **Show only relevant questions.** Firefox can change its screens when there is a backup. Brave asks which profile to use only when that choice exists. Aero can go further by waiting for someone to choose a file.
- **Give people time to trust the browser.** Safari's small prompt leaves the start page useful. The [Opera GX reviewer][gx] liked the guided steps and called them “a very straightforward way of customizing the browser”. Keep that help optional.
- **Say what defaults do.** Helium actually spells out what its shortcut enables. In Aero the short explanation could be “Google search · Ad blocking on”. Skipping should never start an import, open Windows settings or enroll anyone in a service.
- **Let people return.** A user who skips because they need one link now may want to move their bookmarks tomorrow. Put the same import action in Settings. Never replay setup after an ordinary update.

### What happens on the second new tab?

This is where a helpful welcome can become clutter. [Chrome][cstart] can show shortcuts, [Edge][estart] has quick links and a feed, and [Firefox][fstart] can show shortcuts, articles and recent activity. [Safari][sstart] offers favourites and a privacy summary. [Vivaldi][vstart] goes further with a dashboard of widgets, small tools that live on the page.

For Aero, keep the second new tab identical to the hundredth. Show the search block. Only reveal recent sites on deliberate focus, as in the chosen history design. Never make a background request to fill an empty block. [Zen's compact mode][compact] is a useful reminder that removing controls can also hide how to get them back. Leave the settings button visible.

### What else stood out

| Browser family | Useful details beyond setup | What that suggests for Aero |
|---|---|---|
| Chrome, Edge and Firefox | [Search among open tabs][ctabs], [show inactive tabs][cmemory], [save energy when unplugged][ememory] and [unload a tab on demand][unload]. | Show the consequence of a command instead of a performance dashboard. |
| Safari and Brave | [Pins can belong to groups][safaripins]. [Shields][shields] puts protection on the current site. | Keep frequent actions next to the page they affect. |
| Vivaldi, Opera and GX | [Quick Commands][quick], [searchable settings][vsettings], [tab search and battery saving][ofeatures], [resource controls][gxcontrol]. | Copy search and individual actions. Leave out permanent meters. |
| Arc, Dia and SigmaOS | [Arc's command bar exposes shortcuts and split view][arcnotes]. [Dia works with selected text and pages][diaguide]. [SigmaOS][sigma] groups work into separate spaces. | Show a shortcut beside a matching action. Avoid a second permanent navigation area. |
| Zen, Floorp and Orion | [Zen previews links][glance]. Floorp has [workspaces][workspaces] and [web panels][floorppanel]. Orion has [site controls][orionsite] and a [low-power mode][orionpower]. | Use temporary views sparingly. A preview still needs a page in memory. |
| Helium, Search and Min | [Helium][helium] has direct search shortcuts, split view and blocking. [Search][search] offers reading mode, floating video, quiet updates and exceptions to sleeping. [Min][min] fades old tabs and hides groups you are not using. | Prefer commands in the existing field. Keep old tabs legible. |
| DuckDuckGo and Ladybird | [DuckDuckGo][fire] makes clearing browsing data easy to find. [Ladybird][lady] publishes candid limits for its alpha. | Explain what an action keeps or deletes. Be equally clear about Aero's limits. |

## 3. Three greetings for Aero

![Aero greeting concepts. A opens in search, B shows three settings and C offers bookmark import.](../design/components/greeting-variants.png)

These are alternative entrances. Nobody should have to complete all three. Each uses Inter, grey tones and 16-pixel corners. The existing [search block][design] and [Settings A][settingsdesign] guided the shapes. The HTML is only for the picture. The real greeting would use Aero's own drawing tools and would not need to load a web page.

**A · Search right away · recommended.** Zero required clicks. The cursor starts in search. Typing, pasting, pressing Escape or choosing Skip removes the welcome line without moving the field or dropping the first letter. Keep that line outside history so both lists never open together. Only offer setup on the first ordinary start. Never interrupt a link opened from another app. Inspired by [Safari][safari] and [Search][search].

**B · Choose the basics.** One optional screen. Search starts at Google, blocking is on and low-memory mode is off, matching [Aero's settings][defaults]. Explain that the last switch takes effect after restart and may cause earlier reloads. Skip discards edits. Start browsing applies them. Based on [Vivaldi][vivaldi] and [Helium][heliumsetup].

**C · Move bookmarks.** Two optional screens. First, pick a bookmarks file exported by Chrome, Edge or Firefox. HTML is the common web-page file format used here for a list of links. Second, show a preview such as “84 new · 6 already here” and offer Import or Skip. No passwords, history or folder scans. Show errors before writing. This is a proposed importer, separate from Aero's existing Firefox password import. Based on [Firefox][ffhtml] and [Orion][orionimport].

| Greeting | Extra short-term memory | Extra disk space | Startup and work |
|---|---:|---:|---|
| A | Under 0.1 MB | 5–20 KB plus one saved choice | Small. No extra page or network request. |
| B | 0.1–0.5 MB while open | 10–40 KB | Small with existing controls. Does delay the first search if shown first. |
| C | About 1–4 MB while reading a 1,000-link file | 40–200 KB for the reader, plus roughly 0.2–0.5 MB for those links | Medium. Read only after a file is chosen. Large files can cost more. |

**Leave these for later.** The background picture belongs in Appearance. A default-browser action belongs in Settings after someone has tried Aero. It should open the Windows choice, with no automatic change. Passwords need their own deliberate import. None of these needs a welcome question.

**First acceptance check.** On a fresh profile, type a single letter immediately. It should appear once, with no jump. Relaunch after Skip. There should be no greeting. Before typing, check that the greeting starts zero WebView2 helpers. Compare five launches with and without it on the same PC.

## 4. Other ideas, ranked within each area

RAM means working memory. KB and MB are units of space, with about 1,000 KB in 1 MB. WebView2 is the Windows component that displays a page. The figures below are rough budgets for additional work in Aero, not measurements of other browsers. They assume existing fonts, menus and lists, around 100 open tabs and no new background service. Disk includes an estimate for added program size. “No startup work” means the feature can wait until requested.

Aero's [project notes][notes] give about 4–10 MB at rest and 115 MB for Wikipedia with its helper programs. An additional live page could easily matter more than every menu below combined.

### Tabs and quick search

**1. Switch to an open tab from search.** [Chrome][ctabs] and [Opera][ofeatures] search open tabs. Put one matching open page above history, labelled “Switch to tab”. Enter should still search normally unless that row is chosen. Keep private and normal windows separate. This saves a second page load without changing the approved [history list][history].

Cost — 0.02–0.2 MB while searching, 10–35 KB on disk, no startup work. **Small.** Aero already has the titles and addresses. WebView2 needs no new feature.

**2. Find duplicate tabs before closing them.** [Firefox][ftabs] can close copies. Offer “Show 3 matching tabs” in the tab menu. List exact address matches with their window names. Let the person select copies to close. Never assume matching addresses mean identical drafts. This helps with a crowded single row.

Cost — 0.02–0.2 MB while checking, 10–40 KB on disk, no startup work. **Medium.** Aero can compare addresses. WebView2 cannot reliably tell whether two pages hold identical unsaved work.

**3. Type a command in the same field.** [Vivaldi][quick] and [Arc][arcnotes] put actions and keyboard shortcuts together. Reserve a leading > for commands such as “> reopen” or “> settings”. Only enter this mode after an explicit prefix. Keep the text local and allow Escape to return to normal search. This makes hidden shortcuts easier to learn.

Cost — 0.05–0.3 MB while open, 20–70 KB on disk, no startup work. **Medium.** Aero can reuse its actions and suggestion list without another web view.

### Memory and battery

**1. Unload one background tab now.** [Firefox][unload] and [Vivaldi][vtab] offer this directly. Keep the title and address but release the live page. Show “Reloads when opened” before confirming. Exclude the active page, media, downloads, panels and known edits. Warn that unsaved work can disappear. Aero already does this automatically after a delay. The new part is control over timing.

Cost — Under 0.1 MB for the command, 10–35 KB on disk, no startup work. Savings depend on the page and shared helpers. **Medium.** WebView2 can [close a view][close]. [Pausing][web] is different and keeps the page in memory. Neither guarantees an exact amount freed.

**2. Say why a tab is still awake.** [Chrome][cmemory] and [Edge][ememory] explain exceptions. On hover, show a short reason such as “Playing audio”, “Screen sharing” or “Will reload when opened”. Replace the visible Idle prefix with a quieter marker only if it stays easy to read. This explains Aero's existing behaviour without a live memory counter.

Cost — Under 0.1 MB, 5–25 KB on disk, no startup work if using existing status checks. **Small.** Aero already tracks media and discarded tabs. [WebView2][web] can report suspension. Show “Unknown” when the state cannot be confirmed.

**3. Keep this tab awake until closed.** [Search][search] and [Chrome][cmemory] allow exceptions. For Aero, make an exception temporary and specific to one tab. This helps with a long-running page. Keep it out of Lite and do not switch it on by default.

Cost — Under 0.01 MB for the flag, 5–20 KB on disk. The kept page may retain tens or hundreds of MB. No startup work. **Small.** Aero can skip its own timer. It cannot promise that Windows or the engine will never reclaim the page. Lowest priority because memory is the main goal.

### Site controls and sharing

**1. Turn blocking off for one test.** [Brave][shields] and [Orion][orionsite] put controls on the site. Aero already remembers permanent exceptions. Add “Try once without blocking” to the existing count. Limit it to the current tab and site. Restore protection on the next navigation or close. Show “Off this time” while active. This avoids forgotten permanent exceptions.

Cost — Under 0.1 MB for the temporary rule, 15–60 KB on disk, no startup work. The unblocked page itself may consume more RAM. **Medium.** Aero must apply the same exception to network blocking and hidden page elements. WebView2 does not supply this exact switch.

**2. Copy a cleaner link.** [Firefox][clean] offers a clean copy. Add “Copy without tracking” beside Copy address only when known marketing tags are present. Show the result first. Never change the open page or the original Copy action. Leave signed, payment or login links alone when uncertain. It is useful for sharing without a new toolbar button.

Cost — Under 0.1 MB for an ordinary address, 10–40 KB on disk with a short local list, no startup work. **Medium.** Aero can edit a copy of the text. No browser can guarantee every removed tag is harmless.

### Settings and updates

**1. Find a setting even if you call it something else.** [Vivaldi][vsettings] has searchable settings. Map “RAM” to Use less memory, “ads” to blocking and “wallpaper” to Background picture. Let Ctrl+F inside Settings reveal the field and jump to the relevant control. Keep the existing three sections.

Cost — 0.03–0.2 MB while open, 10–35 KB on disk, no startup work. **Small.** Entirely in Aero. Wait until the three sections become harder to scan, or share this lookup with commands.

**2. Put updates in Settings, never in a surprise tab.** [Floorp][floorpnotes] offers control over release notes. [Search][search] updates quietly. Aero [already installs on exit][updates]. Add a single line such as “Update ready when you close Aero” and an optional three-line summary of the new version. No startup page and no extra network check.

Cost — Under 0.1 MB while visible, 5–25 KB on disk including short notes, no extra startup request. **Small.** Aero can display its existing updater state. WebView2 is unrelated.

## 5. Ideas I would leave out

- **A required account or a chat tutorial.** They delay the first search and add a dependency on a service.
- **Opera-style tiles, animated wallpaper and sounds.** They compete with the floating block and add assets.
- **A permanent vertical sidebar or multiple workspaces.** They change the chosen one-row layout. Try tab search first.
- **Automatically closing old tabs.** People may lose their place or an unfinished form. Keep unloading separate from closing.
- **A hard RAM limit like GX.** Aero shares work across helper processes. A reliable per-tab cap is not available through ordinary WebView2 controls.
- **Live link previews, four-way splits and a notes panel.** Each live preview can cost another page. Existing windows cover occasional comparisons.
- **Full-text indexing like Min.** Saving every page's contents would add disk use and private data. Title and address matches come first.
- **A battery dashboard.** Background polling adds work of its own. Measure the existing sleep policy before adding a new mode.
- **A one-click erase-everything button.** It is too easy to lose sessions accidentally.
- **Another bookmark row, separate history page, zoom badge, private theme, Lite mode, sync, profiles or extension store.** These are already present or planned. The import preview and switch-to-tab result improve the chosen designs without replacing them.

## 6. Sources

Links in the report refer to the same sources below. Vendor guides describe available features. Source files show possible screens. Reviews show particular versions. User comments are individual opinions. I could not verify every combination of browser, platform, feature and release. An unverified detail does not mean the feature is absent.

- **Aero** — [Project notes][notes], [settings defaults][defaults], [updater][updates], [approved block][design], [history][history], [bookmarks][bookmarks], [Lite][lite], [private window][private], [more private designs][private2], [zoom][zoom], [Settings][settingsdesign].
- **Start screens and compact layouts** — [Chrome][cstart], [Edge][estart], [Firefox][fstart], [Safari][sstart], [Vivaldi][vstart], [Zen][compact].
- **Chrome and Edge** — [Chromium first-run flow][chrome], [optional sign-in][google], [tab search][ctabs], [memory and energy][cmemory], [Edge setup screenshots][edge], [first-run policy][edgepolicy], [sleeping tabs][ememory].
- **Firefox and Safari** — [Welcome screens][ff], [moving from Chrome][ffimport], [bookmark files][ffhtml], [tab controls][ftabs], [unloading][unload], [clean links][clean], [Safari first import][safari], [pins][safaripins].
- **Brave and Vivaldi** — [Setup screenshots and test cases][brave], [Shields][shields], [installation][vivaldi], [review][vivaldireview], [layout presets][vivaldi4], [commands][quick], [settings][vsettings], [tab features][vtab].
- **Opera and GX** — [Start page][opera], [features][ofeatures], [setup walkthrough][gx], [GX Control][gxcontrol].
- **Arc, Dia and SigmaOS** — [Arc availability][arc], [Windows release notes][arcnotes], [Dia setup][dia], [Dia guide][diaguide], [SigmaOS overview][sigma].
- **Zen, Floorp and Orion** — [Zen walkthrough][zen], [user feedback][zenuser], [Glance][glance], [Floorp first run][floorpreview], [import][floorp], [workspaces][workspaces], [panel][floorppanel], [release notes][floorpnotes], [Orion review][orionreview], [import options][orionimport], [website controls][orionsite], [low power][orionpower].
- **Other browsers** — [Helium features][helium], [setup text][heliumsetup], [Search readme][search], [Min tour][min], [Ladybird alpha][lady], [DuckDuckGo walkthrough][duck], [Fire controls][fire].
- **Windows feasibility** — [WebView2 page controls][web], [closing a view][close], [differences from full Edge][differences]. The full Edge interface does not automatically come with WebView2.

[notes]: ../CLAUDE.md
[defaults]: ../crates/aero-core/src/settings.rs
[updates]: ../crates/aero-app/src/update.rs
[design]: ../design/components/current-design.png
[history]: ../design/components/next-history.png
[bookmarks]: ../design/components/next-bookmarks.png
[lite]: ../design/components/next-lite.png
[private]: ../design/components/next-private.png
[private2]: ../design/components/next-private-2.png
[zoom]: ../design/components/next-zoom.png
[settingsdesign]: ../design/components/settings-variants.png
[chrome]: https://chromium.googlesource.com/chromium/src/%2B/64ac91bc61214af38540fecbb0c6cc79237f8857/chrome/browser/ui/views/profiles/first_run_flow_controller_dice.cc
[google]: https://support.google.com/chrome/answer/9159867?hl=en
[ctabs]: https://support.google.com/chrome/answer/2391819?hl=en
[cmemory]: https://support.google.com/chrome/answer/12929150?hl=en
[edge]: https://woshub.com/hide-first-run-experience-edge/
[edgepolicy]: https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/hidefirstrunexperience
[ememory]: https://support.microsoft.com/en-us/edge/learn-about-performance-features-in-microsoft-edge
[ff]: https://raw.githubusercontent.com/mozilla-firefox/firefox/main/browser/components/aboutwelcome/modules/AboutWelcomeDefaults.sys.mjs
[ffimport]: https://support.mozilla.org/en-US/kb/switching-chrome-firefox
[ffhtml]: https://support.mozilla.org/en-US/kb/import-bookmarks-html-file
[ftabs]: https://support.mozilla.org/en-US/kb/tabs-organize-websites-single-window
[unload]: https://support.mozilla.org/en-US/kb/unload-tabs-reduce-memory-usage-firefox
[clean]: https://support.mozilla.org/en-US/kb/enhanced-tracking-protection-firefox-desktop
[safari]: https://support.apple.com/en-lamr/guide/safari/ibrw1015/mac
[safaripins]: https://support.apple.com/en-bw/guide/safari/ibrw0495694f/mac
[brave]: https://github.com/brave/brave-browser/issues/26378
[shields]: https://brave.com/shields/
[vivaldi]: https://help.vivaldi.com/desktop/install-update/install-the-vivaldi-browser/
[vivaldireview]: https://avoidthehack.com/review-vivaldi-browser
[vivaldi4]: https://vivaldi.com/blog/vivaldi-4-0/0/
[quick]: https://help.vivaldi.com/desktop/shortcuts/quick-commands/
[vsettings]: https://help.vivaldi.com/desktop/appearance-customization/settings/
[vtab]: https://help.vivaldi.com/desktop/tabs/tab-features/
[opera]: https://help.opera.com/en/latest/start-page/
[ofeatures]: https://help.opera.com/en/latest/features/
[gx]: https://www.digitalcitizen.life/opera-gx-review/
[gxcontrol]: https://www.opera.com/gx/features/gx-control
[arc]: https://resources.arc.net/hc/en-us/articles/19337669022103-Arc-for-Desktop-macOS-and-Windows
[arcnotes]: https://resources.arc.net/hc/en-us/articles/22513842649623-Arc-for-Windows-2023-2026-Release-Notes
[dia]: https://www.diabrowser.com/download/thanks
[diaguide]: https://www.diabrowser.com/getting-started
[sigma]: https://sigmaos.com/
[zen]: https://en.blog.themarfa.name/zen-browser-review-a-new-browser-based-on-the-gecko-engine/
[zenuser]: https://www.reddit.com/r/zen_browser/comments/1ha34l7
[glance]: https://docs.zen-browser.app/user-manual/glance
[floorpreview]: https://itsfoss.com/news/floorp-firefox/
[floorp]: https://floorp.app/download
[workspaces]: https://docs.floorp.app/docs/features/workspaces/
[floorppanel]: https://docs.floorp.app/docs/features/panel-sidebar/
[floorpnotes]: https://blog.floorp.app/en/release/12.18.0/
[orionreview]: https://www.privateinternetaccess.com/blog/best-browsers-mac/
[orionimport]: https://help.kagi.com/orion/getting-started/importing.html
[orionsite]: https://help.kagi.com/orion/features/website-settings.html
[orionpower]: https://help.kagi.com/orion/features/low-power-mode.html
[helium]: https://helium.computer/
[heliumsetup]: https://raw.githubusercontent.com/imputnet/helium-onboarding/main/helium_onboarding_strings.grdp
[search]: https://github.com/driceroland/Search
[min]: https://minbrowser.org/tour/
[lady]: https://ladybird.org/posts/alpha/
[duck]: https://macmyths.com/how-to-install-and-use-duckduckgo-browser-on-windows-11/
[fire]: https://duckduckgo.com/duckduckgo-help-pages/privacy/fire-tabs
[web]: https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/winrt/microsoft_web_webview2_core/corewebview2?view=webview2-winrt-1.0.2792.45
[close]: https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2controller.close?view=webview2-dotnet-1.0.4129.50
[differences]: https://learn.microsoft.com/en-au/microsoft-edge/webview2/concepts/browser-features

[cstart]: https://support.google.com/chrome/answer/11032183?hl=en
[estart]: https://support.microsoft.com/en-us/edge/make-the-switch-to-microsoft-edge
[fstart]: https://support.mozilla.org/en-US/kb/about-new-tab-page
[sstart]: https://support.apple.com/guide/safari/customize-your-safari-settings-ibrw01514823/mac
[vstart]: https://help.vivaldi.com/desktop/tools/start-page-dashboard/
[compact]: https://docs.zen-browser.app/user-manual/compact-mode
