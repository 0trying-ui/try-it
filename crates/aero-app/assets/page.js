(() => {
  const bridge = window.chrome && window.chrome.webview;
  if (!bridge) return;
  const post = m => bridge.postMessage(m);
  try { delete window.chrome.webview; } catch (_) {}
  addEventListener('aero', e => post('page:' + String(e.detail).slice(0, 200)));
  if (window.top !== window) return;

  // Only track streams actually returned to this document. No device names or media leave it.
  const devices = navigator.mediaDevices;
  if (devices) {
    const live = new Map();
    let previous = 0;
    const report = () => {
      let flags = 0;
      for (const [track, flag] of live) {
        if (track.readyState === 'ended') live.delete(track);
        else flags |= flag;
      }
      if (previous !== flags) post('media:' + (previous = flags));
    };
    const watch = (track, flag) => {
      if (live.has(track)) return;
      live.set(track, flag);
      track.addEventListener('ended', report, {once: true});
      // stop() doesn't fire ended. Wrap this track only, including any clones.
      const stop = track.stop, clone = track.clone;
      track.stop = function () { stop.call(this); report(); };
      track.clone = function () {
        const copy = clone.call(this);
        watch(copy, flag);
        return copy;
      };
    };
    for (const name of ['getUserMedia', 'getDisplayMedia']) {
      const request = devices[name];
      if (typeof request !== 'function') continue;
      devices[name] = async function (...args) {
        const stream = await request.apply(this, args);
        for (const track of stream.getTracks())
          watch(track, name === 'getDisplayMedia' ? 4 : track.kind === 'audio' ? 1 : 2);
        report();
        return stream;
      };
    }
    addEventListener('aero-stop-media', () => {
      for (const track of [...live.keys()]) track.stop();
      report();
    });
  }

  const rgb = c => {
    const m = /rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?/.exec(c || '');
    return m && (m[4] === undefined || +m[4] > 0.9) ? m.slice(1, 4).map(v => Math.round(+v)).join(',') : null;
  };
  // The colour scheme the page asks for, in its styles or in a <meta>; 'normal' = it says nothing.
  const scheme = () => {
    const css = getComputedStyle(document.documentElement).colorScheme;
    const meta = document.querySelector('meta[name="color-scheme" i]');
    return css === 'normal' && meta ? meta.content : css;
  };
  const colorAt = x => {
    for (let el = document.elementFromPoint(x, 1); el; el = el.parentElement) {
      const s = getComputedStyle(el);
      const c = rgb(s.backgroundColor);
      if (c) return c;
      if (s.backgroundImage !== 'none') return null;
    }
    // Over the body's margin: its background fills the whole page.
    const body = rgb(getComputedStyle(document.body).backgroundColor);
    if (body) return body;
    const dark = matchMedia('(prefers-color-scheme: dark)').matches &&
      /dark/.test(scheme());
    return dark ? '18,18,18' : '255,255,255';
  };
  // With Windows set to dark, the engine gives a page that names no colour scheme a dark scrollbar,
  // even a white page. So a light one is told it's light, which is how it's drawn anyway.
  let toldLight = false;
  const fixScrollbar = () => {
    const root = document.documentElement;
    const c = rgb(getComputedStyle(document.body).backgroundColor) || rgb(getComputedStyle(root).backgroundColor) || '255,255,255';
    const light = c.split(',').reduce((a, v) => a + +v, 0) > 384;
    if (light && scheme() === 'normal') { root.style.colorScheme = 'light'; toldLight = true; }
    else if (!light && toldLight) { root.style.colorScheme = ''; toldLight = false; }
  };
  let sent = '', colorTimer = 0;
  const sendColor = () => {
    if (!document.body) return;
    fixScrollbar();
    const counts = {}, w = innerWidth;
    for (let i = 0; i < 7; i++) { const c = colorAt(4 + (w - 28) * i / 6); if (c) counts[c] = (counts[c] || 0) + 1; }
    let best = null, n = 0;
    for (const c in counts) if (counts[c] > n) { best = c; n = counts[c]; }
    if (best && n >= 5 && best !== sent) { sent = best; post('color:' + best); }
  };
  const colorSoon = () => { if (!colorTimer) colorTimer = setTimeout(() => { colorTimer = 0; sendColor(); }, 150); };
  addEventListener('DOMContentLoaded', sendColor);
  addEventListener('load', sendColor);
  addEventListener('scroll', colorSoon, { passive: true });
  addEventListener('resize', colorSoon);

  // On Google's own pages: your account picture from Google's top bar, or '' once signed out.
  if (location.protocol === 'https:' && /(^|\.)google\.com$/.test(location.hostname)) {
    let account = null;
    const sendAccount = () => {
      const pic = document.querySelector('a[href*="accounts.google.com/SignOutOptions"] img');
      const v = pic ? pic.src : document.querySelector('a[href*="accounts.google.com/ServiceLogin"]') ? '' : null;
      if (v !== null && v !== account) { account = v; post('account:' + v); }
    };
    addEventListener('load', () => [0, 1500, 5000].forEach(ms => setTimeout(sendAccount, ms)));
  }

  // The Chrome Web Store's own "Add to Chrome" button asks the browser to install, which this engine
  // starts and then breaks off. Aero does it instead, and tells the store it was called off.
  if (location.origin === 'https://chromewebstore.google.com') {
    const take = (...args) => {
      post('store:add');
      const done = args.find(a => typeof a === 'function');
      return done ? void done('user_cancelled') : Promise.resolve('user_cancelled');
    };
    const store = window.chrome && chrome.webstorePrivate;
    for (const name of ['beginInstallWithManifest3', 'install', 'completeInstall']) {
      if (store && store[name]) Object.defineProperty(store, name, { value: take });
    }
  }

  // Saved logins: says where a clicked login box is, so Aero can list your names under it. The list
  // is Aero's own window: the page can't see it, hide it or press it. Only the picked login comes back.
  if (location.protocol === 'https:' || /^(localhost|127\.0\.0\.1)$/.test(location.hostname)) {
    const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    const isPassword = el => el instanceof HTMLInputElement && el.type === 'password' && el.autocomplete !== 'new-password';
    const isText = el => el instanceof HTMLInputElement && /^(text|email|tel)$/.test(el.type);
    const visible = el => el.offsetWidth > 0 && !el.disabled && !el.readOnly;
    const inputs = el => [...(el.form || document).querySelectorAll('input')].filter(visible);
    const isName = el => isText(el) && (el.type === 'email' || /user|email/.test(el.autocomplete) ||
      /user|e-?mail|login/i.test(el.name + ' ' + el.id) || (el.form && inputs(el).some(isPassword)));
    let field = null, asked = false;
    const close = () => { if (asked) post('login:close'); asked = false; };
    const ask = (e, keyboard) => {
      const el = e.composedPath()[0];
      if (!e.isTrusted || !(isPassword(el) || isName(el))) return;
      field = el;
      asked = true;
      const r = el.getBoundingClientRect(), px = devicePixelRatio;
      post('login:' + [inputs(el).some(isPassword) ? 1 : 0, keyboard, r.left * px, r.bottom * px, r.width * px]);
    };
    addEventListener('click', e => { if (!e.composedPath()[0].value) ask(e, 0); }, true);
    addEventListener('keydown', e => { if (e.key === 'ArrowDown') ask(e, 1); else close(); }, true);
    addEventListener('pointerdown', close, true);
    addEventListener('scroll', close, true);
    addEventListener('resize', close);

    // Logging in: Enter or a button, with a password typed. Aero then offers to save it.
    let used = '';
    const sendUsed = e => {
      if (!e.isTrusted) return;
      const all = [...document.querySelectorAll('input')];
      const pass = all.filter(i => i.type === 'password' && i.value && visible(i)).pop(); // of a new one and its repeat, the last
      if (!pass) return;
      const near = pass.form ? all.filter(i => i.form === pass.form) : all;
      const names = near.slice(0, near.indexOf(pass)).filter(i => i.value && (isText(i) || /user|email/.test(i.autocomplete)));
      const name = names.filter(isName).pop() || names.pop();
      const now = JSON.stringify([name ? name.value.trim() : '', pass.value]);
      if (now !== used) { used = now; post('used:' + now); }
    };
    addEventListener('submit', sendUsed, true);
    addEventListener('keydown', e => { if (e.key === 'Enter' && e.composedPath()[0] instanceof HTMLInputElement) sendUsed(e); }, true);
    addEventListener('click', e => {
      const b = e.composedPath().find(n => n instanceof Element && n.matches('button, input[type=submit], [role=button]'));
      // A button right beside a box is for that box, like the eye that shows the password.
      if (b && ![...b.parentElement.children].some(n => n instanceof HTMLInputElement && n !== b && n.type === 'password')) sendUsed(e);
    }, true);

    const put = (el, v) => {
      setValue.call(el, v);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    };
    bridge.addEventListener('message', e => {
      const m = e.data;
      if (m.origin !== location.origin) return;
      if (m.fill && field && field.isConnected) {
        const all = inputs(field), pass = isPassword(field) ? field : all.find(isPassword);
        const name = pass === field ? all.slice(0, all.indexOf(field)).filter(isText).pop() : field;
        if (name && m.fill[0]) put(name, m.fill[0]);
        if (pass) { put(pass, m.fill[1]); pass.focus(); }
      }
    });
  }

  // Hide anything (Ctrl+Shift+H): Aero asks, you point at a box and click it away; it stays away
  // on this site. Esc stops. Undo shows it again.
  const sheet = document.createElement('style');
  const hideRule = sel => sel + '{display:none!important}';
  const selectorOf = el => {
    const parts = [];
    for (; el && el.nodeType === 1 && el !== document.documentElement && el !== document.body; el = el.parentElement) {
      if (/^[A-Za-z][\w-]*$/.test(el.id) && document.querySelectorAll('#' + el.id).length === 1) { parts.unshift('#' + el.id); break; }
      const same = el.parentElement ? [...el.parentElement.children].filter(c => c.localName === el.localName) : [];
      parts.unshift(same.length > 1 ? el.localName + ':nth-of-type(' + (same.indexOf(el) + 1) + ')' : el.localName);
    }
    return parts.length ? parts.join('>') : '';
  };
  const chip = (text, undo) => {
    const c = document.createElement('div');
    c.setAttribute('style', 'all:initial;position:fixed;z-index:2147483647;left:50%;bottom:20px;transform:translateX(-50%);background:#141518;color:#ececee;font:500 13px Inter,Segoe UI,sans-serif;padding:9px 14px;border-radius:10px;box-shadow:0 8px 24px #0006;display:flex;gap:12px;align-items:center');
    c.textContent = text;
    if (undo) {
      const u = document.createElement('span');
      u.textContent = 'Undo';
      u.setAttribute('style', 'all:initial;color:#9a9ca3;font:500 13px Inter,Segoe UI,sans-serif;cursor:pointer');
      u.addEventListener('click', () => { undo(); c.remove(); }, { once: true });
      c.append(u);
    }
    document.documentElement.append(c);
    return c;
  };
  let picking = null;
  const pick = () => {
    if (picking) return;
    const box = document.createElement('div');
    box.setAttribute('style', 'all:initial;position:fixed;z-index:2147483646;pointer-events:none;outline:2px solid #141518;box-shadow:0 0 0 4px #ffffffcc;border-radius:3px;display:none');
    const hint = chip('Click a box to hide it on this site · Esc to stop');
    document.documentElement.append(box);
    let target = null;
    const move = e => {
      target = e.target === hint || hint.contains(e.target) ? null : e.target;
      if (!target) { box.style.display = 'none'; return; }
      const r = target.getBoundingClientRect();
      Object.assign(box.style, { display: 'block', left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
    };
    const stop = () => {
      removeEventListener('mousemove', move, true); removeEventListener('click', click, true);
      removeEventListener('keydown', key, true); box.remove(); hint.remove(); picking = null;
    };
    const click = e => {
      e.preventDefault(); e.stopPropagation();
      const sel = target && selectorOf(target);
      stop();
      if (!sel) return;
      if (!sheet.isConnected) document.documentElement.append(sheet);
      sheet.textContent += hideRule(sel) + '\n';
      post('hide:' + sel);
      const done = chip('Hidden on this site', () => {
        sheet.textContent = sheet.textContent.replace(hideRule(sel) + '\n', '');
        post('unhide:' + sel);
      });
      setTimeout(() => done.remove(), 6000);
    };
    const key = e => { if (e.key === 'Escape') { e.preventDefault(); stop(); } };
    addEventListener('mousemove', move, true); addEventListener('click', click, true); addEventListener('keydown', key, true);
    picking = stop;
  };
  // Reading mode (Ctrl+Shift+R): just the article, over the page, in Aero's reading style. The
  // page stays underneath; turning it off removes the layer.
  const STRIP = 'script,style,link,noscript,iframe,form,button,input,select,textarea,nav,aside,footer,header,svg,canvas,video,audio,object,embed,[role=navigation],[role=complementary],[aria-hidden=true],[hidden]';
  const KEEP_ATTR = { a: ['href'], img: ['src', 'alt'], td: ['colspan', 'rowspan'], th: ['colspan', 'rowspan'] };
  const article = () => {
    const best = el => [...el.querySelectorAll('p')].reduce((n, p) => n + p.textContent.trim().length, 0);
    let pick = document.querySelector('article, main, [role=main]');
    if (!pick || best(pick) < 600) {
      // The block holding the most paragraph text, counted on each paragraph's parent.
      const score = new Map();
      for (const p of document.querySelectorAll('p')) {
        const n = p.textContent.trim().length, up = p.parentElement;
        if (n > 40 && up) score.set(up, (score.get(up) || 0) + n);
      }
      let top = 0;
      for (const [el, n] of score) if (n > top) { top = n; pick = el; }
    }
    return pick && best(pick) >= 600 ? pick : null;
  };
  let reader = null, readerOverflow = '';
  const read = style => {
    if (reader) { reader.remove(); reader = null; document.documentElement.style.overflow = readerOverflow; post('reading:0'); return; }
    const src = article();
    if (!src) return;
    const body = src.cloneNode(true);
    for (const el of body.querySelectorAll(STRIP)) el.remove();
    for (const el of [body, ...body.querySelectorAll('*')]) {
      const tag = el.localName;
      if (tag === 'img' && !el.getAttribute('src')) { const lazy = el.getAttribute('data-src'); if (lazy) el.setAttribute('src', lazy); }
      for (const a of [...el.attributes]) if (!(KEEP_ATTR[tag] || []).includes(a.name)) el.removeAttribute(a.name);
      if (tag === 'a' && /^\s*javascript:/i.test(el.getAttribute('href') || '')) el.removeAttribute('href');
    }
    const title = (document.querySelector('h1') || {}).textContent || document.title;
    const words = body.textContent.split(/\s+/).length;
    reader = document.createElement('div');
    reader.setAttribute('style', 'all:initial;position:fixed;inset:0;z-index:2147483647;overflow:auto;background:' + style.bg);
    const root = reader.attachShadow({ mode: 'closed' });
    const css = `:host{all:initial}.r{max-width:680px;margin:0 auto;padding:56px 28px 96px;color:${style.fg};font:19px/1.65 ${style.font}}
      h1.t{font-size:34px;line-height:1.2;margin:0 0 6px;font-weight:600}.m{color:${style.dim};font:13px system-ui,sans-serif;margin-bottom:32px}
      h1,h2,h3,h4{line-height:1.3;font-weight:600}a{color:inherit}img{max-width:100%;height:auto;border-radius:6px}
      pre,code{font:15px Consolas,monospace;white-space:pre-wrap}blockquote{margin:0;padding-left:18px;border-left:3px solid ${style.dim}}
      table{border-collapse:collapse;font-size:16px}td,th{border:1px solid ${style.dim}55;padding:4px 8px}`;
    try { const sheet = new CSSStyleSheet(); sheet.replaceSync(css); root.adoptedStyleSheets = [sheet]; }
    catch { const st = document.createElement('style'); st.textContent = css; root.append(st); }
    const wrap = document.createElement('div'); wrap.className = 'r';
    const h = document.createElement('h1'); h.className = 't'; h.textContent = title.trim();
    const m = document.createElement('div'); m.className = 'm'; m.textContent = location.hostname + ' · ' + Math.max(1, Math.round(words / 230)) + ' min read';
    for (const dup of body.querySelectorAll('h1')) if (dup.textContent.trim() === title.trim()) dup.remove();
    wrap.append(h, m, body);
    root.append(wrap);
    readerOverflow = document.documentElement.style.overflow;
    document.documentElement.style.overflow = 'hidden';
    document.documentElement.append(reader);
    post('reading:1');
  };
  addEventListener('DOMContentLoaded', () => setTimeout(() => { if (article()) post('article:1'); }, 300));

  bridge.addEventListener('message', e => {
    if (!e.data || e.data.origin !== location.origin) return;
    if (e.data.pick) pick();
    if (e.data.read) read(e.data.read);
  });

  // The floating video's "back to tab" closes it while it plays and the tab is hidden: show the tab.
  addEventListener('leavepictureinpicture', e => {
    const v = e.target;
    setTimeout(() => { if (document.hidden && v instanceof HTMLVideoElement && !v.paused) post('pip:back'); }, 0);
  }, true);

  const seenClasses = new Set(), seenIds = new Set();
  let newClasses = [], newIds = [], flushTimer = 0;
  const note = el => {
    if (el.id && !seenIds.has(el.id)) { seenIds.add(el.id); newIds.push(el.id); }
    if (el.classList) for (const c of el.classList) if (!seenClasses.has(c)) { seenClasses.add(c); newClasses.push(c); }
  };
  const scan = root => { note(root); for (const el of root.querySelectorAll('[id],[class]')) note(el); };
  const flush = () => {
    if (!newClasses.length && !newIds.length) return;
    post('cosmetic:0\n' + newClasses.splice(0, 3000).join(' ') + '\n' + newIds.splice(0, 3000).join(' '));
    if (newClasses.length || newIds.length) setTimeout(flush, 50);
  };
  post('cosmetic:1\n\n');
  addEventListener('DOMContentLoaded', () => {
    scan(document.documentElement);
    flush();
    new MutationObserver(list => {
      for (const m of list) for (const n of m.addedNodes) if (n.nodeType === 1) scan(n);
      if (!flushTimer) flushTimer = setTimeout(() => { flushTimer = 0; flush(); colorSoon(); }, 300);
    }).observe(document.documentElement, { childList: true, subtree: true });
  });
})();
