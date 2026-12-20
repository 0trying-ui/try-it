// Apple-style redo of the Settings window: three variants (20 Dec 2026).
// Usage (from design/): node components/settings-apple-variants.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;
const ic = {
  sun: '<circle cx="8" cy="8" r="3"/><path d="M8 1.5v1.5M8 13v1.5M1.5 8H3M13 8h1.5M3.4 3.4l1 1M11.6 11.6l1 1M3.4 12.6l1-1M11.6 4.4l1-1"/>',
  globe: '<circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2 2 2 10 0 12M8 2c-2 2-2 10 0 12"/>',
  shield: '<path d="M8 1.8 13 3.5v4c0 3.2-2.2 5.4-5 6.7C5.2 12.9 3 10.7 3 7.5v-4z"/>',
  x: '<path d="m4 4 8 8M12 4l-8 8"/>',
  chev: '<path d="m6 4 4 4-4 4"/>',
};
const I = (n, s = 16, c = 'currentColor') => `<svg width=${s} height=${s} viewBox="0 0 16 16" fill="none" stroke="${c}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${ic[n]}</svg>`;

const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif;width:1820px;background:linear-gradient(135deg,#3d5a78,#2a3446 55%,#3b2f3f);padding:40px 50px 50px;color:#F4F4F5}
h1{font:600 26px Inter;letter-spacing:-.01em;margin-bottom:6px}
.lead{color:#e2e5ea;font-size:16px;margin-bottom:30px;max-width:1300px;line-height:1.45}
.cols{display:flex;gap:34px;align-items:flex-start}
.col{width:410px}
.say b{display:block;font:600 20px Inter;letter-spacing:-.01em;margin-bottom:6px}
.say p{font-size:14px;line-height:1.45;color:#e2e5ea;margin-bottom:16px;min-height:62px}
.glass{background:rgba(28,29,33,.72);backdrop-filter:blur(30px) saturate(150%);border:1px solid rgba(255,255,255,.09);box-shadow:0 20px 50px rgba(0,0,0,.45);border-radius:16px}
.solid{background:#141518;border:1px solid #2C2D33;border-radius:16px;box-shadow:0 16px 40px rgba(0,0,0,.4)}
.head{display:flex;align-items:center;justify-content:space-between;padding:16px 18px 10px}
.head b{font:600 15px Inter}
.xb{color:#8B8B94;display:flex}
.seg{display:inline-flex;background:rgba(255,255,255,.06);border-radius:9px;padding:3px;gap:2px;font-size:13px}
.seg span{padding:5px 12px;border-radius:7px;color:#9a9aa2}.seg .on{background:rgba(255,255,255,.14);color:#fff;box-shadow:0 1px 2px rgba(0,0,0,.3)}
.cap{font:500 11.5px Inter;color:#8B8B94;letter-spacing:.01em;margin:16px 4px 6px}
.group{background:rgba(255,255,255,.05);border-radius:11px;overflow:hidden}
.r{display:flex;align-items:center;justify-content:space-between;min-height:40px;padding:0 12px;font-size:13px;color:#ECECEE}
.r+.r{border-top:1px solid rgba(255,255,255,.07)}
.r .v{color:#8B8B94;display:flex;align-items:center;gap:4px}
.sw{width:34px;height:20px;border-radius:10px;background:#fff;position:relative;flex:none}.sw:after{content:'';position:absolute;right:2px;top:2px;width:16px;height:16px;border-radius:8px;background:#141518}
.sw.off{background:rgba(255,255,255,.18)}.sw.off:after{left:2px;right:auto;background:#d8d8dc}
.note{font-size:11.5px;color:#8B8B94;margin:6px 4px 0;line-height:1.4}
.slider{flex:1;height:4px;border-radius:2px;background:rgba(255,255,255,.15);position:relative;margin:0 12px}
.slider i{position:absolute;left:0;top:0;bottom:0;width:30%;background:#fff;border-radius:2px}
.slider b{position:absolute;left:30%;top:50%;width:16px;height:16px;margin:-8px 0 0 -8px;border-radius:8px;background:#fff;box-shadow:0 1px 3px rgba(0,0,0,.4)}
.body{padding:0 14px 16px}
.side{width:150px;padding:6px 8px;border-right:1px solid rgba(255,255,255,.07)}
.si{display:flex;align-items:center;gap:9px;padding:7px 9px;border-radius:8px;font-size:13px;color:#C8C8CC}
.si.on{background:rgba(255,255,255,.12);color:#fff}
.dot{width:22px;height:22px;border-radius:6px;display:flex;align-items:center;justify-content:center;background:rgba(255,255,255,.1)}
.btn{display:inline-block;margin-top:8px;padding:6px 12px;border-radius:8px;background:rgba(255,255,255,.1);font-size:13px}
`;

const appearance = `
  <div class="cap">Theme</div><div class="seg"><span>System</span><span>Light</span><span class="on">Dark</span></div>
  <div class="cap">Look</div><div class="group">
    <div class="r">Row takes the page's colour<span class="sw"></span></div>
    <div class="r">Smooth window motion<span class="sw"></span></div>
    <div class="r">Background picture<span class="v">None ${I('chev', 12)}</span></div>
  </div>`;
const browsing = `
  <div class="cap">Search engine</div><div class="seg"><span class="on">Google</span><span>DuckDuckGo</span><span>Bing</span></div>
  <div class="cap">Tabs</div><div class="group">
    <div class="r">Open last time's tabs<span class="sw"></span></div>
    <div class="r">Side panel width<div class="slider"><i></i><b></b></div><span class="v">400 px</span></div>
  </div>
  <div class="cap">Memory</div><div class="group"><div class="r">Use less memory<span class="sw off"></span></div></div>
  <div class="note">Hidden tabs let go sooner. From the next start.</div>`;
const privacy = `
  <div class="cap">Privacy</div><div class="group">
    <div class="r">Block ads and trackers<span class="sw"></span></div>
    <div class="r">Offer to save passwords<span class="sw"></span></div>
    <div class="r">Remember pages for history<span class="sw"></span></div>
    <div class="r" style="color:#ff6b6b">Clear history…</div>
  </div>`;

const now = `<div class="solid" style="width:410px"><div class="head"><b>Settings</b><span class="xb">${I('x', 14)}</span></div>
  <div style="padding:0 18px 10px;border-bottom:1px solid #2C2D33" class="seg2"><div class="seg" style="background:none"><span>Appearance</span><span class="on" style="background:#2E2F35">Browsing</span><span>Privacy</span></div></div>
  <div class="body" style="padding:6px 18px 18px">${browsing.replace(/class="group"/g, 'style="padding:0"').replace(/\.05/g, '0')}</div></div>`;

const a = `<div class="glass" style="width:410px"><div class="head"><b>Settings</b><span class="xb">${I('x', 14)}</span></div>
  <div style="padding:0 14px"><div class="seg" style="display:flex"><span style="flex:1;text-align:center">Appearance</span><span class="on" style="flex:1;text-align:center">Browsing</span><span style="flex:1;text-align:center">Privacy</span></div></div>
  <div class="body">${browsing}</div></div>`;

const b = `<div class="glass" style="width:410px;display:flex;flex-direction:column"><div class="head"><b>Settings</b><span class="xb">${I('x', 14)}</span></div>
  <div style="display:flex"><div class="side">
    <div class="si"><span class="dot">${I('sun', 13)}</span>Appearance</div>
    <div class="si on"><span class="dot">${I('globe', 13)}</span>Browsing</div>
    <div class="si"><span class="dot">${I('shield', 13)}</span>Privacy</div>
  </div><div class="body" style="flex:1;padding:0 12px 16px">${browsing.replace('<span>DuckDuckGo</span><span>Bing</span>', '<span>Duck</span><span>Bing</span>')}</div></div></div>`;

const c = `<div class="glass" style="width:410px"><div class="head"><b>Settings</b><span class="xb">${I('x', 14)}</span></div>
  <div class="body" style="max-height:640px;overflow:hidden">${appearance}${browsing}${privacy}</div></div>`;

const col = (t, p, html) => `<div class="col"><div class="say"><b>${t}</b><p>${p}</p></div>${html}</div>`;
const html = `<style>${css}</style>
<h1>Settings, Apple-style: pick one</h1>
<p class="lead">All three use frosted glass like the new row, and group related choices into soft rounded cards with thin lines between rows (like iPhone and Mac settings). Same settings as today, nothing taken away.</p>
<div class="cols">
${col('Today', 'Design A as built: solid dark, tabs on top, items loose.', now)}
${col('A · Glass, tabs on top', 'Same three tabs as today, now one sliding pill. Choices sit in rounded cards. Closest to what you have.', a)}
${col('B · Glass, list on the left', 'Like the Mac\'s System Settings: the pages are a list with small icons on the left, choices on the right.', b)}
${col('C · Glass, one page', 'No tabs at all: Appearance, Browsing and Privacy one under another in cards; scroll for the rest.', c)}
</div>`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 1820, height: 900 }, deviceScaleFactor: 1 });
  await page.setContent(html);
  await page.screenshot({ path: path.join(__dirname, 'settings-apple-variants.png'), fullPage: true });
  await browser.close();
})();
