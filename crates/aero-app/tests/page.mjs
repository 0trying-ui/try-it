// Checks the script Aero adds to every page (logins, the microphone sign, hiding boxes), on sample pages
// in a real (headless) Edge or Chrome. Nothing to install: node crates/aero-app/tests/page.mjs
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, existsSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const script = readFileSync(new URL('../assets/page.js', import.meta.url), 'utf8');
const browser = [
  process.env['ProgramFiles(x86)'] + '\\Microsoft\\Edge\\Application\\msedge.exe',
  process.env.ProgramFiles + '\\Google\\Chrome\\Application\\chrome.exe',
  '/usr/bin/google-chrome',
].find(existsSync);
if (!browser) throw new Error('Needs Edge or Chrome');

const FORMS = {
  plain: '<form onsubmit="return false"><input id=q type=search><input id=u name=user><input id=p type=password><button id=go>Go</button></form>',
  email: '<form><input id=u type=email><button id=go type=button>Next</button></form>',
  loose: '<input id=u autocomplete=username><div><input id=p type=password><button id=eye type=button>o</button></div><button id=go>Go</button>',
  signup: '<form><input id=u name=email><input id=p type=password autocomplete=new-password></form>',
  search: '<form><input id=u name=q type=text></form>',
  locked: '<form><input id=u name=user value=me style="display:none"><input id=p type=password></form>',
  call: '<iframe id=frame src=blank></iframe>',
  blank: '',
  story: '<div id=text><p>One<p class="wide ad">Advert<p>Three</div>',
  other: '<div id=text><p>One<p class=wide>Real words<p>Three</div>',
  deep: '<div></div><div>'.repeat(40) + '<p id=item7>Deep',
};
const server = createServer((req, res) => {
  res.setHeader('content-type', 'text/html');
  res.end('<!doctype html><body>' + (FORMS[req.url.slice(1)] ?? ''));
}).listen(0, '127.0.0.1');
await new Promise(r => server.once('listening', r));
const origin = `http://127.0.0.1:${server.address().port}`;

const profile = mkdtempSync(join(tmpdir(), 'aero-logins-'));
const child = spawn(browser, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run',
  '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', 'about:blank'], { stdio: 'ignore' });
const wait = ms => new Promise(r => setTimeout(r, ms));
let failed = 0;
try {
  const portFile = join(profile, 'DevToolsActivePort');
  for (let i = 0; i < 100 && !(existsSync(portFile) && readFileSync(portFile, 'utf8').includes('\n')); i++) await wait(100);
  const port = readFileSync(portFile, 'utf8').split('\n')[0];
  const page = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find(t => t.type === 'page');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise(r => ws.onopen = r);
  let next = 0;
  const waiting = new Map();
  ws.onmessage = e => { const m = JSON.parse(e.data); waiting.get(m.id)?.(m.result); };
  const send = (method, params = {}) => new Promise(r => { waiting.set(++next, r); ws.send(JSON.stringify({ id: next, method, params })); });
  const run = async expression => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result.value;

  await send('Page.enable');
  // Aero's side of the bridge, played by the test: what the page posts, and sending it a login.
  const bridge = `window.sent = []; window.chrome ??= {}; chrome.webview = {
    postMessage: m => sent.push(m),
    addEventListener: (_, f) => { (window.heard ||= []).push(f); window.fill = (name, pass, from = location.origin) => window.heard.forEach(h => h({ data: { origin: from, fill: [name, pass] } })); } };`;
  // A drawing stands in for the screen, so the test never records the real one.
  const screen = `if (window.MediaDevices) MediaDevices.prototype.getDisplayMedia = async () => document.createElement('canvas').captureStream();`;
  await send('Page.addScriptToEvaluateOnNewDocument', { source: bridge + screen + script });

  const open = async name => {
    await send('Page.navigate', { url: `${origin}/${name}` });
    for (let i = 0; i < 50 && !(await run(`document.readyState === 'complete' && location.pathname === '/${name}'`)); i++) await wait(50);
  };
  const click = async id => {
    const [x, y] = await run(`(r => [r.x + r.width / 2, r.y + r.height / 2])(document.getElementById('${id}').getBoundingClientRect())`);
    for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
  };
  const type = async (id, text) => {
    await run(`document.getElementById('${id}').focus()`);
    await send('Input.insertText', { text });
  };
  const asked = () => run(`sent.filter(m => /^login:[01]/.test(m)).map(m => m[6])`); // 1: there is a password box
  const used = () => run(`sent.filter(m => m.startsWith('used:')).map(m => m.slice(5))`);
  const values = () => run(`['u', 'p'].map(i => document.getElementById(i)?.value ?? null)`);
  const check = (what, got, want) => {
    const ok = JSON.stringify(got) === JSON.stringify(want);
    failed += !ok;
    console.log(ok ? 'ok   ' : 'FAIL ', what, ok ? '' : `\n  got ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
  };

  await open('plain');
  await run(`document.getElementById('u').click()`);
  check('a click made by the page itself asks for nothing', await asked(), []);
  await click('u');
  check('a name box beside a password asks for logins', await asked(), ['1']);
  await run(`fill('ann', 'pw', 'https://evil.example')`);
  check('a login for another site is not filled in', await values(), ['', '']);
  await run(`fill('ann', 'pw')`);
  check('both boxes are filled from the name box', await values(), ['ann', 'pw']);
  check('and nothing else', await run(`document.getElementById('q').value`), '');
  await open('plain');
  await click('p');
  await run(`fill('ann', 'pw')`);
  check('both boxes are filled from the password box', await values(), ['ann', 'pw']);
  await click('go');
  check('logging in reports what was used', await used(), ['["ann","pw"]']);

  await open('email');
  await click('u');
  check('a name on a page of its own asks for logins', await asked(), ['0']);
  await run(`fill('ann', 'pw')`);
  check('and gets the name only', await values(), ['ann', null]);

  await open('loose');
  await type('u', 'bob');
  await type('p', 'secret');
  await click('eye');
  check('the eye beside the password is not logging in', await used(), []);
  await click('go');
  check('a login without a form is reported', await used(), ['["bob","secret"]']);

  await open('signup');
  await click('p');
  check('a box for a new password is left alone', await asked(), []);
  await open('search');
  await click('u');
  check('a search box is left alone', await asked(), []);
  await open('locked');
  await click('p');
  await run(`fill('ann', 'pw')`);
  check('a hidden box is not filled in', await values(), ['me', 'pw']);

  const media = (of = 'window') => run(`${of}.sent.filter(m => m.startsWith('media:')).map(m => +m.slice(6))`);
  await open('blank');
  await run(`(async () => {
    const own = await navigator.mediaDevices.getUserMedia({ audio: true, video: true });
    const copy = own.clone(), [mic] = own.getAudioTracks(), [cam] = own.getVideoTracks(), twin = mic.clone();
    mic.stop(); copy.getAudioTracks()[0].stop();
    window.shared = await navigator.mediaDevices.getDisplayMedia();
    twin.stop(); cam.stop(); copy.getVideoTracks()[0].stop();
  })()`);
  check('the sign follows every copy of the microphone, camera and screen', await media(), [3, 7, 6, 4]);
  await run(`dispatchEvent(new Event('aero-stop-media'))`);
  check('Stop sharing stops what is left', [await media(), await run(`shared.getTracks()[0].readyState`)], [[3, 7, 6, 4, 0], 'ended']);
  await open('blank');
  await run(`MediaDevices.prototype.getUserMedia.call(navigator.mediaDevices, { audio: true }).then(() => 0)`);
  check('asking for the microphone the long way round shows too', await media(), [1]);
  await open('blank');
  await run(`new Promise(done => navigator.webkitGetUserMedia({ audio: true }, () => done(0), done))`);
  check('and the old way', await media(), [1]);
  await open('call');
  await run(`frame.contentWindow.navigator.mediaDevices.getUserMedia({ audio: true }).then(() => 0)`);
  check('a frame says so itself', [await media(), await media('frame.contentWindow')], [[], [1]]);

  const say = m => run(`heard.forEach(h => h({ data: { origin: location.origin, ...${JSON.stringify(m)} } }))`);
  const hide = async sel => {
    await say({ pick: true });
    const [x, y] = await run(`(r => [r.x + 5, r.y + r.height / 2])(document.querySelector('${sel}').getBoundingClientRect())`);
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
    return run(`sent.filter(m => m.startsWith('hide:')).pop()?.slice(5)`);
  };
  const shown = sel => run(`document.querySelector('${sel}').offsetHeight > 0`);
  const chip = text => run(`document.documentElement.textContent.includes('${text}')`);
  await open('story');
  const advert = await hide('.ad');
  check('a box with a name of its own is hidden on the site by it', [advert, await shown('.ad'), await chip('Hidden on this site')], ['p.wide.ad', false, true]);
  const first = await hide('p');
  check('one without goes by its place, for this page', [first, await shown('p'), await chip('Hidden on this page')], ['#text>p:nth-of-type(1)', false, true]);
  await say({ hidden: '' });
  check('going to another page of the site shows them again', [await shown('p'), await shown('.ad')], [true, true]);
  await open('other');
  await say({ hidden: `${advert}{display:none!important}` });
  check('and what was hidden by name hides nothing else', await shown('.wide'), true);
  await open('deep');
  const deep = await hide('p');
  check('a box deep in the page is short enough to keep', [deep.length > 300 && deep.length <= 2000, await run(`document.querySelectorAll('${deep}').length`), await shown('p')], [true, 1, false]);
  ws.close();
} finally {
  child.kill();
  server.close();
  await wait(1000);
  try { rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch {}
}
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
