// Ideas from the Search browser (searchbrowser.app), drawn as they would look in Aero (20 Dec 2026).
// Usage (from design/): node components/search-ideas.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;
const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif;width:1840px;background:#2a2e35;padding:40px 50px 50px;color:#F4F4F5}
h1{font:600 28px Inter;margin-bottom:6px}.lead{color:#c9cdd4;font-size:16px;margin-bottom:28px;max-width:1300px;line-height:1.45}
.grid{display:grid;grid-template-columns:repeat(3,1fr);gap:30px 34px}
.say b{display:block;font:600 19px Inter;margin-bottom:4px}.say p{font-size:13.5px;color:#c9cdd4;line-height:1.45;min-height:40px;margin-bottom:12px}
.win{position:relative;height:340px;border-radius:10px;overflow:hidden;background:#fff;box-shadow:0 14px 34px #0006}
.row{position:absolute;inset:0 0 auto 0;height:40px;background:#141518;display:flex;align-items:center;gap:6px;padding:0 8px;font-size:11.5px;color:#9a9ca3}
.login{white-space:nowrap;background:#fff;color:#111;border-radius:12px;padding:3px 9px;font-weight:600}
.tab{padding:5px 9px;border-radius:8px;width:84px;white-space:nowrap;overflow:hidden}.tab.on{background:#2e2f35;color:#ececee}
.pill{margin-left:auto;background:#24252a;color:#ececee;border-radius:11px;height:26px;min-width:140px;white-space:nowrap;display:flex;align-items:center;justify-content:center;gap:6px;padding:0 10px}
.ic{width:16px;text-align:center;color:#c6c8cd}
.page{position:absolute;inset:40px 0 0 0;background:#fff;color:#222;padding:18px 26px;overflow:hidden}
.l{height:7px;border-radius:4px;background:#dcdde0;margin:7px 0}.l.s{width:60%}
.ad{background:#f3e7c9;border:1px dashed #c9a24a;color:#8a6a1e;font-size:11px;display:flex;align-items:center;justify-content:center}
.chip{position:absolute;background:#141518;color:#ececee;border-radius:10px;padding:7px 11px;font-size:12px;box-shadow:0 8px 20px #0005;display:flex;gap:10px;align-items:center}
.chip u{text-decoration:none;color:#9a9ca3}
.k{display:inline-block;border:1px solid #ffffff33;border-radius:5px;padding:0 5px;font-size:11px;color:#c6c8cd}
.lock{font-size:10px}
`;
const row = (pill = '<span class=lock>🔒</span>en.wikipedia.org', tabs = '<span class="tab on">Bauhaus - Wikipedia</span><span class=tab>Weather</span>', extra = '') =>
  `<div class=row><span class=login>Log in</span>${tabs}<span style="color:#777">+</span><span class=ic style="margin-left:auto">‹</span><span class=ic>↻</span><span class=pill style="margin-left:0">${pill}</span>${extra}<span class=ic>⚷</span><span class=ic>⧉</span><span class=ic>☰</span><span class=ic>−</span><span class=ic>□</span><span class=ic>×</span></div>`;
const lines = (n, s = '') => Array.from({ length: n }, (_, i) => `<div class="l${i % 3 === 2 ? ' s' : ''}" ${s}></div>`).join('');
const busy = `<div style="display:flex;gap:14px"><div style="flex:1"><div style="font:600 22px Georgia;margin-bottom:8px">Bauhaus</div>${lines(9)}</div><div style="width:150px"><div class=ad style="height:110px">AD</div><div class=ad style="height:70px;margin-top:10px">Subscribe to our newsletter</div></div></div>`;

const cards = [
  ['1 · Reading mode', 'Just the article on calm paper; a book mark in the address. Ctrl+Shift+R, or click the mark.',
    row('<span class=lock>🔒</span>en.wikipedia.org <span style="margin-left:6px;color:#fff">📖</span>') +
    `<div class=page style="background:#f6f1e7;display:flex;justify-content:center"><div style="width:360px"><div style="font:600 24px Georgia;margin:6px 0 4px">Bauhaus</div><div style="font-size:11px;color:#8a8170;margin-bottom:10px">en.wikipedia.org · 6 min read</div>${lines(12, 'style="background:#d9d0bd"')}</div></div>`],
  ['2 · Hide anything', 'Point at a box (a banner, a pop-up) and click it away. Kept away on that site, with Undo.',
    row() + `<div class=page>${busy.replace('<div class=ad style="height:70px;margin-top:10px">', '<div class=ad style="height:70px;margin-top:10px;outline:2px solid #141518;outline-offset:2px">')}</div>` +
    `<div class=chip style="right:18px;top:250px">Hide this box <span class=k>Click</span></div>` +
    `<div class=chip style="left:50%;transform:translateX(-50%);bottom:14px">Hidden on this site <u>Undo</u></div>`],
  ['3 · Floating video', 'Leave a tab that plays a video and it keeps playing in a small window over every app. Back to its tab with a click.',
    `<div style="position:absolute;inset:0;background:linear-gradient(135deg,#5f7f9d,#31465c 60%,#26384b)"></div>` +
    `<div style="position:absolute;left:24px;top:24px;width:330px;height:220px;border-radius:10px;background:#1e1f23;box-shadow:0 10px 30px #0006;padding:14px;color:#9a9ca3;font-size:12px">Another app${lines(6, 'style="background:#2e2f35"')}</div>` +
    `<div style="position:absolute;right:22px;bottom:22px;width:240px;height:150px;border-radius:12px;overflow:hidden;background:linear-gradient(160deg,#4a3b5c,#1d2a3a);box-shadow:0 14px 34px #0008"><div style="position:absolute;inset:auto 0 0 0;height:34px;background:#000a;display:flex;align-items:center;justify-content:center;gap:16px;font-size:13px;color:#fff">⏮ ⏯ ⏭ <span style="font-size:11px;color:#c6c8cd">Back to tab</span></div></div>`],
  ['4 · Split view', 'Two pages side by side under one row, a thin edge between them to drag. The two tabs show as one.',
    row('<span class=lock>🔒</span>en.wikipedia.org', '<span class="tab on" style="width:150px">Bauhaus ┃ Notes</span><span class=tab>Weather</span>') +
    `<div class=page style="padding:0;display:flex"><div style="flex:1.3;padding:16px 18px"><div style="font:600 20px Georgia;margin-bottom:6px">Bauhaus</div>${lines(11)}</div><div style="width:6px;background:#141518"></div><div style="flex:1;padding:16px 18px;background:#fbfbfa"><div style="font:600 16px Inter;margin-bottom:6px">Notes</div>${lines(8)}</div></div>`],
  ['5 · Site shortcuts', 'Type a short word before your search to search that site: "yt" YouTube, "w" Wikipedia, "gh" GitHub. Yours to add.',
    row('<span style="color:#fff">yt</span>&nbsp;cats playing piano', '<span class="tab on">New Tab</span><span class=tab>Weather</span>') +
    `<div class=page style="background:#f4f4f5"></div><div class=chip style="right:120px;top:48px"><span style="background:#4a4c53;color:#fff;border-radius:4px;padding:0 5px;font-size:10px">▶</span>Search YouTube for "cats playing piano" <span class=k>Enter</span></div>`],
  ['6 · Address commands', 'Type an action into the address instead of finding a button: "clear history", "settings", "downloads", "print".',
    row('<span style="color:#fff">&gt; clear</span>', '<span class="tab on">New Tab</span><span class=tab>Weather</span>') +
    `<div class=page style="background:#f4f4f5"></div><div class=chip style="right:110px;top:48px;flex-direction:column;align-items:stretch;gap:2px;padding:6px"><div style="padding:6px 8px;background:#2e2f35;border-radius:7px">Clear history…</div><div style="padding:6px 8px;color:#9a9ca3">Clear this site's cookies</div><div style="padding:6px 8px;color:#9a9ca3">Clear downloads list</div></div>`],
];

const html = `<style>${css}</style><h1>Ideas from Search, drawn in Aero</h1>
<p class=lead>Things searchbrowser.app shows that Aero doesn't have yet, kept quiet and black/white like the rest of Aero. Each is small on its own; pick which to build, and in what order.</p>
<div class=grid>${cards.map(([t, d, w]) => `<div><div class=say><b>${t}</b><p>${d}</p></div><div class=win>${w}</div></div>`).join('')}</div>`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 1840, height: 900 } });
  await page.setContent(html);
  await page.screenshot({ path: path.join(__dirname, 'search-ideas.png'), fullPage: true });
  await browser.close();
})();
