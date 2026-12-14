// Generates Ferrum UI design variants as HTML and renders them to PNG.
// Usage: node build-mockups.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const OUT = path.join(__dirname, 'mockups');
const W = 1440, H = 900;

// ---- icons (simple stroke icons, 24x24 viewBox) ----
const P = {
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  dots: '<circle cx="12" cy="5" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="12" cy="19" r="1.2"/>',
  back: '<path d="M15 18l-6-6 6-6"/>',
  fwd: '<path d="M9 6l6 6-6 6"/>',
  reload: '<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>',
  shield: '<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path d="m9 12 2 2 4-4"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9M17 6l3 3M15 8l2 2"/>',
  moon: '<path d="M20 14A8 8 0 0 1 10 4a8 8 0 1 0 10 10z"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
  puzzle: '<path d="M10 4a2 2 0 1 1 4 0v2h4v4h-2a2 2 0 1 0 0 4h2v4h-4v-2a2 2 0 1 0-4 0v2H6v-4h2a2 2 0 1 0 0-4H6V6h4z"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  star: '<path d="m12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  sidebar: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16"/>',
  download: '<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>',
  cmd: '<path d="M9 6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3z"/>',
};
const ic = (n, s = 16, w = 1.8) =>
  `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${P[n]}</svg>`;

// Windows 11 caption buttons
const caption = (color) => `
  <div class="caption" style="color:${color}">
    <span><svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor"/></svg></span>
    <span><svg width="10" height="10" viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9" fill="none" stroke="currentColor"/></svg></span>
    <span><svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0 0 10" stroke="currentColor"/></svg></span>
  </div>`;

// sample data (made-up sites shown as letter tiles, no real logos)
const tabs = [
  { t: 'New Tab', c: '#E8743B', l: 'F', active: true },
  { t: 'Rust async book', c: '#C2410C', l: 'R' },
  { t: 'Weather — 7 day forecast', c: '#0EA5E9', l: 'W' },
  { t: 'Recipe: miso ramen', c: '#16A34A', l: 'M' },
];
const history = [
  { t: 'Tokio tutorial — Spawning', d: 'tokio.rs', time: '2 min ago', c: '#7C3AED', l: 'T' },
  { t: 'Chromium Embedded Framework docs', d: 'bitbucket.org', time: '18 min ago', c: '#2563EB', l: 'C' },
  { t: 'Hacker News', d: 'news.ycombinator.com', time: '1 h ago', c: '#EA580C', l: 'Y' },
  { t: 'Miso ramen in 30 minutes', d: 'seriouseats.com', time: '2 h ago', c: '#16A34A', l: 'S' },
  { t: 'Windows 11 design principles', d: 'learn.microsoft.com', time: 'Yesterday', c: '#0284C7', l: 'M' },
  { t: 'crates.io: adblock', d: 'crates.io', time: 'Yesterday', c: '#CA8A04', l: 'C' },
];
const exts = [
  { n: 'shield', c: '#E8743B', title: 'Ferrum Shield' },
  { n: 'key', c: '#22C55E', title: 'Passwords' },
  { n: 'moon', c: '#A78BFA', title: 'Dark mode ext' },
  { n: 'globe', c: '#38BDF8', title: 'Translate ext' },
];
const tile = (h, s = 18, r = 5) =>
  `<span class="tile" style="background:${h.c};width:${s}px;height:${s}px;border-radius:${r}px;font-size:${Math.round(s * 0.55)}px">${h.l}</span>`;

const base = `
  *{box-sizing:border-box;margin:0;padding:0}
  html,body{width:${W}px;height:${H}px;overflow:hidden}
  body{font-family:Inter,'Segoe UI',sans-serif;-webkit-font-smoothing:antialiased;font-feature-settings:"cv11","ss01"}
  .tile{display:inline-flex;align-items:center;justify-content:center;color:#fff;font-weight:700;flex:none}
  .caption{display:flex;height:100%;align-items:center}
  .caption span{width:46px;height:100%;display:flex;align-items:center;justify-content:center;opacity:.8}
  .kbd{font:500 11px Inter;padding:2px 6px;border-radius:5px;border:1px solid currentColor;opacity:.55}
  .label{position:absolute;left:24px;bottom:20px;font:600 12px Inter;letter-spacing:.08em;text-transform:uppercase;opacity:.45}
`;

// ---------------- Variant A: One-line strip (dark) ----------------
function variantA() {
  return `<!DOCTYPE html><html><head><style>${base}
  body{background:#0F1012;color:#E7E7EA}
  .bar{height:40px;display:flex;align-items:center;background:#16171A;border-bottom:1px solid #222327;padding-left:8px}
  .tabs{display:flex;gap:2px;align-items:center;height:100%}
  .tab{height:30px;display:flex;align-items:center;gap:8px;padding:0 10px;border-radius:8px;width:150px;font-size:12.5px;color:#A1A1AA;white-space:nowrap;overflow:hidden}
  .tab .tt{overflow:hidden;text-overflow:ellipsis;flex:1}
  .tab.active{background:#26272C;color:#F4F4F5}
  .tab .x{opacity:.0}.tab.active .x{opacity:.6}
  .newt{width:30px;height:30px;display:flex;align-items:center;justify-content:center;color:#8B8B94;border-radius:8px}
  .url{flex:1;min-width:380px;white-space:nowrap;overflow:hidden;margin:0 14px;height:28px;max-width:600px;border-radius:8px;background:#0F1012;border:1px solid #2A2B30;display:flex;align-items:center;gap:8px;padding:0 10px;color:#71717A;font-size:12.5px}
  .spacer{flex:1}
  .ext{display:flex;gap:2px;margin-right:6px}
  .ext span{width:30px;height:30px;border-radius:8px;display:flex;align-items:center;justify-content:center}
  .main{height:${H - 40}px;display:flex;flex-direction:column;align-items:center;padding-top:170px}
  .logo{font:700 15px Inter;letter-spacing:.32em;color:#E8743B;margin-bottom:28px}
  .search{width:640px;height:56px;border-radius:16px;background:#1A1B1F;border:1px solid #2C2D33;display:flex;align-items:center;gap:14px;padding:0 20px;color:#8B8B94;font-size:16px;box-shadow:0 10px 40px rgba(0,0,0,.35)}
  .search .ph{flex:1}
  .recent{width:640px;margin-top:44px}
  .recent h4{font:600 11px Inter;letter-spacing:.12em;text-transform:uppercase;color:#6B6B74;margin:0 0 10px 12px;display:flex;align-items:center;gap:6px}
  .row{display:flex;align-items:center;gap:12px;padding:10px 12px;border-radius:10px;font-size:13.5px}
  .row:first-of-type{background:#18191C}
  .row .t{color:#E4E4E7;flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .row .d{color:#71717A;font-size:12.5px;width:170px}
  .row .tm{color:#52525B;font-size:12px;width:70px;text-align:right}
  </style></head><body>
  <div class="bar">
    <div class="tabs">${tabs.map(t => `<div class="tab ${t.active ? 'active' : ''}">${tile(t, 16, 4)}<span class="tt">${t.t}</span><span class="x">${ic('x', 12, 2)}</span></div>`).join('')}
      <div class="newt">${ic('plus', 16)}</div></div>
    <div class="url">${ic('search', 14)}<span>Search Google or type a URL</span></div>
    <div class="spacer"></div>
    <div class="ext">${exts.map(e => `<span style="color:${e.c}">${ic(e.n, 16)}</span>`).join('')}<span style="color:#8B8B94">${ic('dots', 16)}</span></div>
    ${caption('#A1A1AA')}
  </div>
  <div class="main">
    <div class="logo">FERRUM</div>
    <div class="search">${ic('search', 20)}<span class="ph">Search Google or type a URL</span><span class="kbd">Ctrl L</span></div>
    <div class="recent"><h4>${ic('clock', 12, 2)} Recent</h4>
      ${history.map(h => `<div class="row">${tile(h, 22, 6)}<span class="t">${h.t}</span><span class="d">${h.d}</span><span class="tm">${h.time}</span></div>`).join('')}
    </div>
  </div>
  <div class="label" style="color:#fff">A · Strip — one 40px bar, dark</div>
  </body></html>`;
}

// ---------------- Variant B: Floating islands (light) ----------------
function variantB() {
  return `<!DOCTYPE html><html><head><style>${base}
  body{background:#F6F4F1;color:#1C1917}
  .top{height:52px;display:flex;align-items:center;padding:0 0 0 14px;position:relative}
  .pill{display:flex;align-items:center;gap:4px;background:#fff;border-radius:14px;padding:4px;box-shadow:0 1px 2px rgba(28,25,23,.06),0 4px 16px rgba(28,25,23,.06)}
  .tab{height:30px;display:flex;align-items:center;gap:8px;padding:0 12px 0 8px;border-radius:10px;font-size:12.5px;color:#57534E;max-width:180px;white-space:nowrap;overflow:hidden}
  .tab span.tt{overflow:hidden;text-overflow:ellipsis}
  .tab.active{background:#F2EEE9;color:#1C1917;font-weight:500}
  .ib{width:30px;height:30px;border-radius:10px;display:flex;align-items:center;justify-content:center;color:#78716C}
  .center{position:absolute;left:50%;transform:translateX(-50%)}
  .right{margin-left:auto;display:flex;align-items:center;gap:10px}
  .main{display:flex;flex-direction:column;align-items:center;padding-top:150px}
  h1{font:600 34px Inter;letter-spacing:-.02em;margin-bottom:8px}
  .sub{color:#A8A29E;font-size:14px;margin-bottom:30px}
  .search{width:680px;height:60px;border-radius:30px;background:#fff;display:flex;align-items:center;gap:14px;padding:0 10px 0 24px;color:#A8A29E;font-size:16px;box-shadow:0 1px 2px rgba(28,25,23,.06),0 12px 40px rgba(28,25,23,.08)}
  .search .ph{flex:1}
  .go{width:42px;height:42px;border-radius:21px;background:#E8743B;color:#fff;display:flex;align-items:center;justify-content:center}
  .grid{display:grid;grid-template-columns:repeat(3,220px);gap:14px;margin-top:56px}
  .card{background:#fff;border-radius:16px;padding:14px;display:flex;flex-direction:column;gap:10px;box-shadow:0 1px 2px rgba(28,25,23,.05)}
  .card .t{font-size:13px;font-weight:500;line-height:1.35;height:36px;overflow:hidden}
  .card .m{display:flex;justify-content:space-between;font-size:11.5px;color:#A8A29E}
  .sect{font:600 11px Inter;letter-spacing:.12em;text-transform:uppercase;color:#A8A29E;margin-top:50px;margin-bottom:-38px;width:688px}
  </style></head><body>
  <div class="top">
    <div class="pill">${ic('sidebar', 16)}</div>
    <div class="pill center">${tabs.map(t => `<div class="tab ${t.active ? 'active' : ''}">${tile(t, 16, 5)}<span class="tt">${t.t}</span></div>`).join('')}<div class="ib">${ic('plus', 15)}</div></div>
    <div class="right">
      <div class="pill">${exts.map(e => `<div class="ib" style="color:${e.c}">${ic(e.n, 16)}</div>`).join('')}<div class="ib">${ic('dots', 16)}</div></div>
      ${caption('#57534E')}
    </div>
  </div>
  <div class="main">
    <h1>Good evening</h1>
    <div class="sub">Search the web or jump back in</div>
    <div class="search">${ic('search', 20)}<span class="ph">Search Google or type a URL</span><div class="go">${ic('fwd', 18, 2.2)}</div></div>
    <div class="sect">Recently visited</div>
    <div class="grid">${history.map(h => `<div class="card">${tile(h, 26, 8)}<div class="t">${h.t}</div><div class="m"><span>${h.d}</span><span>${h.time}</span></div></div>`).join('')}</div>
  </div>
  <div class="label">B · Islands — floating pills, light</div>
  </body></html>`;
}

// ---------------- Variant C: Vertical sidebar (dark warm) ----------------
function variantC() {
  return `<!DOCTYPE html><html><head><style>${base}
  body{background:#141210;color:#EDE7E1;display:flex}
  .side{width:250px;height:100%;padding:12px 10px;display:flex;flex-direction:column;gap:12px}
  .nav{display:flex;gap:2px;color:#8A817A;align-items:center}
  .nav span{width:28px;height:28px;display:flex;align-items:center;justify-content:center;border-radius:7px}
  .url{height:36px;border-radius:10px;background:#221F1C;display:flex;align-items:center;gap:8px;padding:0 12px;color:#8A817A;font-size:12.5px}
  .exts{display:flex;gap:6px}
  .exts span{flex:1;height:34px;border-radius:10px;background:#1C1A17;display:flex;align-items:center;justify-content:center}
  .h{font:600 10.5px Inter;letter-spacing:.12em;text-transform:uppercase;color:#6B635C;margin:8px 8px 0}
  .tab{height:34px;display:flex;align-items:center;gap:10px;padding:0 10px;border-radius:9px;font-size:13px;color:#B5ACA4}
  .tab.active{background:#2A2622;color:#F5EFE9}
  .newtab{color:#8A817A}
  .side .foot{margin-top:auto;display:flex;gap:4px;color:#6B635C}
  .side .foot span{width:30px;height:30px;display:flex;align-items:center;justify-content:center}
  .content{flex:1;margin:8px 8px 8px 0;border-radius:14px;background:#1B1916;position:relative;display:flex;flex-direction:column;align-items:center;padding-top:190px}
  .capwrap{position:absolute;right:0;top:0;height:34px}
  .search{width:600px;height:54px;border-radius:14px;background:#24211D;border:1px solid #302C27;display:flex;align-items:center;gap:14px;padding:0 18px;color:#8A817A;font-size:15.5px}
  .chips{display:flex;gap:8px;margin-top:18px}
  .chip{height:32px;padding:0 12px 0 8px;border-radius:16px;background:#221F1C;display:flex;align-items:center;gap:8px;font-size:12.5px;color:#C9C0B8}
  .recent{width:600px;margin-top:40px}
  .recent h4{font:600 10.5px Inter;letter-spacing:.12em;text-transform:uppercase;color:#6B635C;margin-bottom:8px}
  .row{display:flex;align-items:center;gap:12px;padding:9px 0;border-bottom:1px solid #24211D;font-size:13.5px}
  .row .t{flex:1}.row .d{color:#7C736C;font-size:12.5px}
  </style></head><body>
  <div class="side">
    <div class="nav"><span>${ic('sidebar', 15)}</span><span>${ic('back', 16)}</span><span>${ic('fwd', 16)}</span><span>${ic('reload', 15)}</span></div>
    <div class="url">${ic('search', 14)}Search or type a URL</div>
    <div class="exts">${exts.map(e => `<span style="color:${e.c}">${ic(e.n, 16)}</span>`).join('')}</div>
    <div class="h">Tabs</div>
    ${tabs.map(t => `<div class="tab ${t.active ? 'active' : ''}">${tile(t, 18, 5)}${t.t}</div>`).join('')}
    <div class="tab newtab">${ic('plus', 16)} New tab</div>
    <div class="foot"><span>${ic('star', 16)}</span><span>${ic('clock', 16)}</span><span>${ic('download', 16)}</span><span>${ic('dots', 16)}</span></div>
  </div>
  <div class="content">
    <div class="capwrap">${caption('#8A817A')}</div>
    <div class="search">${ic('search', 20)}<span>Search Google or type a URL</span></div>
    <div class="chips">${history.slice(0, 4).map(h => `<div class="chip">${tile(h, 18, 9)}${h.d}</div>`).join('')}</div>
    <div class="recent"><h4>Recent</h4>${history.map(h => `<div class="row">${tile(h, 20, 6)}<span class="t">${h.t}</span><span class="d">${h.time}</span></div>`).join('')}</div>
  </div>
  <div class="label" style="color:#fff;left:280px">C · Sidebar — vertical tabs, warm dark</div>
  </body></html>`;
}

// ---------------- Variant D: Zen / command palette (graphite) ----------------
function variantD() {
  return `<!DOCTYPE html><html><head><style>${base}
  body{background:radial-gradient(1200px 700px at 50% 20%,#1E2230 0%,#0B0C10 70%);color:#E6E8EE}
  .top{height:30px;display:flex;align-items:center;padding-left:14px;gap:8px}
  .dot{height:6px;border-radius:3px;background:#3A3F4F}
  .dot.a{width:26px;background:#E8743B}.dot.b{width:6px}
  .top .hint{font-size:11px;color:#4B5163;margin-left:10px}
  .top .exts{margin-left:auto;display:flex;gap:2px;opacity:.7}
  .top .exts span{width:28px;height:28px;display:flex;align-items:center;justify-content:center}
  .main{display:flex;flex-direction:column;align-items:center;padding-top:120px}
  .pal{width:720px;border-radius:18px;background:rgba(22,24,32,.85);border:1px solid #2A2E3B;box-shadow:0 30px 80px rgba(0,0,0,.5);overflow:hidden}
  .in{height:62px;display:flex;align-items:center;gap:14px;padding:0 22px;font-size:18px;color:#F2F3F7;border-bottom:1px solid #232634}
  .in .cur{width:2px;height:22px;background:#E8743B;margin-left:-10px}
  .in .ph{color:#5C6275;flex:1}
  .grp{padding:8px}
  .gh{font:600 10.5px Inter;letter-spacing:.12em;text-transform:uppercase;color:#5C6275;padding:8px 14px 6px}
  .it{display:flex;align-items:center;gap:12px;height:40px;padding:0 14px;border-radius:10px;font-size:13.5px;color:#C9CDD8}
  .it.sel{background:#232737;color:#fff}
  .it .r{margin-left:auto;font-size:12px;color:#5C6275}
  .ico{width:22px;height:22px;border-radius:6px;background:#232737;display:flex;align-items:center;justify-content:center;color:#9AA0B4}
  .foot{display:flex;gap:18px;padding:12px 22px;border-top:1px solid #232634;font-size:11.5px;color:#5C6275}
  .foot b{font-weight:500;color:#8A90A3}
  </style></head><body>
  <div class="top"><span class="dot a"></span><span class="dot b"></span><span class="dot b"></span><span class="dot b"></span><span class="hint">4 tabs · Ctrl K for everything</span>
    <div class="exts">${exts.map(e => `<span style="color:${e.c}">${ic(e.n, 15)}</span>`).join('')}</div>${caption('#6B7186')}</div>
  <div class="main"><div class="pal">
    <div class="in">${ic('search', 20)}<span class="cur"></span><span class="ph">Search Google, type a URL, or a command…</span><span class="kbd">Ctrl K</span></div>
    <div class="grp"><div class="gh">Open tabs</div>
      ${tabs.slice(1).map((t, i) => `<div class="it ${i === 0 ? 'sel' : ''}">${tile(t, 22, 6)}${t.t}<span class="r">Switch to tab ↵</span></div>`).join('')}
    </div>
    <div class="grp" style="padding-top:0"><div class="gh">Recent</div>
      ${history.slice(0, 4).map(h => `<div class="it">${tile(h, 22, 6)}${h.t}<span class="r">${h.d} · ${h.time}</span></div>`).join('')}
    </div>
    <div class="grp" style="padding-top:0"><div class="gh">Actions</div>
      <div class="it"><span class="ico">${ic('puzzle', 13)}</span>Extensions<span class="r">Ctrl Shift E</span></div>
      <div class="it"><span class="ico">${ic('lock', 13)}</span>New private window<span class="r">Ctrl Shift N</span></div>
    </div>
    <div class="foot"><span><b>↑↓</b> move</span><span><b>↵</b> open</span><span><b>Tab</b> switch group</span><span><b>Esc</b> close</span></div>
  </div></div>
  <div class="label" style="color:#fff">D · Zen — hidden chrome, command palette</div>
  </body></html>`;
}

// ---------------- Variant A while browsing (to show the bar on a real page) ----------------
function variantABrowsing() {
  let html = variantA();
  html = html.replace('<div class="tab active">', '<div class="tab">').replace(
    /<div class="tab ">(<span class="tile" style="background:#C2410C)/, '<div class="tab active">$1');
  html = html.replace(/<div class="url">[\s\S]*?<\/div>/,
    `<div class="url" style="color:#D4D4D8">${ic('lock', 13)}<span><span style="color:#71717A">rust-lang.github.io</span>/async-book/01_getting_started</span></div>`);
  html = html.replace(/<div class="main">[\s\S]*<div class="label"/, `<div style="height:${H - 40}px;background:#fff;color:#1f2937;padding:60px 0 0 260px;font-family:Georgia,serif">
    <div style="font:600 13px Inter;color:#9ca3af;margin-bottom:18px">Asynchronous Programming in Rust</div>
    <h1 style="font:700 40px Georgia;margin-bottom:22px">Getting Started</h1>
    ${[1, 2, 3, 4].map(() => '<p style="font-size:18px;line-height:1.7;max-width:760px;margin-bottom:18px;color:#374151">Welcome to Asynchronous Programming in Rust! If you\'re looking to start writing asynchronous Rust code, you\'ve come to the right place. Whether you\'re building a web server, a database, or an operating system, this book will show you how to use Rust\'s asynchronous programming tools to get the most out of your hardware.</p>').join('')}
  </div><div class="label"`);
  return html.replace('A · Strip — one 40px bar, dark', 'A · Strip — while browsing').replace('style="color:#fff">A · Strip — while', 'style="color:#000">A · Strip — while');
}

(async () => {
  const variants = { 'A-strip': variantA, 'A2-strip-browsing': variantABrowsing, 'B-islands': variantB, 'C-sidebar': variantC, 'D-zen': variantD };
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: 2 });
  for (const [name, fn] of Object.entries(variants)) {
    const file = path.join(OUT, `${name}.html`);
    fs.writeFileSync(file, fn());
    await page.goto('file://' + file);
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: path.join(OUT, `${name}.png`) });
    console.log('wrote', name);
  }
  await browser.close();
})();
