// Storyboard for Aero's first-start animation: the Claude spark spins and becomes the dot of the
// Floating A, which grows into the setup window; after "Start browsing" the block builds itself.
// Usage (from design/): node components/startup-variants.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;
const spark = 'data:image/png;base64,' + fs.readFileSync(path.join(__dirname, 'icons/claude-spark.png')).toString('base64');

// The Floating A on the 256 grid of app-icon.js. `a` = how much of the A is drawn (0–1),
// `dot` = the crossbar dot's colour, `tile` = tile opacity.
const icon = (size, { a = 1, dot = '#F4F4F5', tile = 1, dotR = 17 } = {}) => `
<svg width=${size} height=${size} viewBox="0 0 256 256">
  <rect x=8 y=8 width=240 height=240 rx=56 fill="#1A1B1F" stroke="#2C2D33" stroke-width=4 opacity="${tile}"></rect>
  <path d="M70 200 L128 62 L186 200" fill=none stroke="#F4F4F5" stroke-width=26 stroke-linecap=round stroke-linejoin=round
        pathLength="1" stroke-dasharray="${a} 1"></path>
  <circle cx="128" cy="158" r="${dotR}" fill="${dot}"></circle>
</svg>`;

const sparkImg = (size, deg, opacity = 1) => `<img src="${spark}" width=${size} height=${size} style="transform:rotate(${deg}deg);opacity:${opacity}">`;
const words = (o = 1) => `<div class=words style="opacity:${o}">Built with Claude</div>`;

// The setup window, small or full; `o` fades its contents in.
const setup = (w, h, o = 1) => `
<div class=win style="width:${w}px;height:${h}px">
  <div style="opacity:${o}">
    <div class=t>Make Aero yours <span>Skip</span></div>
    <div class=h>Search engine</div>
    <div class=seg><b>Google</b><i>DuckDuckGo</i><i>Bing</i></div>
    <div class=sw>Block ads and trackers <u class=on></u></div>
    <div class=sw>Use less memory <u></u></div>
    <div class=foot><span>Change any time in Settings.</span><em>Start browsing</em></div>
  </div>
</div>`;

const bar = (o = 1, dy = 0) => `<div class=bar style="opacity:${o};transform:translateY(${dy}px)"><span>Search Google or type a URL</span></div>`;
const block = ({ bar: b = 1, barDy = 0, strip = 1, stripDy = 0, btn = 1 } = {}) => `
<div class=block>
  <div class=bar style="opacity:${b};transform:translateY(${barDy}px)">
    <span>Search Google or type a URL</span>
    <span class=btns style="opacity:${btn}">⚿&nbsp;&nbsp;⚙&nbsp;&nbsp;—&nbsp;&nbsp;✕</span>
  </div>
  <div class=strip style="opacity:${strip};transform:translateY(${stripDy}px)"><span class=tab><i>N</i>New Tab ✕</span> +</div>
</div>`;

const frame = (time, inner, note = '') => `<div class=f><div class=stage>${inner}</div><div class=time>${time}</div><div class=note>${note}</div></div>`;

const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif;width:1760px;background:#3a3f47;padding:40px 50px 50px;color:#F4F4F5}
h1{font:600 28px Inter;margin-bottom:6px}
.lead{color:#d6d9de;font-size:16px;margin-bottom:30px}
h2{font:600 21px Inter;margin:34px 0 4px}
.sub{color:#d6d9de;font-size:14.5px;margin-bottom:16px}
.row{display:flex;gap:14px}
.f{width:270px}
.stage{height:230px;border-radius:14px;background:#5b636f;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:10px;position:relative;overflow:hidden}
.time{font:600 14px Inter;margin-top:8px}
.note{font-size:13px;color:#d6d9de;line-height:1.4;margin-top:2px}
.words{font:500 12px Inter;color:#c9ccd2;letter-spacing:.1px}
.win{background:#1A1B1F;border:1px solid #2C2D33;border-radius:16px;padding:12px;overflow:hidden;font-size:9px}
.win .t{font:600 11px Inter;display:flex;justify-content:space-between}.win .t span{font:400 9px Inter;color:#8B8B94}
.win .h{color:#8B8B94;font:600 8px Inter;margin:7px 0 4px}
.seg{display:inline-flex;background:#26272C;border-radius:6px;padding:2px;gap:2px}.seg b,.seg i{font:400 8.5px Inter;padding:3px 6px;border-radius:5px;font-style:normal;color:#8B8B94}.seg b{background:#34353B;color:#F4F4F5}
.sw{display:flex;justify-content:space-between;align-items:center;margin-top:7px;font-size:9px}
.sw u{width:20px;height:12px;border-radius:6px;background:#34353B}.sw u.on{background:#F4F4F5}
.foot{display:flex;justify-content:space-between;align-items:center;margin-top:10px;border-top:1px solid #2C2D33;padding-top:8px;color:#8B8B94;font-size:8px}
.foot em{font:600 9px Inter;font-style:normal;background:#F4F4F5;color:#1A1B1F;border-radius:10px;padding:4px 9px}
.block{width:240px}
.bar{height:34px;background:#1A1B1F;border:1px solid #2C2D33;border-radius:12px 12px 0 0;display:flex;align-items:center;justify-content:space-between;padding:0 10px;font-size:9.5px;color:#8B8B94}
.btns{font-size:9px;color:#C8C8CC}
.strip{height:30px;background:#16171A;border:1px solid #2C2D33;border-top:0;border-radius:0 0 12px 12px;display:flex;align-items:center;gap:8px;padding:0 6px;font-size:9px;color:#8B8B94}
.tab{background:#26272C;border-radius:7px;padding:4px 7px;color:#E4E4E7;display:flex;gap:5px;align-items:center}.tab i{font:600 7px Inter;font-style:normal;background:#34353B;border-radius:3px;padding:1px 3px}
.ghost{position:absolute}
`;

// Variant 1: the whole icon (A + tile) is drawn around the dot, then the tile grows into the window.
const v1 = [
  frame('0.0 s', sparkImg(70, 0) + words(), 'The Claude spark, no background, with "Built with Claude" under it.'),
  frame('0.5 s', sparkImg(54, 200) + words(0.5), 'It spins and gets smaller; the words fade.'),
  frame('0.9 s', `<div style="width:34px;height:34px;border-radius:50%;background:radial-gradient(#F4F4F5 52%,transparent 54%)"></div>`, 'It ends as a small white dot.'),
  frame('1.2 s', icon(110, { a: 0.55, tile: 0.4 }), 'The A draws itself around the dot, on its tile: the Aero icon.'),
  frame('1.6 s', icon(120), 'The full Floating A holds for a moment.'),
  frame('1.9 s', setup(200, 150, 0), 'The tile grows into the setup window; the A fades.'),
  frame('2.2 s', setup(240, 186), 'The setup window, ready.'),
];

// Variant 2: only the dot grows into the window; the A appears and leaves around it.
const v2 = [
  frame('0.0 s', sparkImg(70, 0) + words(), 'Same start: the spark and the words.'),
  frame('0.6 s', sparkImg(40, 300, 0.8), 'It spins faster as it shrinks.'),
  frame('1.0 s', icon(120, { tile: 0 }), 'It lands as the dot; the white A appears around it, no tile.'),
  frame('1.5 s', icon(120, { a: 0.3, tile: 0 }), 'The A lines pull back; only the dot stays.'),
  frame('1.8 s', `<div style="width:90px;height:70px;border-radius:30px;background:#1A1B1F;border:1px solid #2C2D33"></div>`, 'The dot swells and darkens into a soft rounded shape.'),
  frame('2.1 s', setup(240, 186, 0.6), 'It becomes the window; the contents fade in.'),
  frame('2.3 s', setup(240, 186), 'The setup window, ready.'),
];

// After Start browsing (your pick): bar first, then the tabs, then the buttons.
const after = [
  frame('0.0 s', setup(240, 186), 'You press Start browsing.'),
  frame('0.15 s', setup(240, 186, 0.3), 'The window fades and drops a little.'),
  frame('0.35 s', `<div class=block>${bar(0.6, -6)}</div>`, 'The search bar slides down into place.'),
  frame('0.55 s', block({ strip: 0.6, stripDy: -10, btn: 0 }), 'The tab row drops out from under it.'),
  frame('0.75 s', block({ btn: 0.5 }), 'The buttons fade in, left to right.'),
  frame('0.9 s', block(), 'Done: the normal search block, with the cursor in it.'),
];

const html = `<style>${css}</style>
<h1>Aero's first start</h1>
<div class=lead>Two ways for the spark to become the setup window. Both take about 2 seconds, once only. The ending is the same for both.</div>
<h2>1 · The icon builds, then grows</h2><div class=sub>The spark becomes the dot, the whole Aero icon is drawn around it, then the icon's tile grows into the window.</div>
<div class=row>${v1.join('')}</div>
<h2>2 · Only the dot grows</h2><div class=sub>The spark becomes the dot, the A shows briefly around it, then the dot alone swells into the window.</div>
<div class=row>${v2.join('')}</div>
<h2>Then · bar first, then tabs (your pick)</h2><div class=sub>After Start browsing, the search block builds itself piece by piece.</div>
<div class=row>${after.join('')}</div>`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 1760, height: 800 }, deviceScaleFactor: 1 });
  await page.setContent(html);
  await page.screenshot({ path: path.join(__dirname, 'startup-variants.png'), fullPage: true });
  await browser.close();
  console.log('written');
})();
