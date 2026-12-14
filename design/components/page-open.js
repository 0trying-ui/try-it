// Mockups for search + opening a page: typing, two layouts for an open page,
// and the grow animation as steps. Uses the installed Google Chrome.
// Usage: npm install --no-save playwright (PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1), then node page-open.js
const path = require('path');
const { chromium } = require('playwright');

const ACCENT = '#E8743B';
const fs = require('fs');
const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (file, weight) => `@font-face{font-family:Inter;font-weight:${weight};src:url(data:font/otf;base64,${
  fs.readFileSync(path.join(FONTS, file)).toString('base64')})}`;
const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
  *{box-sizing:border-box;margin:0}
  body{font-family:Inter,system-ui,sans-serif;background:transparent}
  .desk{position:relative;width:1440px;height:900px;overflow:hidden;
    background:linear-gradient(160deg,#3b4a5e 0%,#24303f 55%,#1b2330 100%)}
  .win{position:absolute;border-radius:16px;overflow:hidden;background:#141518;
    border:1px solid #2C2D33;box-shadow:0 10px 30px rgba(0,0,0,.35);display:flex;flex-direction:column}
  .bar{height:56px;flex:none;display:flex;align-items:center;gap:14px;padding:0 20px;background:#1A1B1F;
    color:#8B8B94;font-size:16px;border-bottom:1px solid #2C2D33}
  .bar.focus{box-shadow:inset 0 0 0 1.5px ${ACCENT};border-radius:16px 16px 0 0}
  .bar .txt{flex:1;white-space:nowrap;overflow:hidden}
  .bar .typed{color:#F4F4F5}
  .caret{display:inline-block;width:1.5px;height:19px;background:${ACCENT};vertical-align:-4px;margin-left:1px}
  .addr .host{color:#F4F4F5}
  .ctl{display:flex;gap:26px;align-items:center;color:#C8C8CC}
  .strip{height:46px;flex:none;display:flex;gap:2px;padding:6px 8px 8px;background:#141518}
  .tab{flex:1;max-width:200px;display:flex;align-items:center;gap:8px;padding:0 10px;border-radius:9px;
    color:#8B8B94;font-size:12.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .tab.on{background:#26272C;color:#F4F4F5}
  .tile{width:16px;height:16px;border-radius:4px;flex:none;color:#fff;font:600 9.5px Inter;display:grid;place-items:center}
  .plus{width:32px;display:grid;place-items:center;color:#8B8B94}
  .page{flex:1;background:#FAFAF9;color:#1c1917;overflow:hidden;padding:48px 64px}
  .page h1{font:700 34px Georgia,serif;margin-bottom:10px}
  .page .meta{color:#78716c;font-size:14px;margin-bottom:28px}
  .hero{height:220px;border-radius:12px;background:linear-gradient(135deg,#e7d3b8,#c9a27a);margin-bottom:28px}
  .line{height:12px;border-radius:6px;background:#e7e5e4;margin-bottom:12px}
  .login{flex:none;background:#F4F4F5;color:#141518;font:600 12.5px Inter;padding:6px 12px;border-radius:999px}
  .avatar{flex:none;width:28px;height:28px;border-radius:50%;background:linear-gradient(135deg,#E8743B,#b4532a);
    color:#fff;font:600 13px Inter;display:grid;place-items:center;box-shadow:0 0 0 2px #1A1B1F,0 0 0 3px #3a3b40}
  .lockic{display:inline-block;vertical-align:-2px;margin-right:8px;color:#8B8B94}
  .page.shot{padding:0;background-size:100% auto;background-position:top left;background-repeat:no-repeat;background-color:#202124}
  .label{position:absolute;color:#e7e5e4;font:600 20px Inter}
  .note{position:absolute;color:#a8a29e;font:400 15px Inter}
`;
const icon = {
  search: '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>',
  lock: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>',
  min: '<svg width="10" height="10"><path d="M0 5h10" stroke="currentColor"/></svg>',
  max: '<svg width="10" height="10"><rect x=".5" y=".5" width="9" height="9" fill="none" stroke="currentColor"/></svg>',
  close: '<svg width="10" height="10"><path d="M0 0l10 10M10 0 0 10" stroke="currentColor"/></svg>',
  plus: '<svg width="12" height="12"><path d="M1 6h10M6 1v10" stroke="currentColor" stroke-width="1.6"/></svg>',
};
const TABS = [
  ['Rust async book', '#0EA5E9'], ['Weather — 7 day forecast', '#CA8A04'],
  ['Recipe: miso ramen', '#EA580C'], ['Hacker News', '#2563EB'],
];

// The floating block, or the whole window once a page is open.
// lead: what sits at the left of the bar. 'search' (old magnifier), 'login' (signed out), 'avatar' (signed in).
const LEAD = {
  search: () => icon.search,
  login: () => '<span class="login">Log in</span>',
  avatar: () => '<span class="avatar">A</span>',
};
function block({ bar, page = false, active = 2, max = page, lead = 'search', pageImg = null, pageOpacity = 1, activeTab = null }) {
  const ctl = `<div class="ctl">${icon.min}${max ? icon.max : ''}${icon.close}</div>`;
  const tabs = TABS.map(([t, c], i) => (i === active && activeTab ? activeTab : [t, c])).map(([t, c], i) =>
    `<div class="tab ${i === active ? 'on' : ''}"><span class="tile" style="background:${c}">${t[0]}</span>${t}</div>`).join('');
  return `<div class="bar ${bar.focus ? 'focus' : ''}">${LEAD[lead]()}<span class="txt">${bar.lock ? `<span class="lockic">${icon.lock}</span>` : ''}${bar.html}</span>${ctl}</div>
    <div class="strip">${tabs}<div class="plus">${icon.plus}</div></div>
    ${page ? (pageImg ? `<div class="page shot" style="opacity:${pageOpacity};background-image:url(${pageImg})"></div>` : pageHtml()) : ''}`;
}
const pageHtml = () => `<div class="page"><h1>Miso ramen at home</h1><div class="meta">45 min · serves 2</div>
  <div class="hero"></div>${[100, 96, 88, 100, 72].map(w => `<div class="line" style="width:${w}%"></div>`).join('')}</div>`;

const ADDR = { html: '<span class="addr"><span class="host">recipes.example.com</span>/miso-ramen</span>', lock: true };
const BLOCK_W = 640, BLOCK_H = 102, BIG_W = 1152, BIG_H = 720; // big = 80% of a 1440×900 screen

async function shot(p, html, file, size) {
  await p.setViewportSize(size);
  await p.setContent(`<!DOCTYPE html><html><head><style>${css}</style></head><body>${html}</body></html>`);
  await p.evaluate(() => document.fonts.ready);
  await p.screenshot({ path: path.join(__dirname, file), omitBackground: true });
}

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const p = await browser.newPage({ deviceScaleFactor: 1 });

  // 1. Typing: empty-but-focused, then text typed.
  const typing = (label, html, top) => `<div class="label" style="left:40px;top:${top}px">${label}</div>
    <div class="win" style="left:40px;top:${top + 36}px;width:${BLOCK_W}px;height:${BLOCK_H}px">
    ${block({ bar: { focus: true, html } })}</div>`;
  await shot(p, `<div style="position:relative;width:720px;height:340px;background:#24303f">
    ${typing('Click the bar (or Ctrl+L): orange ring, cursor blinks', '<span class="caret"></span>', 20)}
    ${typing('Type, then press Enter', '<span class="typed">miso ramen recipe</span><span class="caret"></span>', 180)}
    </div>`, 'search-typing.png', { width: 720, height: 340 });

  // 2. Page open, variant A: bar and tabs stretch across the whole window.
  const left = (1440 - BIG_W) / 2, top = (900 - BIG_H) / 2;
  await shot(p, `<div class="desk"><div class="win" style="left:${left}px;top:${top}px;width:${BIG_W}px;height:${BIG_H}px">
    ${block({ bar: ADDR, page: true })}</div></div>`, 'page-open-A.png', { width: 1440, height: 900 });

  // 2b. Variant B: the bar keeps its 640px width, centred; tabs and page span the window.
  await shot(p, `<div class="desk"><div class="win" style="left:${left}px;top:${top}px;width:${BIG_W}px;height:${BIG_H}px">
    <div style="display:flex;justify-content:center;background:#141518;padding:10px 0 0">
      <div style="width:${BLOCK_W}px;border-radius:12px;overflow:hidden;border:1px solid #2C2D33">
        ${block({ bar: ADDR, max: true }).split('<div class="strip">')[0]}</div></div>
    <div class="strip">${TABS.map(([t, c], i) => `<div class="tab ${i === 2 ? 'on' : ''}"><span class="tile" style="background:${c}">${t[0]}</span>${t}</div>`).join('')}<div class="plus">${icon.plus}</div></div>
    ${pageHtml()}</div></div>`, 'page-open-B.png', { width: 1440, height: 900 });

  // 3. Grow animation: four moments, shown small side by side.
  const ease = (t) => 1 - Math.pow(1 - t, 3); // ease-out: fast start, gentle stop
  const frames = [0, 0.35, 0.7, 1].map((t, i) => {
    const k = ease(t);
    const w = BLOCK_W + (BIG_W - BLOCK_W) * k, h = BLOCK_H + (BIG_H - BLOCK_H) * k;
    const pageOpacity = Math.max(0, (t - 0.5) / 0.5);
    const ms = Math.round(t * 280);
    return `<div style="position:relative;width:432px;height:310px">
      <div style="transform:scale(.3);transform-origin:0 0;position:absolute">
        <div class="desk"><div class="win" style="left:${(1440 - w) / 2}px;top:${(900 - BIG_H) / 2}px;width:${w}px;height:${h}px">
          ${block({ bar: t === 0 ? { html: '<span class="typed">miso ramen recipe</span>', focus: true } : ADDR, page: t > 0 })
            .replace('class="page"', `class="page" style="opacity:${pageOpacity}"`)}</div></div></div>
      <div class="note" style="left:0;top:282px">${i + 1}. ${['Press Enter', 'Grows from the top', 'Nearly full size', 'Page fades in'][i]} · ${ms} ms</div></div>`;
  }).join('');
  await shot(p, `<div style="display:flex;gap:16px;padding:16px;background:#141518;width:1792px">${frames}</div>`,
    'grow-steps.png', { width: 1792, height: 342 });

  // 4. Login at the left of the bar: signed out (white button) and signed in (profile picture).
  const loginRow = (label, lead, html, top) => `<div class="label" style="left:40px;top:${top}px">${label}</div>
    <div class="win" style="left:40px;top:${top + 36}px;width:${BLOCK_W}px;height:${BLOCK_H}px">
    ${block({ bar: { html }, lead })}</div>`;
  await shot(p, `<div style="position:relative;width:720px;height:340px;background:#24303f">
    ${loginRow('Signed out: small white button, click to log in', 'login', 'Search Google or type a URL', 20)}
    ${loginRow('Signed in: your profile picture, click for account menu', 'avatar', 'Search Google or type a URL', 180)}
    </div>`, 'bar-login.png', { width: 720, height: 340 });

  // 5. Grow into a real results page (the screenshot you sent), signed in.
  const shotUrl = 'data:image/png;base64,' + fs.readFileSync(path.join(__dirname, 'ref/search-results.png')).toString('base64');
  const GADDR = { html: '<span class="addr"><span class="host">google.com</span>/search?q=hth</span>', lock: true };
  const growFrame = (t, w, h, scale) => {
    const k = ease(t);
    const W = BLOCK_W + (BIG_W - BLOCK_W) * k, H = BLOCK_H + (BIG_H - BLOCK_H) * k;
    const bar = t === 0 ? { html: '<span class="typed">hth</span><span class="caret"></span>', focus: true } : GADDR;
    return `<div style="transform:scale(${scale});transform-origin:0 0;position:absolute">
      <div class="desk"><div class="win" style="left:${(1440 - W) / 2}px;top:${(900 - BIG_H) / 2}px;width:${W}px;height:${H}px">
      ${block({ bar, lead: 'avatar', page: t > 0, active: 2, activeTab: t > 0 ? ['hth – Google Search', '#4285F4'] : null, pageImg: shotUrl, pageOpacity: Math.max(0, (t - 0.5) / 0.5) })}</div></div></div>`;
  };
  const steps = [0, 0.35, 0.7, 1].map((t, i) => `<div style="position:relative;width:432px;height:310px">
    ${growFrame(t, 0, 0, 0.3)}
    <div class="note" style="left:0;top:282px">${i + 1}. ${['Type, press Enter', 'Grows from the top', 'Nearly full size', 'Page fades in'][i]} · ${Math.round(t * 280)} ms</div></div>`).join('');
  await shot(p, `<div style="display:flex;gap:16px;padding:16px;background:#141518;width:1792px">${steps}</div>`,
    'grow-to-page.png', { width: 1792, height: 342 });
  await shot(p, `<div style="position:relative;width:1440px;height:900px">${growFrame(1, 0, 0, 1)}</div>`,
    'page-open-results.png', { width: 1440, height: 900 });

  await browser.close();
  console.log('ok');
})();
