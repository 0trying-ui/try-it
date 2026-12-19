// From the repository root, run node design/components/greeting-variants.js
// Static design study. Uses the local font files and a temporary Chrome profile.
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');

const faces = ['Regular','Medium','SemiBold'].map((name,i) => {
  const file = path.resolve(__dirname, '../../crates/aero-app/assets/fonts', 'Inter-'+name+'.otf');
  return `@font-face{font-family:Inter;font-weight:${400+i*100};src:url(data:font/otf;base64,${fs.readFileSync(file).toString('base64')})}`;
}).join('');
const icons = {
  search:'<circle cx="10" cy="10" r="6.5"/><path d="m15 15 6 6"/>',
  close:'<path d="M5 5l14 14M5 19 19 5"/>',
  minus:'<path d="M4 12h16"/>', plus:'<path d="M4 12h16M12 4v16"/>',
  arrow:'<path d="M5 12h14m-6-6 6 6-6 6"/>',
  file:'<path d="M4 4h6l2 3h8v13H4z"/>',
  check:'<path d="m5 12 4 4L19 6"/>',
  settings:'<path d="M3 7h8m5 0h5M3 17h4m5 0h9"/><circle cx="13.5" cy="7" r="2.5"/><circle cx="9.5" cy="17" r="2.5"/>'
};
const icon = (name,n=18) => `<svg width="${n}" height="${n}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">${icons[name]}</svg>`;
const css = faces + `
*{box-sizing:border-box;margin:0}body{background:#333335;color:#fafafa;font:14px Inter,sans-serif;padding:48px 58px 28px;width:1190px}
header,section,.line,.field,.tabs,.ends,.group,.tab,.action,.meta{display:flex;align-items:center}
header,.ends,.meta{justify-content:space-between}
header{padding-bottom:31px}h1{font-size:34px;letter-spacing:-1.2px;font-weight:600}
.meta{font-weight:500;color:#c2c2c5;letter-spacing:1.6px;font-size:12px}
section{border-top:1px solid #515153;padding:40px 0;justify-content:space-between}
aside{width:302px;align-self:flex-start;padding-top:9px}aside .meta{justify-content:flex-start;gap:14px}
.letter{width:29px;height:29px;border:1px solid #79797c;border-radius:50%;display:grid;place-items:center;letter-spacing:0;color:white;font-size:14px}
h2{font-size:24px;font-weight:600;letter-spacing:-.7px;margin:17px 0 10px}
p{color:#cacacd;font-size:15px;line-height:1.56;max-width:293px}
article{width:686px;background:#141416;border:1px solid #454547;border-radius:16px;overflow:hidden;box-shadow:0 12px 23px #0004,0 2px 6px #0002}
.field{padding:0 19px;height:59px;background:#1d1d20;gap:15px;color:#acacb3;font-size:16px}
.field span{flex:1}.field .line{gap:21px;color:#c4c4ca}
.tabs{height:50px;padding:0 9px;gap:16px;border-block:1px solid #2c2c30;color:#aeaeaf}
.tab{background:#29292d;border-radius:10px;width:185px;padding:0 12px;height:35px;color:#f6f6f6;gap:9px;font-size:13px}
.tab svg{margin-left:auto;color:#aaa}.tile{background:#48484e;border-radius:4px;font-size:10px;padding:2px 5px;font-weight:600}
.foot{background:#19191c;padding:15px 19px;gap:19px}.foot b{font-weight:500}.foot span{color:#bdbdc3;margin-left:auto}
.line{gap:9px}.body{padding:22px 25px 20px}
h3{font-size:19px;font-weight:600;letter-spacing:-.4px}.muted{font-size:13px;color:#acacb3;line-height:1.5}
.row{padding:15px 0;border-bottom:1px solid #2b2b2e}
.row .muted{margin-top:4px}.group{gap:2px;background:#232326;border-radius:10px;padding:3px;color:#bfbfc4}
.group span{padding:8px 14px;font-size:13px}.selected{background:#414145;color:#fff;border-radius:8px}
.toggle{width:35px;height:19px;background:#55555a;border-radius:15px;padding:3px}
.toggle:after{content:'';display:block;width:13px;height:13px;border-radius:50%;background:#ddd}
.on{background:#fafafa}.on:after{background:#1b1b1e;margin-left:16px}
.actions{padding-top:18px;color:#c2c2c8}.action{padding:10px 17px;background:#f5f5f5;color:#151515;border-radius:20px;font-weight:600;gap:9px;font-size:13px}
.import{margin:18px 0 0;padding:16px;border:1px solid #414145;border-radius:12px;background:#1c1c1f;gap:14px}
.import .muted{margin-top:5px}.import strong{font-weight:500}.import .action{margin-left:auto;background:#333337;color:white}
`;
const section = (letter,count,title,copy,body) => `<section><aside><div class="meta"><span class="letter">${letter}</span>${count}</div><h2>${title}</h2><p>${copy}</p></aside><article>${body}</article></section>`;
const field = `<div class="field">${icon('search',21)}<span>Search Google or type a URL</span><div class="line">${icon('settings',20)}${icon('minus')}${icon('close')}</div></div>`;
const tabs = `<div class="tabs"><div class="tab"><div class="tile">N</div>New Tab${icon('close',15)}</div>${icon('plus')}</div>`;
const a = field + tabs + `<div class="line foot"><b>Welcome to Aero</b><span>Skip</span><div class="line">Set up Aero ${icon('arrow',16)}</div></div>`;
const b = `<div class="body"><div class="ends"><h3>Make Aero yours</h3><span class="muted">Skip</span></div>
<div class="ends row">Search engine<div class="group"><span class="selected">Google</span><span>DuckDuckGo</span><span>Bing</span></div></div>
<div class="ends row">Block ads and trackers<div class="toggle on"></div></div>
<div class="ends row"><div>Use less memory<div class="muted">Background tabs may reload sooner. Applies after restart.</div></div><div class="toggle"></div></div>
<div class="ends actions"><span class="muted">You can change these in Settings.</span><div class="action">Start browsing ${icon('arrow',16)}</div></div></div>`;
const c = `<div class="body"><div class="ends"><h3>Bring your bookmarks</h3><span class="muted">Skip</span></div>
<div style="margin-top:8px" class="muted">Use a bookmarks file exported from Chrome, Edge or Firefox.</div>
<div class="line import">${icon('file',24)}<div><strong>Bookmarks file</strong><div class="muted">HTML format</div></div><div class="action">Choose file…</div></div>
<div class="ends actions"><span class="muted">Review the list before anything is saved.</span><div class="line">Start fresh ${icon('arrow',16)}</div></div></div>`;
(async () => {
  const browser = await chromium.launch({channel:'chrome',headless:true});
  try {
    const page = await browser.newPage({viewport:{width:1190,height:800},deviceScaleFactor:1});
    await page.setContent(`<!doctype html><html lang="en"><meta charset="utf-8"><style>${css}</style>
    <header><h1>Aero on first open</h1><div class="meta">THREE WELCOME DESIGNS</div></header>
    ${section('A','NO REQUIRED STEPS','Search right away','Type to dismiss the welcome row. Choose Set up Aero to see the choices in B.',a)}
    ${section('B','ONE SCREEN','Choose the basics','Keep the current defaults or change three things. Skip opens the usual search block.',b)}
    ${section('C','TWO SCREENS','Move from another browser','Pick a file, then review the bookmarks. Skip either screen to leave everything as it was.',c)}</html>`);
    await page.evaluate(async () => {
      await document.fonts.ready;
      if (!document.fonts.check('16px Inter') || [...document.querySelectorAll('article, .ends, .field')].some(el=>el.scrollWidth>el.clientWidth+1)) throw Error('Check font or layout');
    });
    await page.screenshot({path:path.join(__dirname,'greeting-variants.png'),fullPage:true});
  } finally { await browser.close(); }
})().catch(error => {console.error(error);process.exitCode=1;});
