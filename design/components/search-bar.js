// Renders the search bar component alone, on a transparent background.
// Usage: node search-bar.js
const path = require('path');
const { chromium } = require('playwright');

const html = (theme) => {
  const dark = theme === 'dark';
  return `<!DOCTYPE html><html><head><style>
  *{margin:0;padding:0;box-sizing:border-box}
  html,body{background:transparent}
  body{padding:40px;display:inline-block;font-family:Inter,'Segoe UI',sans-serif;-webkit-font-smoothing:antialiased}
  .search{width:640px;height:56px;border-radius:16px;display:flex;align-items:center;gap:14px;padding:0 20px;font-size:16px;
    background:${dark ? '#1A1B1F' : '#FFFFFF'};
    border:1px solid ${dark ? '#2C2D33' : '#E7E5E4'};
    color:${dark ? '#8B8B94' : '#A8A29E'};
    box-shadow:0 10px 30px rgba(0,0,0,${dark ? '.35' : '.10'})}
  .ph{flex:1}
  .kbd{font:500 11px Inter;padding:2px 6px;border-radius:5px;border:1px solid currentColor;opacity:.6}
  </style></head><body>
  <div class="search">
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
    <span class="ph">Search Google or type a URL</span>
    <span class="kbd">Ctrl L</span>
  </div></body></html>`;
};

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ deviceScaleFactor: 2 });
  for (const theme of ['dark', 'light']) {
    await page.setContent(html(theme));
    await page.evaluate(() => document.fonts.ready);
    const out = path.join(__dirname, `search-bar-${theme}.png`);
    await page.locator('body').screenshot({ path: out, omitBackground: true });
    console.log('wrote', out);
  }
  await browser.close();
})();
