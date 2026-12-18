// Added by Aero to its copy of Claude's extension, before the extension's own code, in its pages and
// its service worker. Fills in what Aero's engine lacks: tab groups (kept here as a plain list; Aero
// shows none), and which tab chrome.tabs.create opened.
(() => {
  if (globalThis.aeroShim || !globalThis.chrome?.tabs || !chrome.storage?.session) return;
  globalThis.aeroShim = true;
  const { tabs, tabGroups } = chrome;
  const real = Object.fromEntries(['get', 'query', 'create', 'update', 'getCurrent'].map(n => [n, tabs[n].bind(tabs)]));
  const KEY = 'aeroGroups';
  const read = async () => (await chrome.storage.session.get(KEY))[KEY] ?? { next: 1, groups: {}, of: {} };
  // One change at a time, also between the panel and the service worker.
  const change = f => navigator.locks.request(KEY, async () => {
    const s = await read(), out = await f(s);
    await chrome.storage.session.set({ [KEY]: s });
    return out;
  });
  const put = (on, name, f) => Object.defineProperty(on, name, {
    configurable: true,
    // Both ways of calling: with a function at the end, or for a promise.
    value: (...args) => {
      const done = typeof args.at(-1) === 'function' ? args.pop() : null, p = f(...args);
      return done ? void p.then(done, () => done()) : p;
    },
  });
  const none = -1;
  const mark = (tab, s) => tab && { ...tab, groupId: s.of[tab.id] ?? none };
  const list = v => [v].flat();

  put(tabs, 'get', async id => mark(await real.get(id), await read()));
  // The engine calls Aero's panel a tab. Only the panel itself has this mark (see FIND_TAB in web.rs).
  const panel = !!globalThis.sessionStorage?.getItem('aeroPanel');
  put(tabs, 'getCurrent', async () => panel ? undefined : mark(await real.getCurrent(), await read()));
  put(tabs, 'query', async ({ groupId, ...q } = {}) => {
    const s = await read();
    return (await real.query(q)).map(t => mark(t, s)).filter(t => groupId === undefined || t.groupId === groupId);
  });
  put(tabs, 'create', async ({ url, active } = {}) => {
    const before = new Set((await real.query({})).map(t => t.id));
    const blank = !url || url.startsWith('chrome://newtab');
    // Aero keeps a tab with this address in the background; it goes on to its own address below.
    const quiet = active === false;
    await real.create({ url: quiet ? 'about:blank#aero-background' : blank ? 'about:blank' : url }).catch(() => {});
    for (let i = 0; i < 50; i++) {
      const tab = (await real.query({})).find(t => !before.has(t.id) && !t.url?.endsWith('/manifest.json'));
      if (tab && quiet && !blank) await real.update(tab.id, { url });
      if (tab) return mark(await real.get(tab.id), await read());
      await new Promise(r => setTimeout(r, 100));
    }
    throw new Error('The tab did not open');
  });
  put(tabs, 'group', ({ tabIds, groupId }) => change(async s => {
    if (groupId !== undefined && !s.groups[groupId]) throw new Error(`No group with id: ${groupId}.`);
    const id = groupId ?? s.next++;
    const { windowId } = await real.get(list(tabIds)[0]);
    s.groups[id] ??= { id, windowId, title: '', color: 'grey', collapsed: false, shared: false };
    for (const t of list(tabIds)) s.of[t] = id;
    return id;
  }));
  const tidy = s => { for (const id in s.groups) if (!Object.values(s.of).includes(+id)) delete s.groups[id]; };
  put(tabs, 'ungroup', ids => change(s => { for (const t of list(ids)) delete s.of[t]; tidy(s); }));
  put(tabGroups, 'get', async id => {
    const g = (await read()).groups[id];
    if (!g) throw new Error(`No group with id: ${id}.`);
    return g;
  });
  put(tabGroups, 'query', async (q = {}) => Object.values((await read()).groups).filter(g => Object.keys(q).every(k => k === 'windowId' || g[k] === q[k])));
  put(tabGroups, 'update', (id, { title, color, collapsed }) => change(s => {
    const g = s.groups[id];
    if (!g) throw new Error(`No group with id: ${id}.`);
    return Object.assign(g, JSON.parse(JSON.stringify({ title, color, collapsed })));
  }));
  put(tabGroups, 'move', id => chrome.tabGroups.get(id));
  // Claude trusts its side panel because messages from it name no tab; the engine names one for Aero's.
  // Runs before Claude's own listeners, which get the same sender. Claude's pop-up windows stay tabs.
  if (!globalThis.document) {
    const home = chrome.runtime.getURL('sidepanel.html?tabId=');
    const fix = sender => { if (sender?.tab?.url?.startsWith(home)) delete sender.tab; };
    chrome.runtime.onMessage.addListener((_, sender) => fix(sender));
    chrome.runtime.onMessageExternal.addListener((_, sender) => fix(sender));
    chrome.runtime.onConnect.addListener(port => fix(port.sender));
  }
  if (!globalThis.document) tabs.onRemoved.addListener(id => change(s => { delete s.of[id]; tidy(s); }));
})();
