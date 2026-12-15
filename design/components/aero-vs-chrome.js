// Memory and disk: Aero (WebView2) vs. Chrome, measured on 15 Dec 2026 on the developer's PC.
// Private memory of the browser and all its helper processes, same pages, fresh Chrome profile.
// Usage (from design/): node components/aero-vs-chrome.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;

const groups = [
  { title: 'Memory with one page: Wikipedia', unit: 'MB', aero: 204, chrome: 227 },
  { title: 'Memory with two pages: Wikipedia + GitHub', unit: 'MB', aero: 252, chrome: 304 },
  { title: 'Memory with an ad-heavy news site: CNN', unit: 'MB', aero: 591, chrome: 1156, note: 'Aero blocked 36 ads and trackers' },
  { title: 'Space on disk', unit: 'MB', aero: 8, chrome: 527, note: 'Aero uses the WebView2 engine that comes with Windows' },
];

const bar = (v, max, cls, label) =>
  `<div class="bar"><span class="who">${label}</span><div class="track"><div class="fill ${cls}" style="width:${(v / max) * 100}%"></div></div><span class="val">${v.toLocaleString('en-US')} MB</span></div>`;

const html = `<style>${face('Inter-Regular.otf', 400)}${face('Inter-SemiBold.otf', 600)}
*{box-sizing:border-box;margin:0} body{font-family:Inter;background:#141518;color:#F4F4F5;padding:32px;width:860px}
h1{font:600 20px Inter;margin-bottom:4px} p.sub{color:#8B8B94;font-size:13px;margin-bottom:26px}
.g{margin-bottom:24px} .g h2{font:600 14px Inter;margin-bottom:10px}
.bar{display:flex;align-items:center;gap:12px;margin:6px 0}
.who{width:60px;font-size:13px;color:#C8C8CC}
.track{flex:1;height:18px}
.fill{height:100%;border-radius:4px} .aero{background:#E8743B} .chrome{background:#5A5B63}
.val{width:80px;text-align:right;font-size:13px;font-variant-numeric:tabular-nums}
.note{color:#8B8B94;font-size:12px;margin-top:6px}
</style>
<h1>Aero vs. Chrome</h1>
<p class="sub">Shorter is better. Memory is the private memory of the browser and all its helper processes, same pages, measured on this PC.</p>
${groups
  .map((g) => {
    const max = Math.max(g.aero, g.chrome);
    return `<div class="g"><h2>${g.title}</h2>${bar(g.aero, max, 'aero', 'Aero')}${bar(g.chrome, max, 'chrome', 'Chrome')}${g.note ? `<p class="note">${g.note}</p>` : ''}</div>`;
  })
  .join('')}`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 860, height: 300 }, deviceScaleFactor: 2 });
  await page.setContent(html);
  await page.screenshot({ path: path.join(__dirname, 'aero-vs-chrome.png'), fullPage: true });
  await browser.close();
})();
