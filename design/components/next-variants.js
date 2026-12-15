// Variants for suggestions while typing, downloads, and filling saved passwords.
// Usage (from design/): node components/next-variants.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;
const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif;width:1500px;background:#4a525e;padding:44px 50px 50px}
h1{font:600 26px Inter;color:#fff;margin-bottom:30px}
.v{display:flex;gap:44px;align-items:flex-start;margin-bottom:42px}
.v:last-child{margin-bottom:0}
.say{width:290px;flex:none;color:#fff;padding-top:8px}
.say b{display:block;font:600 19px Inter;margin-bottom:8px}
.say p{font-size:15px;line-height:1.45;color:#e2e5ea}
.block{width:640px;border-radius:16px;background:#141518;border:1px solid #2C2D33;box-shadow:0 12px 34px rgba(0,0,0,.35);overflow:hidden;color:#F4F4F5}
.bar{height:56px;background:#1A1B1F;display:flex;align-items:center;padding:0 20px 0 14px;gap:14px;font-size:16px}
.login{height:30px;padding:0 13px;border-radius:15px;background:#F4F4F5;color:#141518;font:600 13px Inter;display:grid;place-items:center;flex:none}
.sp{flex:1}.dim{color:#8B8B94}.sel{background:#4a4b52;border-radius:2px}
.cur{display:inline-block;width:2px;height:20px;background:#fff;vertical-align:-4px}
.strip{height:46px;display:flex;align-items:center;gap:4px;padding:0 8px;border-top:1px solid #2C2D33;font-size:13px}
.tab{display:flex;align-items:center;gap:9px;height:30px;padding:0 11px;border-radius:8px;color:#8B8B94;width:150px;white-space:nowrap}
.tab.on{background:#26272C;color:#F4F4F5}
.tile{width:17px;height:17px;border-radius:4px;background:#2C2D33;color:#C8C8CC;font:600 10px Inter;display:grid;place-items:center;flex:none}
.on .tile{background:#3A3B40;color:#fff}
.list{padding:6px 8px;border-top:1px solid #2C2D33}
.it{display:flex;align-items:center;gap:12px;height:38px;padding:0 12px;border-radius:9px;font-size:14px}
.it.on{background:#26272C}.it span:last-child{margin-left:auto}
.win{width:1066px;height:214px;border-radius:12px;background:#fff;overflow:hidden;box-shadow:0 12px 34px rgba(0,0,0,.35);position:relative}
.row{height:40px;background:#141518;color:#F4F4F5;display:flex;align-items:center;padding:0 16px 0 10px;gap:8px;font-size:13px}
.pill{width:300px;height:30px;border-radius:10px;background:#1F2025;display:flex;align-items:center;justify-content:center;gap:8px}
.ctl{display:flex;gap:17px;margin-left:12px;color:#C8C8CC}
.page{padding:26px 46px;color:#1c1917}
.page h2{font:600 22px Inter;margin-bottom:14px}
.ln{height:9px;border-radius:5px;background:#ececec;margin-bottom:12px}
.in{width:330px;height:38px;border:1px solid #bdbdbd;border-radius:7px;font-size:14px;display:flex;align-items:center;padding:0 12px;margin-bottom:10px;color:#757575}
`;
const svg = (w, d, s = 1.2) => `<svg width="${w}" height="${w}" viewBox="0 0 ${w} ${w}" fill="none" stroke="currentColor" stroke-width="${s}" stroke-linecap="round">${d}</svg>`;
const min = svg(10, '<path d="M0 5h10"/>'), max = svg(10, '<path d="M.6.6h8.8v8.8H.6z"/>'), x = svg(10, '<path d="M1 1l8 8M9 1 1 9"/>');
const plus = svg(12, '<path d="M1 6h10M6 1v10"/>', 1.4);
const lock = svg(13, '<path d="M2.5 6h8v5.5h-8zM4 6V4.2a2.5 2.5 0 0 1 5 0V6"/>');
const key = svg(18, '<circle cx="6" cy="9" r="3.4"/><path d="M9.4 9H16M13.5 9v3"/>', 1.5);
const down = '<path d="M11 6v8M7.8 11.2 11 14.4l3.2-3.2"/>';
const ring = `<svg width="24" height="24" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><circle cx="11" cy="11" r="9.5" stroke="#3A3B40"/><path d="M11 1.5a9.5 9.5 0 0 1 4.1 18.1"/>${down}</svg>`;
const tab = (l, t, on) => `<div class="tab ${on ? 'on' : ''}"><span class="tile">${l}</span>${t}</div>`;
const strip = `<div class="strip">${tab('W', 'Wikipedia')}${tab('G', 'GitHub')}${tab('N', 'New Tab', 1)}<div style="padding:0 10px" class="dim">${plus}</div></div>`;
const bar = t => `<div class="bar"><div class="login">Log in</div><div>${t}</div><div class="sp"></div>${min}<span style="width:4px"></span>${x}</div>`;
const it = (l, t, u, on) => `<div class="it ${on ? 'on' : ''}"><span class="tile">${l}</span><span>${t}</span><span class="dim">${u}</span></div>`;
const list = it('Y', 'YouTube', 'youtube.com', 1) + it('Y', 'Your repositories', 'github.com') + it('G', 'you', 'Search Google');
const typed = 'you<span class="cur"></span>', filled = 'you<span class="sel">tube.com</span>';
const win = (extra, inner, pill = `<div class="pill">${lock}recipes.example.com</div>`, t = tab('M', 'Miso ramen', 1)) =>
  `<div class="win"><div class="row"><div class="login" style="height:26px;font-size:12px">Log in</div>${t}<span class="dim" style="padding:0 8px">${plus}</span><div class="sp"></div>${pill}${extra}<div class="ctl">${min}${max}${x}</div></div>${inner}</div>`;
const page = `<div class="page"><h2>Miso ramen at home</h2>${[92, 84, 88, 60].map(w => `<div class="ln" style="width:${w}%"></div>`).join('')}</div>`;
const form = (f, after = '') => `<div class="page" style="position:relative"><div class="in" style="${f ? 'color:#1c1917' : ''}">${f ? 'sam@example.com' : 'Email'}</div><div class="in" style="${f ? 'color:#1c1917' : ''}">${f ? '••••••••••' : 'Password'}</div>${after}</div>`;
const shop = `<div class="pill">${lock}shop.example.com</div>`, shopTab = tab('S', 'Log in to Shop', 1);

const sheets = {
  'suggestions-variants': ['Suggestions while typing "you"', [
    ['1. List in place of the tabs', 'While you type, the tabs step aside for the list. The block stays small and shows one thing at a time.', `<div class="block">${bar(filled)}<div class="list">${list}</div></div>`],
    ['2. List under the tabs', 'Tabs stay where they are and the block grows downward. Nothing hides, but it gets taller and busier.', `<div class="block">${bar(filled)}${strip}<div class="list">${list}</div></div>`],
    ['3. No list, just finish the word', 'Aero fills in the best match and Enter opens it. The quietest, but you only ever see one guess.', `<div class="block">${bar(filled)}${strip}</div>`],
  ]],
  'downloads-variants': ['Downloads', [
    ['1. Small ring', 'A ring fills up next to the address while a file downloads. Click it to open the folder.', win(`<span style="margin-left:8px;display:flex">${ring}</span>`, page)],
    ['2. Name and percent', 'Tells you which file and how far. Takes more room in the row, so tabs get narrower.', win('<span class="dim" style="margin-left:8px">ramen-recipe.pdf <span style="color:#F4F4F5">72%</span></span>', page)],
    ['3. Bar at the bottom', 'A strip under the page with the file and an Open button. Easy to spot, but covers part of the page area.', win('', page + `<div class="row" style="position:absolute;left:0;right:0;bottom:0">${svg(22, down, 1.5)}ramen-recipe.pdf <span class="dim">72%</span><div class="sp"></div><span style="margin-right:18px">Open folder</span>${x}</div>`)],
  ]],
  'passwords-variants': ['Logging in with a saved password', [
    ['1. Key in the row', 'A key appears next to the address when Aero knows this site. Click it and the page is filled in.', win(`<span style="margin-left:8px;display:flex">${key}</span>`, form(0), shop, shopTab)],
    ['2. Name under the box', 'Click the email box and your saved login shows right below it, like in Firefox.', win('', form(0, `<div style="position:absolute;left:46px;top:68px;width:330px;border-radius:9px;background:#1A1B1F;color:#F4F4F5;box-shadow:0 6px 18px rgba(0,0,0,.3);padding:5px"><div class="it on">${key}<span>sam@example.com</span><span></span></div></div>`), shop, shopTab)],
    ['3. The address asks', 'On a login page the address turns into a button with your name on it. Hard to miss, but hides the site name.', win('', form(0), '<div class="pill" style="background:#F4F4F5;color:#141518;font-weight:500">Log in as sam@example.com</div>', shopTab)],
  ]],
};
(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const p = await browser.newPage({ viewport: { width: 1500, height: 400 } });
  for (const [file, [title, vs]] of Object.entries(sheets)) {
    await p.setContent(`<!DOCTYPE html><style>${css}</style><h1>${title}</h1>` + vs.map(([n, d, h]) => `<div class="v"><div class="say"><b>${n}</b><p>${d}</p></div>${h}</div>`).join(''));
    await p.evaluate(() => document.fonts.ready);
    await p.screenshot({ path: path.join(__dirname, `${file}.png`), fullPage: true });
  }
  await browser.close();
  console.log('ok');
})();
