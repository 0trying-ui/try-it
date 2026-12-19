// Redesign variants after a recheck against Apple's design rules (19 Dec 2026).
// Usage (from design/): node components/apple-variants.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;

// Line icons, 1.5 stroke, like the row's own.
const ic = {
  back: '<path d="M10 3 5 8l5 5"/>',
  reload: '<path d="M13 8a5 5 0 1 1-1.5-3.5M13 2.5V5h-2.5"/>',
  lock: '<rect x="4" y="7" width="8" height="6" rx="1.5"/><path d="M6 7V5.5a2 2 0 0 1 4 0V7"/>',
  key: '<circle cx="5" cy="8" r="2.5"/><path d="M7.5 8H14M12 8v2M10 8v1.5"/>',
  puzzle: '<path d="M3 6h2.5a1.5 1.5 0 1 1 3 0H11v2.5a1.5 1.5 0 1 1 0 3V14H3z"/>',
  sliders: '<path d="M2 5h12M2 11h12"/><circle cx="6" cy="5" r="1.6" fill="currentColor"/><circle cx="10" cy="11" r="1.6" fill="currentColor"/>',
  knot: '<circle cx="8" cy="8" r="5"/><path d="M8 3v10M3 8h10"/>',
  min: '<path d="M3 8h10"/>',
  max: '<rect x="3.5" y="3.5" width="9" height="9" rx="1"/>',
  x: '<path d="m4 4 8 8M12 4l-8 8"/>',
  plus: '<path d="M8 3v10M3 8h10"/>',
  dots: '<circle cx="3.5" cy="8" r="1" fill="currentColor"/><circle cx="8" cy="8" r="1" fill="currentColor"/><circle cx="12.5" cy="8" r="1" fill="currentColor"/>',
};
const I = (n, s = 16) => `<svg width=${s} height=${s} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${ic[n]}</svg>`;

const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif;width:1760px;background:#4a525e;padding:40px 50px 50px;color:#F4F4F5}
h1{font:600 26px Inter;color:#fff;margin-bottom:6px;letter-spacing:-.01em}
.lead{color:#e2e5ea;font-size:16px;margin-bottom:30px;max-width:1300px;line-height:1.45}
.v{display:flex;gap:36px;margin-bottom:44px;align-items:flex-start}
.say{width:330px;flex:none}
.say b{display:block;font:600 21px Inter;margin-bottom:8px;letter-spacing:-.01em}
.say p{font-size:14.5px;line-height:1.5;color:#e2e5ea;margin-bottom:8px}
.say li{font-size:14px;line-height:1.45;color:#e2e5ea;margin:0 0 4px 18px}
.shot{width:1300px;border-radius:12px;overflow:hidden;box-shadow:0 16px 40px rgba(0,0,0,.35)}
.row{height:40px;display:flex;align-items:center;padding:0 8px;gap:4px;font-size:13px}
.tab{height:30px;width:200px;border-radius:9px;display:flex;align-items:center;gap:8px;padding:0 10px;color:#8B8B94}
.tab.on{background:#26272C;color:#F4F4F5}
.tile{width:16px;height:16px;border-radius:4px;background:#3A3B40;font:600 9px Inter;color:#C8C8CC;display:flex;align-items:center;justify-content:center;flex:none}
.tab .t{flex:1;white-space:nowrap;overflow:hidden}
.b{width:30px;height:30px;border-radius:8px;display:flex;align-items:center;justify-content:center;color:#A0A0A8;flex:none}
.gap{flex:1}
.pill{width:380px;height:30px;border-radius:9px;background:#1F2025;display:flex;align-items:center;justify-content:center;gap:7px;color:#E4E4E7}
.pill .lk{color:#8B8B94;display:flex}
.login{height:26px;padding:0 12px;border-radius:13px;background:#F4F4F5;color:#141518;font:600 13px Inter;display:flex;align-items:center}
.page{height:190px;background:#fafafa;color:#222;padding:34px 80px;font-size:15px;line-height:1.6}
.page h3{font:600 26px Inter;letter-spacing:-.02em;margin-bottom:10px}
.page .bar{height:10px;border-radius:5px;background:#e6e6e8;margin:10px 0;width:70%}
.note{font-size:12.5px;color:#cfd4db;margin-top:10px}
.frames{display:flex;gap:18px;margin-top:16px}
.fr{background:#141518;border-radius:12px;padding:14px;width:310px;height:150px;position:relative}
.fr .cap{position:absolute;left:14px;bottom:10px;font-size:12px;color:#8B8B94}
.menu{position:absolute;background:#1F2025;border:1px solid #2C2D33;border-radius:10px;padding:4px;width:170px;font-size:12.5px;box-shadow:0 10px 28px rgba(0,0,0,.45);transform-origin:top right}
.menu div{height:26px;display:flex;align-items:center;padding:0 9px;border-radius:6px;color:#E4E4E7}
.sep{width:1px;height:18px;background:#2C2D33;margin:0 6px;flex:none}
`;

const tabs = (on = 'Rust async book') => `
  <div class="tab on"><span class="tile">R</span><span class="t">${on}</span>${I('x', 12)}</div>
  <div class="tab"><span class="tile">W</span><span class="t">Wikipedia</span></div>
  <div class="b">${I('plus', 14)}</div>`;
const page = `<div class="page"><h3>The async book</h3><div class="bar"></div><div class="bar" style="width:55%"></div><div class="bar" style="width:62%"></div></div>`;

// Today, for comparison.
const now = `<div class="shot"><div class="row" style="background:#141518">
  <div class="login">Log in</div>${tabs()}<div class="gap"></div>
  <div class="b" style="color:#5a5a62">${I('back')}</div><div class="b">${I('reload')}</div>
  <div class="pill"><span class="lk">${I('lock', 13)}</span>doc.rust-lang.org</div><div class="gap"></div>
  <div class="b">${I('knot')}</div><div class="b">${I('key')}</div><div class="b">${I('puzzle')}</div><div class="b">${I('sliders')}</div>
  <div class="b">${I('min')}</div><div class="b">${I('max')}</div><div class="b">${I('x')}</div>
</div>${page}</div>`;

// A: same look; press feedback and menus that grow out of their button.
const a = `${now.replace('<div class="tab on">', '<div class="tab on" style="background:#2E2F35;transform:scale(.97)">')}
<div class="frames">
  ${[0.35, 0.75, 1].map((k, i) => `<div class="fr"><div class="b" style="position:absolute;right:14px;top:14px;background:#26272C;color:#E4E4E7">${I('sliders')}</div>
    <div class="menu" style="right:14px;top:50px;transform:scale(${0.85 + 0.15 * k});opacity:${k}"><div>Appearance</div><div style="background:#2E2F35">Browsing</div><div>Privacy</div></div>
    <span class="cap">${['grows from the button', 'still growing, already usable', 'settled, no bounce'][i]}</span></div>`).join('')}
</div>`;

// B: clearer order. Quiet "Log in", tools grouped behind a hairline, the address the brightest thing.
const b = `<div class="shot"><div class="row" style="background:#141518">
  <div class="b" style="border:1px solid #3A3B40;border-radius:15px;width:auto;padding:0 11px;color:#C8C8CC;font:500 12.5px Inter;height:26px">Log in</div>${tabs()}<div class="gap"></div>
  <div class="b" style="color:#5a5a62">${I('back')}</div><div class="b">${I('reload')}</div>
  <div class="pill" style="background:#26272C;color:#fff;font-weight:500"><span class="lk">${I('lock', 13)}</span>doc.rust-lang.org</div><div class="gap"></div>
  <div class="b" style="color:#8B8B94">${I('knot')}</div><div class="b" style="color:#8B8B94">${I('key')}</div><div class="b" style="color:#8B8B94">${I('puzzle')}</div><div class="b" style="color:#8B8B94">${I('sliders')}</div>
  <div class="sep"></div>
  <div class="b" style="color:#6E6E76">${I('min', 14)}</div><div class="b" style="color:#6E6E76">${I('max', 14)}</div><div class="b" style="color:#6E6E76">${I('x', 14)}</div>
</div>${page}</div>`;

// C: glass row. The page's colour shows softly through the row (Windows 11 Mica, drawn by Windows).
const c = `<div class="shot" style="background:linear-gradient(90deg,#e9eef7,#f6efe6)"><div class="row" style="background:rgba(250,250,252,.72);backdrop-filter:blur(30px) saturate(160%);border-bottom:1px solid rgba(0,0,0,.06);color:#26272C">
  <div class="b" style="width:auto;padding:0 11px;height:26px;border-radius:13px;background:rgba(0,0,0,.06);color:#26272C;font:500 12.5px Inter">Log in</div>
  <div class="tab on" style="background:rgba(255,255,255,.85);color:#141518;box-shadow:0 1px 2px rgba(0,0,0,.08)"><span class="tile" style="background:#dcdde2;color:#555">R</span><span class="t">Rust async book</span>${I('x', 12)}</div>
  <div class="tab" style="color:#6b6b74"><span class="tile" style="background:#e2e3e8;color:#666">W</span><span class="t">Wikipedia</span></div>
  <div class="b" style="color:#6b6b74">${I('plus', 14)}</div><div class="gap"></div>
  <div class="b" style="color:#b0b0b8">${I('back')}</div><div class="b" style="color:#55555d">${I('reload')}</div>
  <div class="pill" style="background:rgba(0,0,0,.05);color:#141518"><span class="lk" style="color:#77777f">${I('lock', 13)}</span>doc.rust-lang.org</div><div class="gap"></div>
  ${['knot', 'key', 'puzzle', 'sliders', 'min', 'max', 'x'].map((n) => `<div class="b" style="color:#55555d">${I(n)}</div>`).join('')}
</div>${page}</div>`;

const v = (title, ps, shot) => `<div class="v"><div class="say"><b>${title}</b>${ps}</div><div>${shot}</div></div>`;

const html = `<style>${css}</style>
<h1>Aero, rechecked against Apple's design rules</h1>
<p class="lead">Pick one, or none. Every variant keeps all of today's buttons and the one-row layout; only the look and feel change.</p>
${v('Today', '<p>For comparison: the row as it is now.</p>', now)}
${v('A · Same look, better feel', '<ul><li>Buttons and tabs answer the moment you press, before you let go: a touch darker and 3% smaller.</li><li>Menus and Settings grow out of the button you clicked, not from nowhere.</li><li>Moves use a smooth spring with no bounce, and can turn round half way.</li></ul><p class="note">Nothing new on screen. Mostly felt, not seen.</p>', a)}
${v('B · Clearer order', '<ul><li>"Log in" becomes a quiet outline, so the white button stops being the loudest thing.</li><li>The address is the brightest part of the row.</li><li>A thin line splits your tools from the window buttons, which go a step dimmer.</li></ul><p class="note">Includes A\'s feel too.</p>', b)}
${v('C · Glass row', '<ul><li>The row is frosted glass: the page\'s colour shows softly through (Windows 11\'s own Mica, drawn by Windows).</li><li>Active tab sits on it like a small white card.</li><li>Replaces the colour-matching row.</li></ul><p class="note">Windows 11 only; Windows 10 would get the plain row. Memory still to measure.</p>', c)}
`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 1760, height: 900 }, deviceScaleFactor: 1 });
  await page.setContent(html);
  await page.screenshot({ path: path.join(__dirname, 'apple-variants.png'), fullPage: true });
  await browser.close();
})();
