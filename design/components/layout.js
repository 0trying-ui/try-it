// Composes the pieces built so far into one transparent layout image:
// window controls at the top right, search bar in the middle.
// Usage: node layout.js
const path = require('path');
const { chromium } = require('playwright');
const wc = require('./window-controls.js');

const W = 1440, H = 420;
const page = (theme, state = 'normal') => {
  const dark = theme === 'dark';
  return `<!DOCTYPE html><html><head><style>${wc.css}
  body{padding:0;width:${W}px;height:${H}px;position:relative;display:block}
  .top{position:absolute;top:14px;right:16px}
  .stack{position:absolute;left:50%;top:150px;transform:translateX(-50%);padding:24px}
  .wcrow{display:flex;justify-content:flex-end;padding:0 6px 10px 0}
  .search{
    width:640px;height:56px;border-radius:16px;display:flex;align-items:center;gap:14px;padding:0 20px;font-size:16px;
    background:${dark ? '#1A1B1F' : '#FFFFFF'};border:1px solid ${dark ? '#2C2D33' : '#E7E5E4'};
    color:${dark ? '#8B8B94' : '#A8A29E'};box-shadow:0 10px 30px rgba(0,0,0,${dark ? '.35' : '.10'})}
  .ph{flex:1}
  .sep{width:1px;height:22px;background:${dark ? '#2C2D33' : '#E7E5E4'};margin:0 2px}
  .kbd{font:500 11px Inter;padding:2px 6px;border-radius:5px;border:1px solid currentColor;opacity:.6}
  </style></head><body class="${theme}">
  <div class="stack"><div class="wcrow">${wc.controls(state, false)}</div>
  <div class="search">
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
    <span class="ph">Search Google or type a URL</span><span class="kbd">Ctrl L</span>
  </div></div></body></html>`;
};

(async () => {
  const browser = await chromium.launch();
  const p = await browser.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: 2 });
  for (const theme of ['dark', 'light']) {
    await p.setContent(page(theme));
    await p.evaluate(() => document.fonts.ready);
    await p.screenshot({ path: path.join(__dirname, `layout-${theme}.png`), omitBackground: true });
    // close-ups of just the bar, normal and hover
    for (const state of ['normal', 'hover']) {
      await p.setContent(page(theme, state));
      await p.evaluate(() => document.fonts.ready);
      await p.locator('.stack').screenshot({ path: path.join(__dirname, `bar-${theme}-${state}.png`), omitBackground: true });
    }
  }
  await browser.close();
  console.log('ok');
})();
