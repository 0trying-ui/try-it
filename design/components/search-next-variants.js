// Variants for split view, address commands and reading mode (20 Dec 2026), in the directions picked.
// Usage (from design/): node components/search-next-variants.js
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
const row = (pill = '<span class=lock>&#9679;</span>en.wikipedia.org', tabs = '<span class="tab on">Bauhaus - Wikipedia</span><span class=tab>Weather</span>', extra = '') =>
  `<div class=row><span class=login>Log in</span>${tabs}<span style="color:#777">+</span><span class=ic style="margin-left:auto">‹</span><span class=ic>↻</span><span class=pill style="margin-left:0">${pill}</span>${extra}<span class=ic>⚷</span><span class=ic>⧉</span><span class=ic>☰</span><span class=ic>−</span><span class=ic>□</span><span class=ic>×</span></div>`;
const lines = (n, s = '') => Array.from({ length: n }, (_, i) => `<div class="l${i % 3 === 2 ? ' s' : ''}" ${s}></div>`).join('');
const busy = `<div style="display:flex;gap:14px"><div style="flex:1"><div style="font:600 22px Georgia;margin-bottom:8px">Bauhaus</div>${lines(9)}</div><div style="width:150px"><div class=ad style="height:110px">AD</div><div class=ad style="height:70px;margin-top:10px">Subscribe to our newsletter</div></div></div>`;


const L = '<span class=lock>&#9679;</span>';
const art = (t, n = 10, bg = '#fff', font = 'Georgia') => `<div style="flex:1;padding:14px 16px;background:${bg}"><div style="font:600 17px ${font};margin-bottom:6px">${t}</div>${lines(n)}</div>`;
const gap = '<div style="width:6px;background:#141518"></div>';
const two = '<span class="tab on">Bauhaus</span><span class="tab on" style="background:#26272c">Notion</span><span class=tab>Weather</span>';
const small = (txt, style = '') => `<span style="background:#24252a;color:#ececee;border-radius:9px;height:22px;display:inline-flex;align-items:center;gap:5px;padding:0 9px;font-size:11px;${style}">${L}${txt}</span>`;
const list = (items, top = 48, right = 120) => `<div class=chip style="right:${right}px;top:${top}px;flex-direction:column;align-items:stretch;gap:2px;padding:6px;min-width:260px">${items}</div>`;
const it = (t, k = '', on = false, sub = '') => `<div style="padding:6px 8px;display:flex;gap:10px;${on ? 'background:#2e2f35;border-radius:7px' : 'color:#c6c8cd'}"><span style="flex:1">${t}${sub ? `<span style="color:#7d7f86"> · ${sub}</span>` : ''}</span>${k ? `<span class=k>${k}</span>` : ''}</div>`;
const head2 = t => `<div style="padding:6px 8px 2px;font-size:10.5px;color:#7d7f86">${t}</div>`;

const rows = [
  ['Split view · each half shows its own address', [
    ['A · Pills over each half', 'The row keeps tabs and window buttons. Each half has its own small address pill floating at its top.',
      row('', two).replace(/<span class=pill[^]*?<\/span><\/span>|<span class=pill[^]*?<\/span>/, '<span style="margin-left:auto"></span>') +
      `<div class=page style="padding:0;display:flex">${art('Bauhaus')}${gap}${art('Notes', 8, '#fbfbfa', 'Inter')}</div>` +
      `<div style="position:absolute;left:25%;top:50px;transform:translateX(-50%)">${small('en.wikipedia.org')}</div><div style="position:absolute;left:75%;top:50px;transform:translateX(-50%)">${small('notion.so')}</div>`],
    ['B · A thin strip under the row', 'A 26 px strip under the row holds the two addresses, each centred over its half. The one you use is lighter.',
      row('', two).replace(/<span class=pill[^]*?<\/span>/, '<span style="margin-left:auto"></span>') +
      `<div style="position:absolute;inset:40px 0 auto 0;height:28px;background:#1b1c1f;display:flex"><div style="flex:1;display:flex;justify-content:center;align-items:center">${small('en.wikipedia.org', 'background:#2e2f35')}</div><div style="width:6px"></div><div style="flex:1;display:flex;justify-content:center;align-items:center">${small('notion.so', 'background:transparent;color:#9a9ca3')}</div></div>` +
      `<div class=page style="top:68px;padding:0;display:flex">${art('Bauhaus')}${gap}${art('Notes', 8, '#fbfbfa', 'Inter')}</div>`],
    ['C · Two pills in the row', 'The row\'s address pill splits in two, side by side, each one cut to the site name. No new strip, page keeps its height.',
      row(`${L}en.wikipedia.org</span><span class=pill style="margin-left:4px;min-width:110px;background:#1b1c1f;color:#9a9ca3">${L}notion.so`, two) +
      `<div class=page style="padding:0;display:flex">${art('Bauhaus')}${gap}${art('Notes', 8, '#fbfbfa', 'Inter')}</div>`],
  ]],
  ['Address commands · type > and a list shows under the bar', [
    ['A · Plain list', 'Just the names and their keys. Typing narrows it, arrows move, Enter runs.',
      row('<span style="color:#fff">&gt; sp</span>', '<span class="tab on">New Tab</span><span class=tab>Weather</span>') + `<div class=page style="background:#f4f4f5"></div>` +
      list(it('Split view', 'Ctrl+\\', true) + it('Split with last tab') + it('Speak page aloud') + it('Settings', 'Ctrl+,'))],
    ['B · With a short note', 'Each line says what it will do to this page, in grey, so you can try commands without guessing.',
      row('<span style="color:#fff">&gt; read</span>', '<span class="tab on">Bauhaus</span><span class=tab>Weather</span>') + `<div class=page>${busy}</div>` +
      list(it('Reading mode', 'Ctrl+Shift+R', true, 'just the article') + it('Read later', '', false, 'adds a bookmark') + it('Reload', 'F5', false, 'loads it again'), 48, 100)],
    ['C · In groups', 'With only ">" typed, commands show in small groups: This page, Tabs, Aero. Typing turns it into one list.',
      row('<span style="color:#fff">&gt;</span>', '<span class="tab on">Bauhaus</span><span class=tab>Weather</span>') + `<div class=page>${busy}</div>` +
      list(head2('This page') + it('Reading mode', 'Ctrl+Shift+R', true) + it('Hide a box', 'Ctrl+Shift+H') + it('Floating video', 'Ctrl+Shift+P') + head2('Tabs') + it('Split view', 'Ctrl+\\') + it('Reopen closed tab', 'Ctrl+Shift+T') + head2('Aero') + it('Settings') , 44, 100)],
  ]],
  ['Reading mode · the clean page in the tab', [
    ['A · Paper', 'Warm paper colour and a book-like serif. Calm for long reads, whatever Aero\'s theme.',
      row(`${L}en.wikipedia.org <span style="margin-left:6px;color:#fff">&#9776;</span>`) +
      `<div class=page style="background:#f6f1e7;display:flex;justify-content:center"><div style="width:360px"><div style="font:600 24px Georgia;margin:6px 0 4px">Bauhaus</div><div style="font-size:11px;color:#8a8170;margin-bottom:10px">en.wikipedia.org · 6 min read</div>${lines(12, 'style="background:#d9d0bd"')}</div></div>`],
    ['B · Follows Aero\'s theme', 'Dark when Aero is dark, white when light, in Inter like the rest of Aero. Feels part of the browser.',
      row(`${L}en.wikipedia.org <span style="margin-left:6px;color:#fff">&#9776;</span>`) +
      `<div class=page style="background:#1b1c1f;display:flex;justify-content:center"><div style="width:360px"><div style="font:600 24px Inter;margin:6px 0 4px;color:#ececee">Bauhaus</div><div style="font-size:11px;color:#7d7f86;margin-bottom:10px">en.wikipedia.org · 6 min read</div>${lines(12, 'style="background:#33343a"')}</div></div>`],
    ['C · Plain white', 'White page, black text, wide margins, nothing else. The quietest, closest to Search.',
      row(`${L}en.wikipedia.org <span style="margin-left:6px;color:#fff">&#9776;</span>`) +
      `<div class=page style="display:flex;justify-content:center"><div style="width:340px"><div style="font:600 24px Inter;margin:10px 0 4px">Bauhaus</div><div style="font-size:11px;color:#888;margin-bottom:14px">en.wikipedia.org · 6 min read</div>${lines(11, 'style="background:#e6e6e8"')}</div></div>`],
  ]],
];

const html = `<style>${css}</style><h1>Split view, address commands, reading mode</h1>
<p class=lead>Three ways each, in the directions you picked. Pick one letter per row.</p>
${rows.map(([title, cards]) => `<h1 style="font-size:21px;margin:26px 0 12px">${title}</h1><div class=grid>${cards.map(([t, d, w]) => `<div><div class=say><b>${t}</b><p>${d}</p></div><div class=win>${w}</div></div>`).join('')}</div>`).join('')}`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 1840, height: 900 } });
  await page.setContent(html);
  await page.screenshot({ path: path.join(__dirname, 'search-next-variants.png'), fullPage: true });
  await browser.close();
})();
