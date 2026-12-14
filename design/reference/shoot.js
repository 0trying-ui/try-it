// Pictures of the reference browsers' own windows (not their sites around them).
// Search is Mac-only, so its pictures come from the app images on its site and GitHub.
// Usage (from design/): node reference/shoot.js
const path = require('path');
const { chromium } = require('playwright');
const out = (f) => path.join(__dirname, f);

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const p = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
  await p.goto('https://searchbrowser.app/', { waitUntil: 'load', timeout: 60000 });
  await p.waitForTimeout(2000);
  // Every big picture on the page that shows the app window.
  const imgs = await p.locator('img, picture, video').all();
  let n = 0;
  for (const img of imgs) {
    const box = await img.boundingBox().catch(() => null);
    if (!box || box.width < 500 || box.height < 300) continue;
    await img.scrollIntoViewIfNeeded().catch(() => {});
    await p.waitForTimeout(800);
    await img.screenshot({ path: out(`search-app-${++n}.png`) }).catch(() => n--);
    console.log(n, await img.getAttribute('alt').catch(() => ''));
  }
  await browser.close();
})();
