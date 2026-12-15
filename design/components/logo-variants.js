// Logo options for Aero, side by side: big, and at taskbar sizes (48/32/16), on dark and light.
// Usage (from design/): node components/logo-variants.js  →  components/logo-variants.png
//
// Brief (hand-drawn SVG; no paid image service, per the person's rule):
//   Subject:    Aero's app icon. Aero = "light and airy"; a quiet, minimal browser (ref: Search).
//   Style:      flat vector, no gradients or glow, one accent at most.
//   Palette:    #1A1B1F tile, #2C2D33 edge, #F4F4F5 ink, #8B8B94 dim, #E8743B accent (Aero's own).
//   Background: transparent around the shape.
//   Output:     SVG, 256×256 viewBox; must still read at 16 px.
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;

const INK = '#F4F4F5', ACC = '#E8743B', TILE = '#1A1B1F', EDGE = '#2C2D33', DIM = '#8B8B94';
const tile = (fill = TILE, edge = EDGE) => `<rect x="8" y="8" width="240" height="240" rx="56" fill="${fill}" stroke="${edge}" stroke-width="4"/>`;
const svg = (body) => `<svg viewBox="0 0 256 256" xmlns="http://www.w3.org/2000/svg">${body}</svg>`;

const variants = {
  now: {
    name: 'Now',
    idea: 'Letter tile like the tabs, orange loading line',
    svg: svg(`<defs><clipPath id="c"><rect x="8" y="8" width="240" height="240" rx="56"/></clipPath></defs>${tile()}
      <rect x="8" y="226" width="240" height="22" fill="${ACC}" clip-path="url(#c)"/>
      <text x="128" y="180" text-anchor="middle" font-family="Inter" font-weight="600" font-size="150" fill="${INK}">A</text>`),
  },
  airflow: {
    name: 'Airflow',
    idea: 'Three lines of moving air; "aero" means air',
    svg: svg(`${tile()}<g fill="none" stroke-width="18" stroke-linecap="round">
      <path d="M52 92 H154 A26 26 0 1 0 128 66" stroke="${ACC}"/>
      <path d="M52 136 H204" stroke="${INK}"/>
      <path d="M52 180 H136 A26 26 0 1 1 110 206" stroke="${INK}"/></g>`),
  },
  float: {
    name: 'Floating A',
    idea: 'An A whose crossbar floats away as a light dot',
    svg: svg(`${tile()}<path d="M70 200 L128 62 L186 200" fill="none" stroke="${INK}" stroke-width="26" stroke-linecap="round" stroke-linejoin="round"/>
      <circle cx="128" cy="158" r="17" fill="${ACC}"/>`),
  },
  block: {
    name: 'The block',
    idea: "Aero's own floating search block, focused",
    svg: svg(`<rect x="16" y="60" width="224" height="136" rx="30" fill="${TILE}" stroke="${EDGE}" stroke-width="4"/>
      <line x1="18" y1="126" x2="238" y2="126" stroke="${ACC}" stroke-width="6"/>
      <rect x="36" y="80" width="48" height="28" rx="14" fill="${INK}"/>
      <rect x="98" y="90" width="84" height="8" rx="4" fill="#5A5B63"/>
      <rect x="34" y="144" width="66" height="32" rx="10" fill="#3A3B40"/>
      <rect x="108" y="144" width="66" height="32" rx="10" fill="#26272C"/>`),
  },
  orange: {
    name: 'Orange a',
    idea: 'Bold accent tile, lowercase a; easy to spot',
    svg: svg(`<rect x="8" y="8" width="240" height="240" rx="56" fill="${ACC}"/>
      <text x="128" y="180" text-anchor="middle" font-family="Inter" font-weight="600" font-size="176" fill="#FFFFFF">a</text>`),
  },
  rising: {
    name: 'Rising',
    idea: 'A light shape rising above the line; lightness',
    svg: svg(`${tile()}<circle cx="128" cy="104" r="42" fill="${ACC}"/>
      <g stroke-linecap="round" stroke-width="14"><line x1="64" y1="172" x2="192" y2="172" stroke="${INK}"/>
      <line x1="96" y1="202" x2="160" y2="202" stroke="${DIM}"/></g>`),
  },
  light: {
    name: 'Light tile',
    idea: '"Now", but white: light and airy, like the name',
    svg: svg(`<defs><clipPath id="c2"><rect x="8" y="8" width="240" height="240" rx="56"/></clipPath></defs>${tile('#F4F4F5', '#D9D9DE')}
      <rect x="8" y="226" width="240" height="22" fill="${ACC}" clip-path="url(#c2)"/>
      <text x="128" y="180" text-anchor="middle" font-family="Inter" font-weight="600" font-size="150" fill="${TILE}">A</text>`),
  },
};

// Inline, not <img>: an SVG image can't use the page's Inter font.
const at = (svgText, n) => svgText.replace('<svg ', `<svg width="${n}" height="${n}" `);
const sizes = (s) => `<div class="sizes">${[48, 32, 16].map((n) => at(s, n)).join('')}</div>`;
const card = (key, i) => {
  const v = variants[key];
  const src = v.svg;
  const label = key === 'now' ? 'Now (current)' : `${i} · ${v.name}`;
  return `<div class="card ${key === 'now' ? 'now' : ''}"><h2>${label}</h2><p>${v.idea}</p>
    <div class="pair"><div class="bg dark">${at(src, 112)}${sizes(src)}</div>
    <div class="bg light">${at(src, 112)}${sizes(src)}</div></div></div>`;
};

const keys = Object.keys(variants);
const html = `<style>${face('Inter-Regular.otf', 400)}${face('Inter-SemiBold.otf', 600)}
*{box-sizing:border-box;margin:0} body{font-family:Inter;background:#2a3544;padding:28px;width:1300px}
h1{color:#e7e5e4;font:600 20px Inter;margin-bottom:4px} .sub{color:#a8a29e;font-size:13px;margin-bottom:20px}
.grid{display:grid;grid-template-columns:repeat(3,1fr);gap:18px}
.card{background:#1b222c;border-radius:12px;padding:16px} .card.now{outline:1px dashed #4b5563}
.card h2{color:#e7e5e4;font:600 15px Inter} .card p{color:#a8a29e;font-size:12.5px;margin:3px 0 12px}
.pair{display:flex;gap:8px} .bg{flex:1;border-radius:8px;padding:12px;display:flex;flex-direction:column;align-items:center;gap:10px}
.dark{background:#202020} .light{background:#F3F3F3}
.sizes{display:flex;align-items:flex-end;gap:12px;height:48px}
</style><h1>Aero logo options</h1><p class="sub">Each shown big, then at taskbar sizes 48 / 32 / 16 px, on Windows' dark and light backgrounds.</p>
<div class="grid">${keys.slice(1).map((k, i) => card(k, i + 1)).join('')}${card('now', 0)}</div>`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 1300, height: 400 }, deviceScaleFactor: 1 });
  await page.setContent(html);
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(300);
  await page.screenshot({ path: path.join(__dirname, 'logo-variants.png'), fullPage: true });
  await browser.close();
  fs.writeFileSync(path.join(__dirname, 'logo-variants.json'), JSON.stringify(Object.fromEntries(keys.map((k) => [k, variants[k].svg])), null, 1));
})();
