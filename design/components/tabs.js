// Tab design variants, placed below the search bar (window buttons above it).
// Usage: node tabs.js  -> tabs-<variant>.png and tabs-all.png (transparent backgrounds)
const path = require('path');
const { chromium } = require('playwright');
const wc = require('./window-controls.js');

const tabs = [
  { t: 'Rust async book', c: '#C2410C', l: 'R', active: true },
  { t: 'Weather — 7 day forecast', c: '#0EA5E9', l: 'W' },
  { t: 'Recipe: miso ramen', c: '#16A34A', l: 'M' },
  { t: 'Hacker News', c: '#EA580C', l: 'Y' },
];
const tile = (h, s = 16, r = 4) =>
  `<span class="tile" style="background:${h.c};width:${s}px;height:${s}px;border-radius:${r}px;font-size:${Math.round(s * .58)}px">${h.l}</span>`;
const X = '<svg width="10" height="10" viewBox="0 0 10 10"><path d="M2 2l6 6M8 2 2 8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></svg>';
const PLUS = '<svg width="14" height="14" viewBox="0 0 14 14"><path d="M7 2v10M2 7h10" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>';

const variants = {
  pills: {
    name: '1 · Pills',
    css: `.tabs{display:flex;gap:6px;padding-top:10px}
      .tab{height:32px;display:flex;align-items:center;gap:8px;padding:0 10px 0 8px;border-radius:16px;background:#16171A;border:1px solid #24252A;color:#A1A1AA;font-size:12.5px;max-width:170px;min-width:0;flex:0 1 auto}
      .tab .tt{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
      .tab.a{background:#26272C;border-color:#34353B;color:#F4F4F5}
      .tab .x{display:none;color:#8B8B94}.tab.a .x{display:flex}
      .add{width:32px;height:32px;border-radius:16px;display:flex;align-items:center;justify-content:center;color:#8B8B94;border:1px dashed #2C2D33;flex:none}`,
    html: () => `<div class="tabs">${tabs.map(t => `<div class="tab ${t.active ? 'a' : ''}">${tile(t, 16, 8)}<span class="tt">${t.t}</span><span class="x">${X}</span></div>`).join('')}<div class="add">${PLUS}</div></div>`,
  },
  underline: {
    name: '2 · Underline',
    css: `.tabs{display:flex;gap:22px;padding:12px 20px 0}
      .tab{display:flex;align-items:center;gap:8px;padding-bottom:9px;color:#71717A;font-size:12.5px;border-bottom:2px solid transparent;max-width:170px}
      .tab .tt{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
      .tab.a{color:#E8743B;font-weight:600;border-bottom-color:#E8743B}
      .add{color:#71717A;padding-bottom:9px;display:flex;align-items:center}`,
    html: () => `<div class="tabs">${tabs.map(t => `<div class="tab ${t.active ? 'a' : ''}">${tile(t, 14, 4)}<span class="tt">${t.t}</span></div>`).join('')}<div class="add">${PLUS}</div></div>`,
  },
  icons: {
    name: '3 · Icons only (active shows title)',
    css: `.tabs{display:flex;gap:6px;padding-top:10px;justify-content:center}
      .tab{height:34px;min-width:34px;display:flex;align-items:center;justify-content:center;gap:8px;border-radius:10px;background:#16171A;border:1px solid #24252A;color:#F4F4F5;font-size:12.5px}
      .tab.a{padding:0 12px 0 9px;background:#26272C;border-color:#E8743B66}
      .add{width:34px;height:34px;border-radius:10px;display:flex;align-items:center;justify-content:center;color:#8B8B94}`,
    html: () => `<div class="tabs">${tabs.map(t => t.active ? `<div class="tab a">${tile(t, 18, 5)}${t.t}</div>` : `<div class="tab">${tile(t, 18, 5)}</div>`).join('')}<div class="add">${PLUS}</div></div>`,
  },
  attached: {
    name: '4 · Attached (hanging from the bar)',
    joined: true,
    css: `.search{border-bottom-left-radius:0;border-bottom-right-radius:0}
      .tabs{display:flex;gap:2px;background:#141518;border:1px solid #2C2D33;border-top:none;border-radius:0 0 16px 16px;padding:6px 8px 8px}
      .tab{flex:1;height:32px;display:flex;align-items:center;gap:8px;padding:0 10px;border-radius:9px;color:#8B8B94;font-size:12.5px;min-width:0}
      .tab .tt{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;flex:1}
      .tab.a{background:#26272C;color:#F4F4F5}
      .tab .x{display:none}.tab.a .x{display:flex;color:#8B8B94}
      .add{width:32px;height:32px;display:flex;align-items:center;justify-content:center;color:#8B8B94;flex:none}`,
    html: () => `<div class="tabs">${tabs.map(t => `<div class="tab ${t.active ? 'a' : ''}">${tile(t, 16, 4)}<span class="tt">${t.t}</span><span class="x">${X}</span></div>`).join('')}<div class="add">${PLUS}</div></div>`,
  },
  segmented: {
    name: '5 · Segmented track',
    css: `.tabs{margin-top:10px;display:flex;gap:2px;padding:3px;border-radius:12px;background:#141518;border:1px solid #24252A}
      .tab{flex:1;height:28px;display:flex;align-items:center;justify-content:center;gap:7px;border-radius:9px;color:#71717A;font-size:12px;min-width:0;padding:0 8px}
      .tab .tt{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
      .tab.a{background:#E8743B;color:#fff;font-weight:500}
      .tab.a .tile{background:rgba(255,255,255,.25)!important}
      .add{width:28px;height:28px;display:flex;align-items:center;justify-content:center;color:#71717A;flex:none}`,
    html: () => `<div class="tabs">${tabs.map(t => `<div class="tab ${t.active ? 'a' : ''}">${tile(t, 14, 4)}<span class="tt">${t.t}</span></div>`).join('')}<div class="add">${PLUS}</div></div>`,
  },
};

const baseCss = `${wc.css}
  body{padding:0;display:block}
  .tile{display:inline-flex;align-items:center;justify-content:center;color:#fff;font-weight:700;flex:none}
  .stack{width:688px;padding:24px}
  .wcrow{display:flex;justify-content:flex-end;padding:0 6px 10px 0}
  .search{height:56px;border-radius:16px;display:flex;align-items:center;gap:14px;padding:0 20px;font-size:16px;
    background:#1A1B1F;border:1px solid #2C2D33;color:#8B8B94;box-shadow:0 10px 30px rgba(0,0,0,.35)}
  .ph{flex:1}
  .kbd{font:500 11px Inter;padding:2px 6px;border-radius:5px;border:1px solid currentColor;opacity:.6}
  .vl{font:600 12px Inter;letter-spacing:.06em;color:#8B8B94;padding:0 0 10px 4px;text-transform:uppercase}`;

const stack = (v, withLabel) => `<div class="stack v-${v}">
  ${withLabel ? `<div class="vl">${variants[v].name}</div>` : ''}
  <div class="wcrow">${wc.controls('normal', false)}</div>
  <div class="search">
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
    <span class="ph">Search Google or type a URL</span><span class="kbd">Ctrl L</span>
  </div>
  ${variants[v].html()}
</div>`;
// scope each variant's css to its own stack
const scoped = (v) => variants[v].css.replace(/(^|\})\s*([^{}]+)\{/g, (m, b, sel) =>
  `${b}\n${sel.split(',').map(s => `.v-${v} ${s.trim()}`).join(',')}{`);

(async () => {
  const browser = await chromium.launch();
  const p = await browser.newPage({ deviceScaleFactor: 2 });
  const css = baseCss + Object.keys(variants).map(scoped).join('\n');
  for (const v of Object.keys(variants)) {
    await p.setContent(`<!DOCTYPE html><html><head><style>${css}</style></head><body>${stack(v, false)}</body></html>`);
    await p.evaluate(() => document.fonts.ready);
    await p.locator('.stack').screenshot({ path: path.join(__dirname, `tabs-${v}.png`), omitBackground: true });
  }
  await p.setViewportSize({ width: 1480, height: 900 });
  await p.setContent(`<!DOCTYPE html><html><head><style>${css} .all{display:grid;grid-template-columns:688px 688px;gap:8px 40px;padding:10px}</style></head><body><div class="all">${Object.keys(variants).map(v => stack(v, true)).join('')}</div></body></html>`);
  await p.evaluate(() => document.fonts.ready);
  await p.locator('.all').screenshot({ path: path.join(__dirname, 'tabs-all.png'), omitBackground: true });
  await browser.close();
  console.log('ok');
})();
