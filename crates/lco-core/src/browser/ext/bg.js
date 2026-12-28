// Foyer browser helper: the service worker.
//
// The console drives the browser app through this extension. It talks to the native host
// "org.lutrisconsole.browser" (the console's own program in host mode), which relays every
// message to the console's socket. The open native port also keeps this worker alive.
//
// To the console (events): {ev:"hello"}, {ev:"state", ...} (a whole snapshot, sent again after
// every change), {ev:"field"} (a text field of the page in front was clicked: the snapshot just
// before it describes the field), {ev:"download", state, name} (a download started, ended or
// failed), {ev:"nxm", url} (the page fired an nxm:// link, Nexus Mods' mod manager download:
// the console takes the download; the link is never shown or logged here), {re:<id>, ok, err?}
// (the answer to a command that carried an id). The host drops
// what comes before it reaches the console's socket, and the console asks for "state" each time it
// connects: that answer starts with hello again.
// From the console (commands): {cmd, id?, ...}: state, go, back, forward, reload, stop, tab_new,
// tab_select, tab_close, insert_text, edit, scroll, zoom.
//
// It uses no debugger API: everything goes through tabs, scripting and webNavigation.
"use strict";

const HOST = "org.lutrisconsole.browser";
const MAX_TITLE = 300;
const MAX_URL = 2048;
// the browser's own zoom steps
const ZOOMS = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4, 5];

let port = null;
let retry = 1000;
let stateTimer = null;
// the text field that last had focus: {tab, frame, secret}
let textFrame = null;
// the field that was clicked last, in that frame: {secret, multiline, value, caret}
let clicked = null;
// the edits the page script knows
const EDITS = new Set(["backspace", "delete", "left", "right", "clear", "enter"]);
const MAX_VALUE = 2048;
// per tab: loading progress 0..1, a failed top-frame load, history back/forward, element fullscreen
const progress = new Map();
const failed = new Set();
const nav = new Map();
const fullscreen = new Set();

function connect() {
  try {
    port = chrome.runtime.connectNative(HOST);
  } catch (e) {
    port = null;
    later();
    return;
  }
  port.onMessage.addListener(onCommand);
  port.onDisconnect.addListener(() => {
    port = null;
    later();
  });
  retry = 1000;
  send(hello());
  sendState();
}

// try again, waiting longer each time (1 s up to 30 s) while the host cannot start
function later() {
  setTimeout(connect, retry);
  retry = Math.min(retry * 2, 30000);
}

function hello() {
  return { ev: "hello", version: chrome.runtime.getManifest().version };
}

function send(m) {
  if (!port) return;
  try {
    port.postMessage(m);
  } catch (e) {
    // the port closed under us: onDisconnect reconnects
  }
}

function clip(s, n) {
  s = typeof s === "string" ? s : "";
  return s.length > n ? s.slice(0, n) : s;
}

// a tab's icon, only as a short web address (data: icons can be large)
function iconOf(u) {
  return typeof u === "string" && /^https?:/.test(u) && u.length <= MAX_URL ? u : "";
}

async function activeTab() {
  const [t] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (!t) throw new Error("no tab");
  return t;
}

async function snapshot() {
  const tabs = await chrome.tabs.query({});
  const [act] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  const active = act ? act.id : -1;
  const text = !!(textFrame && textFrame.tab === active);
  let zoom = 1;
  if (act) {
    try {
      zoom = await chrome.tabs.getZoom(active);
    } catch (e) {}
  }
  return {
    ev: "state",
    active,
    text,
    tabs: tabs.map((t) => ({
      id: t.id,
      title: clip(t.title, MAX_TITLE),
      url: clip(t.url || t.pendingUrl, MAX_URL),
      loading: t.status === "loading",
      progress: progress.has(t.id) ? progress.get(t.id) : t.status === "loading" ? 0.1 : 1,
      error: failed.has(t.id),
      back: !!(nav.get(t.id) || {}).back,
      forward: !!(nav.get(t.id) || {}).forward,
      audible: !!t.audible,
      fullscreen: fullscreen.has(t.id),
      icon: iconOf(t.favIconUrl),
    })),
    secret: text && !!textFrame.secret,
    field: text && clicked ? clicked : null,
    zoom,
  };
}

// what the page script says of a clicked field, checked
function fieldOf(f) {
  const value = clip(f.value, MAX_VALUE);
  const caret = Math.max(0, Math.min(value.length, Math.trunc(Number(f.caret)) || 0));
  return { secret: !!f.secret, multiline: !!f.multiline, value: f.secret ? "" : value, caret };
}

// one snapshot for a burst of changes
function sendState() {
  if (stateTimer || !port) return;
  stateTimer = setTimeout(async () => {
    stateTimer = null;
    try {
      send(await snapshot());
    } catch (e) {}
  }, 80);
}

function webUrl(u) {
  const x = new URL(String(u));
  if (x.protocol !== "https:" && x.protocol !== "http:") throw new Error("not a web address");
  return x.href;
}

function num(v) {
  v = Number(v);
  return Number.isFinite(v) ? Math.max(-20000, Math.min(20000, v)) : 0;
}

async function run(m) {
  switch (m.cmd) {
    case "state":
      send(hello());
      send(await snapshot());
      return;
    case "go": {
      const t = await activeTab();
      await chrome.tabs.update(t.id, { url: webUrl(m.url) });
      return;
    }
    case "back":
    case "forward": {
      // through the page's own history, which the page's back/forward flags describe: Chromium's
      // tabs.goBack passes over a page that was left without a click on it (as "go" leaves it)
      const t = await activeTab();
      const back = m.cmd === "back";
      try {
        await chrome.scripting.executeScript({
          target: { tabId: t.id },
          func: (b) => (b ? history.back() : history.forward()),
          args: [back],
        });
      } catch (e) {
        // a page scripts cannot reach (the browser's own pages, the web store)
        await (back ? chrome.tabs.goBack(t.id) : chrome.tabs.goForward(t.id));
      }
      return;
    }
    case "reload":
      await chrome.tabs.reload((await activeTab()).id);
      return;
    case "stop":
      await chrome.scripting.executeScript({
        target: { tabId: (await activeTab()).id },
        func: () => window.stop(),
      });
      return;
    case "tab_new": {
      const t = await chrome.tabs.create({ url: m.url ? webUrl(m.url) : undefined, active: true });
      return { tab: t.id };
    }
    case "tab_select": {
      const t = await chrome.tabs.update(Number(m.tab), { active: true });
      await chrome.windows.update(t.windowId, { focused: true });
      return;
    }
    case "tab_close": {
      const id = m.tab === undefined ? (await activeTab()).id : Number(m.tab);
      const all = await chrome.tabs.query({});
      // the last tab closing would close the browser: it goes home instead
      if (all.length <= 1 && m.home) {
        await chrome.tabs.update(id, { url: webUrl(m.home) });
      } else {
        await chrome.tabs.remove(id);
      }
      return;
    }
    case "insert_text":
      if (!textFrame) throw new Error("no text field");
      await chrome.tabs.sendMessage(
        textFrame.tab,
        { insert: String(m.text) },
        { frameId: textFrame.frame },
      );
      return;
    case "edit":
      if (!textFrame) throw new Error("no text field");
      if (!EDITS.has(m.op)) throw new Error("unknown edit");
      await chrome.tabs.sendMessage(textFrame.tab, { edit: m.op }, { frameId: textFrame.frame });
      return;
    case "scroll": {
      const t = await activeTab();
      chrome.tabs
        .sendMessage(t.id, { scroll: [num(m.vx), num(m.vy)] }, { frameId: 0 })
        .catch(() => {});
      return;
    }
    case "zoom": {
      const t = await activeTab();
      const now = await chrome.tabs.getZoom(t.id);
      const step = Number(m.step) || 0;
      let z = 1;
      if (step > 0) z = ZOOMS.find((v) => v > now + 0.001) || ZOOMS[ZOOMS.length - 1];
      if (step < 0) z = [...ZOOMS].reverse().find((v) => v < now - 0.001) || ZOOMS[0];
      await chrome.tabs.setZoom(t.id, z);
      return { zoom: z };
    }
    default:
      throw new Error("unknown command");
  }
}

async function onCommand(m) {
  if (!m || typeof m !== "object") return;
  let r;
  try {
    r = await run(m);
  } catch (e) {
    if (m.id !== undefined) send({ re: m.id, ok: false, err: String((e && e.message) || e) });
    return;
  }
  if (m.id !== undefined) send(Object.assign({ re: m.id, ok: true }, r || {}));
}

// what the page script reports: text field focus, element fullscreen, history back/forward
chrome.runtime.onMessage.addListener((m, sender) => {
  const tab = sender.tab && sender.tab.id;
  if (tab === undefined || !m || typeof m !== "object") return;
  if (typeof m.nxm === "string") {
    // only Nexus Mods' own page, in the top frame: an nxm link anywhere else is not taken
    if (sender.frameId === 0 && nexusTab(sender.url) && nexusTab(sender.tab && sender.tab.url)) nxm(m.nxm);
    return;
  }
  if ("text" in m) {
    if (m.text) {
      const same = textFrame && textFrame.tab === tab && textFrame.frame === sender.frameId;
      if (!same) clicked = null;
      textFrame = { tab, frame: sender.frameId, secret: !!m.secret };
    } else if (textFrame && textFrame.tab === tab && textFrame.frame === sender.frameId) {
      textFrame = null;
      clicked = null;
    }
  }
  if (m.field && typeof m.field === "object" && sender.tab.active) {
    // the snapshot goes first, now and whole: the console opens the keyboard on the event after it
    textFrame = { tab, frame: sender.frameId, secret: !!m.field.secret };
    clicked = fieldOf(m.field);
    snapshot()
      .then((st) => {
        send(st);
        send({ ev: "field" });
      })
      .catch(() => {});
    return;
  }
  if ("fs" in m) {
    if (m.fs) fullscreen.add(tab);
    else fullscreen.delete(tab);
  }
  if (Array.isArray(m.nav)) nav.set(tab, { back: !!m.nav[0], forward: !!m.nav[1] });
  sendState();
});

chrome.tabs.onCreated.addListener(sendState);
chrome.tabs.onUpdated.addListener(sendState);
chrome.tabs.onActivated.addListener(sendState);
chrome.tabs.onReplaced.addListener(sendState);
chrome.tabs.onRemoved.addListener((id) => {
  progress.delete(id);
  failed.delete(id);
  nav.delete(id);
  fullscreen.delete(id);
  if (textFrame && textFrame.tab === id) {
    textFrame = null;
    clicked = null;
  }
  sendState();
});
chrome.windows.onFocusChanged.addListener(sendState);
chrome.tabs.onZoomChange.addListener(sendState);

// ---- downloads: the browser saves them by itself (no question); the console tells the user
const named = new Map();
function base(p) {
  return clip(String(p || "").split(/[\\/]/).pop(), MAX_TITLE);
}
chrome.downloads.onChanged.addListener((d) => {
  if (d.filename && d.filename.current) {
    const first = !named.has(d.id);
    named.set(d.id, base(d.filename.current));
    if (first) send({ ev: "download", state: "started", name: named.get(d.id) });
  }
  const st = d.state && d.state.current;
  if (st === "complete" || st === "interrupted") {
    const name = named.get(d.id) || "";
    named.delete(d.id);
    // a download the user cancelled is not a failure
    if (st === "interrupted" && d.error && d.error.current === "USER_CANCELED") return;
    send({ ev: "download", state: st === "complete" ? "done" : "failed", name });
  }
});

function top(d, p) {
  if (d.frameId !== 0) return;
  progress.set(d.tabId, p);
  sendState();
}

// ---- nxm:// links (Nexus Mods' "mod manager download"): the page script catches a click on one, and a page that
// navigates to one by script is seen here before the browser gives up on the scheme. The same link within two seconds
// is sent once.
// is this the address of a Nexus Mods page (the only place an nxm link is taken from)?
function nexusTab(u) {
  try {
    const a = new URL(String(u || ""));
    return a.protocol === "https:" && /(^|\.)nexusmods\.com$/i.test(a.hostname);
  } catch (e) {
    return false;
  }
}
let lastNxm = { url: "", at: 0 };
function nxm(url) {
  url = String(url || "");
  if (!/^nxm:/i.test(url)) return;
  // without the console nothing is taken, and nothing is remembered: the next press goes through once it is back
  if (!port) return;
  const now = Date.now();
  if (url === lastNxm.url && now - lastNxm.at < 2000) return;
  lastNxm = { url, at: now };
  send({ ev: "nxm", url: clip(url, MAX_URL) });
}
chrome.webNavigation.onBeforeNavigate.addListener((d) => {
  if (/^nxm:/i.test(d.url || "")) {
    // a page that goes to the address by script (the site's slow-download page does): the top frame of a Nexus Mods
    // tab only; the tab's own address is still the page's, an unknown scheme never commits
    if (d.frameId === 0) {
      const u = d.url;
      chrome.tabs
        .get(d.tabId)
        .then((t) => {
          if (t && nexusTab(t.url)) nxm(u);
        })
        .catch(() => {});
    }
    return;
  }
  if (d.frameId === 0) {
    failed.delete(d.tabId);
    fullscreen.delete(d.tabId);
    if (textFrame && textFrame.tab === d.tabId) {
      textFrame = null;
      clicked = null;
    }
  }
  top(d, 0.1);
});
chrome.webNavigation.onCommitted.addListener((d) => top(d, 0.4));
chrome.webNavigation.onDOMContentLoaded.addListener((d) => top(d, 0.7));
chrome.webNavigation.onCompleted.addListener((d) => top(d, 1));
chrome.webNavigation.onErrorOccurred.addListener((d) => {
  // a load the next one replaced is not a failure
  if (d.frameId === 0 && d.error !== "net::ERR_ABORTED") failed.add(d.tabId);
  top(d, 1);
});

// pages that were open before this worker started have no page script yet
chrome.tabs.query({}).then((tabs) => {
  for (const t of tabs) {
    chrome.scripting
      .executeScript({ target: { tabId: t.id, allFrames: true }, files: ["page.js"] })
      .catch(() => {});
  }
});

connect();
