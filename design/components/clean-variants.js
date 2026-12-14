// Three clean layouts for Aero with a page open, on a neutral placeholder page.
// Usage (from design/): node components/clean-variants.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;

const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif}
.desk{position:relative;width:1440px;height:900px;overflow:hidden;background:linear-gradient(160deg,#3b4a5e,#1b2330)}
.win{position:absolute;left:144px;top:90px;width:1152px;height:720px;border-radius:14px;overflow:hidden;
  background:#141518;box-shadow:0 20px 50px rgba(0,0,0,.45);display:flex;flex-direction:column}
.row{display:flex;align-items:center;gap:6px;padding:0 10px;flex:none}
.tab{display:flex;align-items:center;gap:8px;height:30px;padding:0 10px;border-radius:8px;color:#8B8B94;font-size:12.5px;
  white-space:nowrap;width:168px;overflow:hidden}
.tab.on{background:#26272C;color:#F4F4F5}
.tile{width:14px;height:14px;border-radius:4px;flex:none}
.plus{width:30px;height:30px;display:grid;place-items:center;color:#8B8B94}
.pill{display:flex;align-items:center;gap:8px;height:34px;padding:0 14px;border-radius:10px;background:#1F2025;
  color:#8B8B94;font-size:13.5px;white-space:nowrap}
.pill b{color:#F4F4F5;font-weight:500}
.ctl{display:flex;gap:22px;align-items:center;color:#C8C8CC;padding:0 8px 0 14px}
.avatar{width:24px;height:24px;border-radius:50%;background:#E8743B;color:#fff;font:600 11px Inter;display:grid;place-items:center;flex:none}
.page{flex:1;background:#fff;color:#1c1917;padding:56px 0;overflow:hidden}
.page .col{width:640px;margin:0 auto}
.page h1{font:600 30px Inter;letter-spacing:-.01em;margin-bottom:8px}
.page .meta{color:#78716c;font-size:14px;margin-bottom:28px}
.hero{height:240px;border-radius:12px;background:#ece7e1;margin-bottom:28px}
.line{height:10px;border-radius:5px;background:#efedeb;margin-bottom:14px}
.cap{position:absolute;left:144px;top:40px;color:#e7e5e4;font:600 20px Inter}
.cap span{color:#a8a29e;font-weight:400;font-size:15px;margin-left:10px}
`;
const ic = {
  lock: '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>',
  min: '<svg width="10" height="10"><path d="M0 5h10" stroke="currentColor"/></svg>',
  max: '<svg width="10" height="10"><rect x=".5" y=".5" width="9" height="9" fill="none" stroke="currentColor"/></svg>',
  x: '<svg width="10" height="10"><path d="M0 0l10 10M10 0 0 10" stroke="currentColor"/></svg>',
  plus: '<svg width="12" height="12"><path d="M1 6h10M6 1v10" stroke="currentColor" stroke-width="1.5"/></svg>',
};
const TABS = [['Miso ramen at home', '#EA580C'], ['Weather', '#CA8A04'], ['Hacker News', '#2563EB']];
const tabs = (n = 3) => TABS.slice(0, n).map(([t, c], i) => `<div class="tab ${i === 0 ? 'on' : ''}"><span class="tile" style="background:${c}"></span>${t}</div>`).join('') + `<div class="plus">${ic.plus}</div>`;
const pill = (w) => `<div class="pill" style="width:${w}px">${ic.lock}<b>recipes.example.com</b>/miso-ramen</div>`;
const ctl = `<div class="ctl">${ic.min}${ic.max}${ic.x}</div>`;
const page = `<div class="page"><div class="col"><h1>Miso ramen at home</h1><div class="meta">45 min · serves 2</div>
  <div class="hero"></div>${[100, 94, 86, 100, 64].map(w => `<div class="line" style="width:${w}%"></div>`).join('')}</div></div>`;

const variants = {
  // 1. Everything in one slim row: profile, tabs, address, window buttons.
  'clean-1-one-row': ['One row', 'profile · tabs · address · buttons, 48px tall',
    `<div class="row" style="height:48px"><div class="avatar" style="margin:0 6px">A</div>${tabs()}<div style="flex:1"></div>${pill(340)}${ctl}</div>${page}`],
  // 2. Address centred on top, tabs underneath: the start-screen block, just wider and quieter.
  'clean-2-two-rows': ['Two quiet rows', 'address centred on top, tabs under it',
    `<div class="row" style="height:48px;justify-content:space-between"><div class="avatar" style="margin-left:6px">A</div>${pill(560)}${ctl}</div>
     <div class="row" style="height:40px;padding-bottom:6px">${tabs()}</div>${page}`],
  // 3. Tabs on the left side, the page gets the full height.
  'clean-3-side-tabs': ['Tabs on the side', 'more room for the page',
    `<div class="row" style="height:48px;justify-content:space-between"><div class="avatar" style="margin-left:6px">A</div>${pill(560)}${ctl}</div>
     <div style="flex:1;display:flex;min-height:0"><div style="width:200px;padding:4px 10px;display:flex;flex-direction:column;gap:4px">${tabs()}</div>
     <div style="flex:1;display:flex;border-top-left-radius:10px;overflow:hidden">${page}</div></div>`],
};

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const p = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  for (const [file, [title, sub, inner]] of Object.entries(variants)) {
    await p.setContent(`<!DOCTYPE html><style>${css}</style><div class="desk"><div class="cap">${title}<span>${sub}</span></div><div class="win">${inner}</div></div>`);
    await p.evaluate(() => document.fonts.ready);
    await p.screenshot({ path: path.join(__dirname, `${file}.png`) });
  }
  await browser.close();
  console.log('ok');
})();
