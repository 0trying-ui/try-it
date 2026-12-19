// Variants for the Settings window, fixing what was off in ChatGPT's version.
// Usage (from design/): node components/settings-variants.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const FONTS = path.join(__dirname, '../../crates/aero-app/assets/fonts');
const face = (f, w) => `@font-face{font-family:Inter;font-weight:${w};src:url(data:font/otf;base64,${fs.readFileSync(path.join(FONTS, f)).toString('base64')})}`;
const now = 'data:image/png;base64,' + fs.readFileSync(path.join(__dirname, 'chatgpt-designs.png')).toString('base64');
const css = face('Inter-Regular.otf', 400) + face('Inter-Medium.otf', 500) + face('Inter-SemiBold.otf', 600) + `
*{box-sizing:border-box;margin:0}
body{font-family:Inter,sans-serif;width:1790px;background:#4a525e;padding:44px 50px 50px;color:#F4F4F5}
h1{font:600 26px Inter;color:#fff;margin-bottom:8px}
.lead{color:#e2e5ea;font-size:16px;margin-bottom:34px}
.cols{display:grid;grid-template-columns:repeat(4,auto);gap:34px;align-items:start;justify-content:start}
.say{color:#fff;margin-bottom:14px;width:330px}
.say b{display:block;font:600 19px Inter;margin-bottom:6px}
.say p{font-size:14.5px;line-height:1.45;color:#e2e5ea}
.now{width:426px;height:494px;border-radius:4px;background:url(${now}) -500px -150px no-repeat;background-size:auto;box-shadow:0 12px 34px rgba(0,0,0,.35);position:relative}
.bad{position:absolute;border:2px solid #ff5a5a;border-radius:8px}
.tag{position:absolute;background:#ff5a5a;color:#fff;font:600 11px Inter;padding:2px 6px;border-radius:5px}
.set{border-radius:16px;background:#141518;border:1px solid #2C2D33;box-shadow:0 12px 34px rgba(0,0,0,.35);overflow:hidden;font-size:13.5px}
.head{display:flex;align-items:center;height:48px;padding:0 16px 0 18px;font:600 15px Inter}
.x{margin-left:auto;color:#8B8B94;font:400 18px Inter}
.tabs{display:flex;gap:4px;padding:0 12px 10px;border-bottom:1px solid #2C2D33}
.t{padding:6px 11px;border-radius:8px;color:#8B8B94}.t.on{background:#26272C;color:#F4F4F5}
.body{padding:14px 18px 18px}
.h{font:600 12px Inter;color:#8B8B94;margin:14px 0 8px}.h:first-child{margin-top:0}
.seg{display:inline-flex;background:#1F2025;border-radius:9px;padding:3px;gap:2px}
.seg span{padding:5px 11px;border-radius:7px;color:#8B8B94}.seg .on{background:#3A3B40;color:#fff}
.line{display:flex;align-items:center;gap:10px;min-height:32px}
.sw{margin-left:auto;width:30px;height:18px;border-radius:9px;background:#3A3B40;position:relative;flex:none}
.sw:after{content:'';position:absolute;top:3px;left:3px;width:12px;height:12px;border-radius:6px;background:#8B8B94}
.sw.on{background:#F4F4F5}.sw.on:after{left:15px;background:#141518}
.note{color:#8B8B94;font-size:12.5px;line-height:1.4;margin-top:2px}
.slider{display:flex;align-items:center;gap:12px;margin-top:4px}
.track{flex:1;height:4px;border-radius:2px;background:#3A3B40;position:relative}
.track i{position:absolute;left:0;top:0;bottom:0;width:30%;background:#C8C8CC;border-radius:2px}
.track b{position:absolute;left:30%;top:-6px;width:16px;height:16px;margin-left:-8px;border-radius:8px;background:#F4F4F5}
.val{color:#C8C8CC;font-size:12.5px;width:48px;text-align:right}
.btn{display:inline-block;background:#26272C;border-radius:8px;padding:6px 12px;margin-top:6px}
.side{display:flex}.nav{width:128px;padding:4px 8px 12px;border-right:1px solid #2C2D33;flex:none}
.nav .t{display:block;margin-bottom:2px}
.sep{height:1px;background:#2C2D33;margin:14px -18px}
`;

const sw = (on) => `<span class="sw${on ? ' on' : ''}"></span>`;
const browsing = `
  <div class=h>Search engine</div>
  <div class=seg><span class=on>Google</span><span>DuckDuckGo</span><span>Bing</span></div>
  <div class=h>Tabs</div>
  <div class=line>Open last time's tabs${sw(true)}</div>
  <div class=h>Claude panel width</div>
  <div class=slider><div class=track><i></i><b></b></div><span class=val>400 px</span></div>
  <div class=h>Memory</div>
  <div class=line>Use less memory${sw(false)}</div>
  <div class=note>Hidden tabs let go sooner. From the next start.</div>`;
const privacy = `
  <div class=line>Block ads and trackers${sw(true)}</div>
  <div class=line>Offer to save passwords${sw(true)}</div>
  <div class=line>Remember pages for history${sw(true)}</div>
  <span class=btn>Clear history…</span>`;
const appearance = `
  <div class=h>Theme</div>
  <div class=seg><span class=on>System</span><span>Light</span><span>Dark</span></div>
  <div class=line style="margin-top:8px">Row takes the page's colour${sw(true)}</div>
  <div class=line>Smooth window motion${sw(true)}</div>
  <div class=h>Background picture</div>
  <span class=btn>Choose…</span>`;

const head = `<div class=head>Settings<span class=x>×</span></div>`;
const tabs = (on) => `<div class=tabs>${['Appearance', 'Browsing', 'Privacy'].map((t) => `<span class="t${t === on ? ' on' : ''}">${t}</span>`).join('')}</div>`;

const nowBox = `<div class=now>
  <div class=bad style="left:372px;top:276px;width:54px;height:42px"></div><div class=tag style="left:362px;top:322px">cut off</div>
  <div class=bad style="left:16px;top:396px;width:410px;height:42px"></div><div class=tag style="left:340px;top:442px">cut off</div>
  <div class=bad style="left:-2px;top:-2px;width:26px;height:26px;border-radius:3px"></div><div class=tag style="left:28px;top:4px">square corners</div>
  <div class=bad style="left:16px;top:270px;width:70px;height:30px"></div><div class=tag style="left:20px;top:304px">no label here</div>
</div>`;

const a = `<div class=set style="width:340px">${head}${tabs('Browsing')}<div class=body>${browsing}</div></div>`;
const b = `<div class=set style="width:440px">${head}<div class=side><div class=nav>${['Appearance', 'Browsing', 'Privacy'].map((t) => `<span class="t${t === 'Browsing' ? ' on' : ''}">${t}</span>`).join('')}</div><div class=body style="flex:1">${browsing}</div></div></div>`;
const c = `<div class=set style="width:340px">${head}<div class=body style="padding-top:4px">${appearance}<div class=sep></div>${browsing}<div class=sep></div><div class=h>Privacy</div>${privacy}</div></div>`;

const col = (n, d, h) => `<div><div class=say><b>${n}</b><p>${d}</p></div>${h}</div>`;
(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const p = await browser.newPage({ deviceScaleFactor: 1 });
  await p.setContent(`<!DOCTYPE html><style>${css}</style><h1>Settings window: variants</h1>
    <p class=lead>All keep ChatGPT's three groups, with rounded corners, nothing cut off, labels above their controls, one kind of switch, and a plain ×.</p>
    <div class=cols>
    ${col('Now (ChatGPT)', 'The Browsing page as it is today. Red marks the problems.', nowBox)}
    ${col('A. Same, tidied', 'Tabs on top as now. The window is only as tall as its page.', a)}
    ${col('B. List on the left', 'Pages listed on the left, like Windows Settings. Wider, shorter.', b)}
    ${col('C. One page', 'No tabs: everything on one short list, like Search. Scrolls if the screen is small.', c)}
    </div>`);
  await p.screenshot({ path: path.join(__dirname, 'settings-variants.png'), fullPage: true });
  await browser.close();
})();
