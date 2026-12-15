// Aero's app icon, "Floating A" (picked by the person from logo-variants.png): a white A on
// a dark tile, its crossbar floated off as a dot. White and black only, like the rest of Aero.
// Writes crates/aero-app/assets/aero.ico (16–256 px, for the exe and the Start menu) and
// aero-64.rgba (raw pixels, for the window icon), plus a preview PNG.
// Usage (from design/): node components/app-icon.js
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const ASSETS = path.join(__dirname, '../../crates/aero-app/assets');
const SIZES = [16, 20, 24, 32, 40, 48, 64, 256];

(async () => {
  const browser = await chromium.launch({ channel: 'chrome' });
  const page = await browser.newPage();
  const out = await page.evaluate((sizes) => {
    // Drawn on a 256 grid; the tile spans 8–248, or the whole square at small sizes.
    const draw = (n) => {
      const c = document.createElement('canvas');
      c.width = c.height = n;
      const g = c.getContext('2d');
      const small = n <= 24;
      const k = small ? n / 240 : n / 256;
      g.setTransform(k, 0, 0, k, small ? -8 * k : 0, small ? -8 * k : 0);
      g.beginPath();
      g.roundRect(8, 8, 240, 240, 56);
      g.fillStyle = '#1A1B1F';
      g.fill();
      if (n >= 32) {
        g.lineWidth = 4;
        g.strokeStyle = '#2C2D33';
        g.stroke();
      }
      g.strokeStyle = g.fillStyle = '#F4F4F5';
      g.lineWidth = Math.max(26, 2.2 / k); // at least ~2 px so the A holds at 16 px
      g.lineCap = g.lineJoin = 'round';
      g.beginPath();
      g.moveTo(70, 200); g.lineTo(128, 62); g.lineTo(186, 200);
      g.stroke();
      g.beginPath();
      g.arc(128, 158, Math.max(17, 1.3 / k), 0, Math.PI * 2);
      g.fill();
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
