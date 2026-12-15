// Aero's app icon: a dark letter tile like the tabs' tiles, with the accent line along its
// foot (the loading line). Writes crates/aero-app/assets/aero.ico (16–256 px, for the exe and
// the Start menu) and aero-64.rgba (raw pixels, for the window icon), plus a preview PNG.
// Usage (from design/): node components/app-icon.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const ASSETS = path.join(__dirname, '../../crates/aero-app/assets');
const font = fs.readFileSync(path.join(ASSETS, 'fonts/Inter-SemiBold.otf')).toString('base64');
const SIZES = [16, 20, 24, 32, 40, 48, 64, 256];

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage();
  await page.setContent(`<style>@font-face{font-family:InterSB;src:url(data:font/otf;base64,${font})}</style><span style="font-family:InterSB">A</span>`);
  await page.evaluate(() => document.fonts.ready);
  const out = await page.evaluate((sizes) => {
    const draw = (n) => {
      const c = document.createElement('canvas');
      c.width = c.height = n;
      const g = c.getContext('2d');
      const s = n / 256;
      const r = 56 * s, m = n <= 24 ? 0 : 8 * s; // small sizes use the whole square
      const w = n - 2 * m;
      g.beginPath();
      g.roundRect(m, m, w, w, r);
      g.fillStyle = '#1A1B1F';
      g.fill();
      if (n >= 32) {
        g.lineWidth = Math.max(1, 4 * s);
        g.strokeStyle = '#2C2D33';
        g.stroke();
      }
      g.save();
      g.clip();
      g.fillStyle = '#E8743B';
      g.fillRect(m, m + w - Math.max(2, 22 * s), w, Math.max(2, 22 * s));
      g.restore();
      g.fillStyle = '#F4F4F5';
      g.font = `${Math.round(150 * s * (n <= 24 ? 1.12 : 1))}px InterSB`;
      g.textAlign = 'center';
      g.textBaseline = 'alphabetic';
      g.fillText('A', n / 2, n / 2 + 50 * s * (n <= 24 ? 1.05 : 1));
      return c;
    };
    const pngs = sizes.map((n) => draw(n).toDataURL('image/png').split(',')[1]);
    const c64 = draw(64);
    const rgba = Array.from(c64.getContext('2d').getImageData(0, 0, 64, 64).data);
    return { pngs, rgba };
  }, SIZES);
  await browser.close();

  // .ico with PNG-compressed images (supported since Windows Vista).
  const images = out.pngs.map((b) => Buffer.from(b, 'base64'));
  const header = Buffer.alloc(6 + 16 * images.length);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  let offset = header.length;
  images.forEach((img, i) => {
    const n = SIZES[i], e = 6 + 16 * i;
    header.writeUInt8(n >= 256 ? 0 : n, e);
    header.writeUInt8(n >= 256 ? 0 : n, e + 1);
    header.writeUInt16LE(1, e + 4);
    header.writeUInt16LE(32, e + 6);
    header.writeUInt32LE(img.length, e + 8);
    header.writeUInt32LE(offset, e + 12);
    offset += img.length;
  });
  fs.writeFileSync(path.join(ASSETS, 'aero.ico'), Buffer.concat([header, ...images]));
  fs.writeFileSync(path.join(ASSETS, 'aero-64.rgba'), Buffer.from(out.rgba));
  fs.writeFileSync(path.join(__dirname, 'app-icon.png'), images[SIZES.indexOf(256)]);
  console.log('icon written');
})();
