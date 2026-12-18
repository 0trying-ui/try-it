// Checks that only Aero's own Claude panel counts as Claude's side panel, which is what Claude trusts.
// node crates/aero-app/tests/claude-shim.mjs
import assert from 'node:assert';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const listeners = {};
const event = name => ({ addListener: f => { listeners[name] = f; } });
const fn = () => {};
const chrome = {
  tabs: { get: fn, query: fn, create: fn, update: fn, getCurrent: fn, onRemoved: event('removed') },
  tabGroups: {},
  storage: { session: {} },
  runtime: {
    getURL: p => 'chrome-extension://claude/' + p,
    onMessage: event('message'), onMessageExternal: event('external'), onConnect: event('connect'),
  },
};
vm.runInNewContext(readFileSync(new URL('../assets/claude-shim.js', import.meta.url), 'utf8'), { chrome });

const keepsTab = (kind, url) => {
  const sender = { tab: { url } };
  kind === 'connect' ? listeners.connect({ sender }) : listeners[kind]({}, sender);
  return 'tab' in sender;
};
for (const kind of ['message', 'external', 'connect']) {
  assert(!keepsTab(kind, 'chrome-extension://claude/sidepanel.html?tabId=7'), `${kind}: the panel is trusted`);
  assert(keepsTab(kind, 'chrome-extension://claude/sidepanel.html?mode=window'), `${kind}: Claude's windows stay tabs`);
  assert(keepsTab(kind, 'https://claude.ai/?chrome-extension://claude/sidepanel.html?tabId=7'), `${kind}: web pages stay tabs`);
}
console.log('all passed');
