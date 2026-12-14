// Window controls: Windows placement and order (minimize, maximize, close at the far right),
// drawn as macOS-style coloured circles. Glyphs appear on hover; grey when the window is inactive.
// Usage: node window-controls.js   (writes transparent PNGs next to this file)
const path = require('path');
const { chromium } = require('playwright');

const glyph = {
  min: '<path d="M3 6h6" />',
  max: '<rect x="3" y="3" width="6" height="6" rx="0.6" />',
  restore: '<rect x="2.5" y="4" width="5.5" height="5.5" rx="0.6"/><path d="M4.5 4V2.6h5v5H8"/>',
  close: '<path d="M3.5 3.5l5 5M8.5 3.5l-5 5" />',
};
const btn = (kind, color, state, icon = kind) => `
  <span class="b" style="--c:${state === 'inactive' ? 'var(--off)' : color}">
    ${state === 'hover' ? `<svg viewBox="0 0 12 12">${glyph[icon]}</svg>` : ''}
  </span>`;

const controls = (state, maximized) => `
  <div class="wc">
    ${btn('min', '#FEBC2E', state)}
    ${btn('max', '#28C840', state, maximized ? 'restore' : 'max')}
    ${btn('close', '#FF5F57', state)}
  </div>`;

const css = `
  *{margin:0;padding:0;box-sizing:border-box}
  html,body{background:transparent}
  body{display:inline-block;padding:24px;font-family:Inter,'Segoe UI',sans-serif}
  .wc{display:flex;gap:9px;align-items:center}
  .b{width:14px;height:14px;border-radius:50%;background:var(--c);
     box-shadow:inset 0 0 0 .5px rgba(0,0,0,.18);display:flex;align-items:center;justify-content:center}
  .b svg{width:10px;height:10px;fill:none;stroke:rgba(0,0,0,.55);stroke-width:1.3;stroke-linecap:round;stroke-linejoin:round}
  .dark{--off:#3A3B40}.light{--off:#D6D3D1}
  .grid{display:grid;grid-template-columns:auto auto;gap:18px 28px;align-items:center}
  .lbl{font:500 12px Inter;color:#8B8B94}
`;

const sheet = (theme) => `<!DOCTYPE html><html><head><style>${css}</style></head>
  <body class="${theme}"><div class="grid">
    <span class="lbl">Normal</span>${controls('normal', false)}
    <span class="lbl">Hover</span>${controls('hover', false)}
    <span class="lbl">Hover (maximized)</span>${controls('hover', true)}
    <span class="lbl">Window inactive</span>${controls('inactive', false)}
  </div></body></html>`;

if (require.main === module) (async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ deviceScaleFactor: 2 });
  for (const theme of ['dark', 'light']) {
    await page.setContent(sheet(theme));
    await page.evaluate(() => document.fonts.ready);
    await page.locator('body').screenshot({ path: path.join(__dirname, `window-controls-${theme}.png`), omitBackground: true });
  }
  // Big zoomed hover state for a close look
  await page.setContent(`<!DOCTYPE html><html><head><style>${css} body{zoom:4}</style></head><body class="dark">${controls('hover', false)}</body></html>`);
  await page.locator('body').screenshot({ path: path.join(__dirname, 'window-controls-zoom.png'), omitBackground: true });
  await browser.close();
  console.log('ok');
})();
module.exports = { controls, css };
