// Helium's window pictures, from the images on its own site (no download of the browser).
// Usage (from design/): node reference/shoot-helium.js
const path = require('path');
const { chromium } = require('playwright');
const base = 'https://helium.computer/landing/';
const layouts = ['dynamic-one', 'dynamic-tabs', 'compact', 'vertical', 'classic', 'frameless'];
(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const p = await browser.newPage({ viewport: { width: 1436, height: 808 } });
  await p.goto('https://helium.computer/', { waitUntil: 'load', timeout: 60000 });
  const shot = async (html, file) => {
    await p.setContent(`<body style="margin:0;background:#111">${html}</body>`);
    await p.waitForFunction(() => [...document.images].every((i) => i.complete && i.naturalWidth));
    await p.screenshot({ path: path.join(__dirname, file) });
  };
  const img = (src, extra = '') => `<img src="${base}${src}" style="position:absolute;left:0;top:0;width:1436px;height:808px;${extra}">`;
  // Each layout is drawn over the shared background picture.
  for (const name of layouts) await shot(img('interface/bg.avif') + img(`interface/${name}.avif`), `helium-layout-${name}.png`);
  await shot(img('productivity.avif'), 'helium-split-view-groups.png');
  await shot(img('performance.avif'), 'helium-sleeping-tabs.png');
  await shot(img('adblock-demo.avif'), 'helium-adblock.png');
  await browser.close();
  console.log('ok');
})();
