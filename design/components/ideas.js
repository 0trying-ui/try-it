// Aero's top row now vs. with ideas taken from Search and Helium.
// Usage (from design/): node components/ideas.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;
const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0} body{font-family:Inter;background:#2a3544;padding:28px;width:1240px}
h2{color:#e7e5e4;font:600 17px Inter;margin:0 0 4px} p.sub{color:#a8a29e;font-size:13px;margin:0 0 12px}
.win{width:1184px;border-radius:12px;overflow:hidden;background:#141518;box-shadow:0 14px 40px rgba(0,0,0,.4);margin-bottom:30px}
.row{display:flex;align-items:center;gap:6px;padding:0 10px;border-bottom:1px solid #2C2D33}
.login{white-space:nowrap;flex:none;background:#F4F4F5;color:#141518;font:600 12.5px Inter;padding:5px 12px;border-radius:99px;margin-right:4px}
.tab{display:flex;align-items:center;gap:8px;padding:0 10px;border-radius:8px;color:#8B8B94;font-size:12.5px;white-space:nowrap;width:170px;overflow:hidden}
.tab.on{background:#26272C;color:#F4F4F5}
.tile{width:16px;height:16px;border-radius:4px;flex:none;color:#fff;font:600 9.5px Inter;display:grid;place-items:center}
.plus{color:#8B8B94;width:28px;text-align:center}
.pill{display:flex;align-items:center;gap:8px;border-radius:9px;background:#1F2025;color:#8B8B94;font-size:13.5px;padding:0 14px}
.pill b{color:#F4F4F5;font-weight:400}
.back{color:#C8C8CC;width:28px;text-align:center;font-size:18px}
.ctl{display:flex;gap:22px;color:#C8C8CC;padding:0 8px 0 14px}
.shield{white-space:nowrap;flex:none;font-size:11px;color:#8B8B94;border:1px solid #2C2D33;border-radius:99px;padding:3px 8px}
.page{height:150px;background:#fff;padding:26px 60px}
.page i{display:block;height:10px;border-radius:5px;background:#eee;margin:10px 0}
.note{display:flex;gap:8px;flex-wrap:wrap;margin:-18px 0 30px}
.note span{background:#1b222c;color:#d6d3d1;font-size:12.5px;padding:5px 10px;border-radius:99px}
.note span b{color:#E8743B;font-weight:600}
`;
const lock = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>';
const ctl = (max = true) => `<div class="ctl"><svg width="10" height="10"><path d="M0 5h10" stroke="currentColor"/></svg>${max ? '<svg width="10" height="10"><rect x=".5" y=".5" width="9" height="9" fill="none" stroke="currentColor"/></svg>' : ''}<svg width="10" height="10"><path d="M0 0l10 10M10 0 0 10" stroke="currentColor"/></svg></div>`;
const TABS = [['Wikipedia', 'W', '#D6336C'], ['GitHub', 'G', '#7C3AED'], ['Hacker News', 'H', '#2563EB'], ['Weather', 'W', '#CA8A04']];
const page = '<div class="page"><i style="width:40%;height:16px;background:#ddd"></i><i style="width:90%"></i><i style="width:84%"></i><i style="width:70%"></i></div>';

const now = `<div class="row" style="height:48px"><span class="login">Log in</span>
  ${TABS.map(([t, l, c], i) => `<div class="tab ${i ? '' : 'on'}" style="height:30px"><span class="tile" style="background:${c}">${l}</span>${t}</div>`).join('')}
  <span class="plus">+</span><div style="flex:1"></div><span class="back">‹</span>
  <div class="pill" style="width:340px;height:34px">${lock}<b>wikipedia.org</b>/wiki/Web_browser</div>${ctl()}</div>${page}`;

const ideas = `<div class="row" style="height:40px"><span class="login" style="padding:4px 11px;font-size:12px">Log in</span>
  ${TABS.map(([t, l], i) => `<div class="tab ${i ? '' : 'on'}" style="height:28px"><span class="tile" style="background:${i ? '#2C2D33' : '#3a3b40'};color:${i ? '#8B8B94' : '#F4F4F5'}">${l}</span>${t}</div>`).join('')}
  <span class="plus">+</span><div style="flex:1"></div><span class="back">‹</span>
  <div class="pill" style="width:300px;height:30px;justify-content:center">${lock}<b>wikipedia.org</b></div>
  <span class="shield">12 blocked</span>${ctl()}</div>${page}`;

const side = `<div style="display:flex;height:198px"><div style="width:190px;padding:8px;border-right:1px solid #2C2D33;display:flex;flex-direction:column;gap:3px">
  <span class="login" style="align-self:flex-start;margin:2px 0 8px">Log in</span>
  ${TABS.map(([t, l], i) => `<div class="tab ${i ? '' : 'on'}" style="height:28px;width:auto"><span class="tile" style="background:#2C2D33;color:#8B8B94">${l}</span>${t}</div>`).join('')}
  <div class="tab" style="height:28px;width:auto;color:#5c5d66">+&nbsp; New tab</div></div>
  <div style="flex:1;display:flex;flex-direction:column"><div class="row" style="height:40px;border:0"><span class="back">‹</span><div style="flex:1"></div>
  <div class="pill" style="width:300px;height:30px;justify-content:center">${lock}<b>wikipedia.org</b></div><div style="flex:1"></div>${ctl()}</div>
  <div style="flex:1;overflow:hidden">${page}</div></div></div>`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const p = await browser.newPage({ viewport: { width: 1240, height: 800 } });
  await p.setContent(`<!DOCTYPE html><style>${css}</style>
    <h2>Aero now</h2><p class="sub">48px row, coloured letter tiles, host + path</p><div class="win">${now}</div>
    <h2>Idea A: quieter, thinner (from Search + Helium "compact")</h2><p class="sub">40px row, grey tiles, only the site name, blocked-ads count</p><div class="win">${ideas}</div>
    <div class="note"><span><b>Search</b> grey letter tiles</span><span><b>Helium</b> compact row, site name only</span><span><b>Both</b> ad blocker built in</span></div>
    <h2>Idea B: tabs down the left (both have it; one key switches)</h2><p class="sub">Tabs as a list, address centred over the page</p><div class="win">${side}</div>`);
  await p.evaluate(() => document.fonts.ready);
  await p.screenshot({ path: path.join(__dirname, 'ideas-from-search-helium.png'), fullPage: true });
  await browser.close();
  console.log('ok');
})();
