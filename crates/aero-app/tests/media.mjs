import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';

test('capture flags follow live tracks, clones, device loss and stop sharing', async () => {
  class Track extends EventTarget {
    readyState = 'live';
    constructor(kind) { super(); this.kind = kind; }
    clone() { return new Track(this.kind); }
    stop() { this.readyState = 'ended'; }
  }
  const mic = new Track('audio'), cam = new Track('video'), display = new Track('video');
  const mediaDevices = {
    async getUserMedia() { return {getTracks: () => [mic, cam]}; },
    async getDisplayMedia() { return {getTracks: () => [display]}; }
  };
  const messages = [], window = new EventTarget();
  window.chrome = {webview: {postMessage: m => messages.push(m)}};
  window.top = window;
  const script = readFileSync(new URL('../assets/page.js', import.meta.url), 'utf8');
  runInNewContext(script, {window, navigator: {mediaDevices}, location: {protocol: 'http:', hostname: 'example.com'},
    addEventListener: window.addEventListener.bind(window)});
  await mediaDevices.getUserMedia();
  const clone = mic.clone();
  mic.stop();
  await mediaDevices.getDisplayMedia();
  cam.stop();
  cam.dispatchEvent(new Event('ended'));
  window.dispatchEvent(new Event('aero-stop-media'));
  assert.equal(display.readyState, 'ended');
  assert.equal(clone.readyState, 'ended');
  assert.deepEqual(messages.filter(m => m.startsWith('media:')), ['media:3','media:7','media:5','media:4','media:0']);
});
