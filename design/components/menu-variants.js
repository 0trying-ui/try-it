// Variants for the right-click menu and the ChatGPT / Claude panel button.
// Usage (from design/): node components/menu-variants.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;
const claude = 'data:image/png;base64,' + fs.readFileSync(path.join(__dirname, 'icons/claude.png')).toString('base64');
// ChatGPT's mark (Wikimedia "ChatGPT_logo.svg", its green tile left out).
const knot = (s, c = '#fff') => `<svg width=${s} height=${s} viewBox="250 250 1906 1906"><path id=k d="M1107.3 299.1c-197.999 0-373.9 127.3-435.2 315.3L650 743.5v427.9c0 21.4 11 40.4 29.4 51.4l344.5 198.515V833.3h.1v-27.9L1372.7 604c33.715-19.52 70.44-32.857 108.47-39.828L1447.6 450.3C1361 353.5 1237.1 298.5 1107.3 299.1zm0 117.5-.6.6c79.699 0 156.3 27.5 217.6 78.4-2.5 1.2-7.4 4.3-11 6.1L952.8 709.3c-18.4 10.4-29.4 30-29.4 51.4V1248l-155.1-89.4V755.8c-.1-187.099 151.601-338.9 339-339.2z" fill="${c}"/>${[60,120,180,240,300].map(a=>`<use href="#k" transform="rotate(${a} 1203 1203)"/>`).join('')}</svg>`;
const cl = (s) => `<img src="${claude}" width=${s} height=${s} style="border-radius:${s/4}px">`;

const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif;width:1700px;background:#4a525e;padding:40px 50px 50px;color:#F4F4F5}
h1{font:600 26px Inter;color:#fff;margin-bottom:6px}
h2{font:600 22px Inter;color:#fff;margin:46px 0 6px}
.lead{color:#e2e5ea;font-size:16px;margin-bottom:26px}
.cols{display:flex;gap:40px;align-items:flex-start}
.say{color:#fff;margin-bottom:12px;width:330px}
.say b{display:block;font:600 19px Inter;margin-bottom:6px}
.say p{font-size:14.5px;line-height:1.45;color:#e2e5ea}
.row{width:360px;height:40px;background:#1B1C20;border-radius:10px 10px 0 0;display:flex;align-items:center;gap:6px;padding:0 10px;position:relative}
.pill{flex:1;height:28px;border-radius:9px;background:#26272C;color:#C8C8CC;font-size:13px;display:flex;align-items:center;justify-content:center}
.ic{width:28px;height:28px;border-radius:8px;display:flex;align-items:center;justify-content:center;color:#8B8B94}
.ic.on{background:#2E2F35}
.menu{width:250px;background:#1F2025;border:1px solid #2C2D33;border-radius:12px;padding:5px;box-shadow:0 12px 34px rgba(0,0,0,.45);font-size:13.5px;margin:6px 0 0 70px}
.it{display:flex;align-items:center;height:30px;padding:0 10px;border-radius:7px;color:#E4E4E7;gap:10px}
.it.hl{background:#2E2F35}
.k{margin-left:auto;color:#76767E;font-size:12px}
.sep{height:1px;background:#2C2D33;margin:5px 6px}
.zoom{display:flex;align-items:center;height:34px;padding:0 6px 0 10px;gap:6px}
.zb{width:28px;height:24px;border-radius:7px;background:#2A2B30;display:flex;align-items:center;justify-content:center;color:#E4E4E7}
.zv{width:46px;text-align:center;color:#C8C8CC;font-size:12.5px}
.g{width:16px;height:16px;flex:none;color:#8B8B94;display:flex;align-items:center;justify-content:center;font-size:13px}
.seg{display:inline-flex;background:#1F2025;border-radius:9px;padding:3px;gap:2px;font-size:13.5px}
.seg span{padding:5px 11px;border-radius:7px;color:#8B8B94;display:flex;align-items:center;gap:7px}.seg .on{background:#3A3B40;color:#fff}
.card{background:#141518;border:1px solid #2C2D33;border-radius:16px;padding:16px 18px;width:330px;box-shadow:0 12px 34px rgba(0,0,0,.35)}
.h{font:600 12px Inter;color:#8B8B94;margin-bottom:8px}
`;
const row = (btn) => `<div class=row><span class=ic>‹</span><div class=pill>🔒&nbsp; en.wikipedia.org</div>${btn}<span class=ic>⚿</span><span class=ic>⚙</span></div>`;
const zoomRow = `<div class=zoom><span style="color:#E4E4E7">Zoom</span><span style="margin-left:auto" class=zb>−</span><span class=zv>100%</span><span class=zb>+</span></div>`;
const menuA = `<div class=menu>
 <div class="it hl">Copy address</div><div class=it>Paste and go</div><div class=sep></div>
 <div class=it>Bookmark this page<span class=k>Ctrl+D</span></div><div class=it>Visited sites<span class=k>Ctrl+H</span></div><div class=sep></div>
 ${zoomRow}<div class=sep></div>
 <div class=it>Mute tab</div><div class=it>Print…<span class=k>Ctrl+P</span></div><div class=it>Full screen<span class=k>F11</span></div><div class=sep></div>
 <div class=it>New private window<span class=k>Ctrl+Shift+N</span></div></div>`;
const menuB = `<div class=menu>
 <div class="it hl">Copy address</div><div class=it>Paste and go</div><div class=sep></div>
 <div class=it>Bookmark this page<span class=k>Ctrl+D</span></div><div class=it>Mute tab</div><div class=it>Print…<span class=k>Ctrl+P</span></div><div class=sep></div>
 <div class=it>New private window<span class=k>Ctrl+Shift+N</span></div></div>`;
const g = (s) => `<span class=g>${s}</span>`;
const menuC = `<div class=menu style="width:290px">
 <div class="it hl">${g('⧉')}Copy address</div><div class=it>${g('↵')}Paste and go</div><div class=sep></div>
 <div class=it>${g('☆')}Bookmark this page<span class=k>Ctrl+D</span></div><div class=it>${g('◷')}Visited sites<span class=k>Ctrl+H</span></div><div class=sep></div>
 ${zoomRow}<div class=sep></div>
 <div class=it>${g('🔈︎')}Mute tab</div><div class=it>${g('⎙')}Print…<span class=k>Ctrl+P</span></div><div class=it>${g('⤢')}Full screen<span class=k>F11</span></div><div class=sep></div>
 <div class=it>${g('◐')}New private window<span class=k>Ctrl+Shift+N</span></div></div>`;
const col = (title, text, body) => `<div><div class=say><b>${title}</b><p>${text}</p></div>${body}</div>`;

const btnGpt = `<span class="ic on">${knot(16)}</span>`;
const btnClaude = `<span class="ic on">${cl(18)}</span>`;
const chooser1 = `${row(btnGpt)}<div class=card style="margin-top:16px"><div class=h>Side panel</div><div class=seg><span class=on>${knot(14)} ChatGPT</span><span>${cl(14)} Claude</span></div></div>`;
const chooser2 = `${row(btnGpt)}<div class=menu style="margin-left:150px;width:200px"><div class="it hl">${knot(15)} ChatGPT<span class=k>✓</span></div><div class=it>${cl(15)} Claude</div></div>`;
const chooser3 = `<div class=row><span class=ic>‹</span><div class=pill>🔒&nbsp; en.wikipedia.org</div><span class="ic on">${knot(16)}</span><span class=ic>${cl(18)}</span><span class=ic>⚙</span></div>`;

const html = `<style>${css}</style>
<h1>Right-click menu</h1><div class=lead>Aero's own dark menu instead of the white Windows one. Gone: Select all, the three panel items (drag the panel's edge instead), Downloads, Site permissions.</div>
<div class=cols>
${col('A. Short, with zoom', '11 items in groups. Zoom is one row with − and +.', row(btnGpt) + menuA)}
${col('B. Shortest', '6 items. Zoom stays on Ctrl + / Ctrl −, and the badge in the address.', row(btnGpt) + menuB)}
${col('C. Like A, with icons', 'A thin grey icon before each item, so it reads faster.', row(btnGpt) + menuC)}
</div>
<h2>ChatGPT or Claude in the side panel</h2><div class=lead>The button shows the real logo of the one you use.</div>
<div class=cols>
${col('1. Choose in Settings', 'One button. Pick ChatGPT or Claude once, under Browsing.', chooser1)}
${col('2. Right-click the button', 'One button. Right-click it to switch.', chooser2)}
${col('3. Two buttons', 'Both always in the row. Each opens its own panel.', chooser3)}
</div>`;

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage({ viewport: { width: 1700, height: 900 }, deviceScaleFactor: 1 });
  await page.setContent(html);
  await page.screenshot({ path: path.join(__dirname, 'menu-variants.png'), fullPage: true });
  await browser.close();
})();
