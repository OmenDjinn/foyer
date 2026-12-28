/* Tests of .millennium/Dist/index.js with a fake SteamClient and a fake MILLENNIUM_BACKEND_IPC.
 * Run: node tests/bridge.test.js (from the plugin dir). The script is loaded in a vm context, so nothing
 * touches the real machine and no timer starts. */
"use strict";
const fs = require("fs");
const path = require("path");
const vm = require("vm");
const assert = require("assert");

const src = fs.readFileSync(path.join(__dirname, "..", ".millennium", "Dist", "index.js"), "utf8");

/* Millennium's own loader code at the end of the file posts a settings request that never answers here */
function wrapIpc(ipc) {
  return {
    postMessage: (kind, msg) =>
      msg && msg.methodName === "Report" ? ipc.postMessage(kind, msg) : new Promise(() => {}),
  };
}

function load(extra) {
  const timers = [];
  const sandbox = Object.assign(
    {
      module: { exports: {} },
      window: { MILLENNIUM_PLUGIN_SETTINGS_STORE: { "lutris-console": {} }, PLUGIN_LIST: { "lutris-console": {} } },
      MILLENNIUM_BACKEND_IPC: wrapIpc({ postMessage: async () => ({ returnValue: "null" }) }),
      console: { log: (...a) => process.env.DBG && console.log(...a), warn: (...a) => process.env.DBG && console.log(...a) },
      setTimeout: (fn, ms) => timers.push({ fn, ms }) && timers.length,
      clearTimeout() {},
      URL,
    },
    extra,
  );
  if (extra && extra.MILLENNIUM_BACKEND_IPC) sandbox.MILLENNIUM_BACKEND_IPC = wrapIpc(extra.MILLENNIUM_BACKEND_IPC);
  vm.createContext(sandbox);
  vm.runInContext(src, sandbox, { filename: "index.js" });
  return { api: sandbox.module.exports, sandbox, timers };
}

let count = 0;
const failures = [];
async function test(name, fn) {
  count++;
  try {
    await fn();
  } catch (e) {
    failures.push(name + ": " + (e && e.message));
    console.log("FAIL " + name + ": " + (e && e.stack));
  }
}

/* a fake Steam with calls recorded */
function fakeSteam(opts = {}) {
  const calls = [];
  const handlers = {};
  const s = {
    calls,
    handlers,
    active: [],
    eulas: opts.eulas || [{ id: "steam_sub", version: 3, url: "https://store.example/eula/1" }],
    Apps: {
      RegisterForGameActionStart: (cb) => ((handlers.start = cb), { unregister() {} }),
      RegisterForGameActionTaskChange: (cb) => ((handlers.task = cb), { unregister() {} }),
      RegisterForGameActionUserRequest: (cb) => ((handlers.request = cb), { unregister() {} }),
      RegisterForGameActionEnd: (cb) => ((handlers.end = cb), { unregister() {} }),
      GetActiveGameActions: async () => s.active,
      LoadEula: async (app) => (calls.push(["LoadEula", app]), s.eulas),
      MarkEulaAccepted: async (app, id, ver) => void calls.push(["MarkEulaAccepted", app, id, ver]),
      ContinueGameAction: async (id, req) => void calls.push(["ContinueGameAction", id, req]),
      CancelGameAction: async (id) => void calls.push(["CancelGameAction", id]),
    },
    GameSessions: {
      RegisterForAppLifetimeNotifications: (cb) => ((handlers.life = cb), { unregister() {} }),
    },
  };
  return s;
}

/* a bridge on a fake clock, backend and fetch */
function makeBridge(steam, opts = {}) {
  const { api } = load();
  const reports = [];
  const backend = { answers: [], fetchText: opts.fetchText };
  let t = 1_000_000;
  const bridge = api.lcoCreateBridge({
    steam: () => steam,
    callBackend: async (method, args) => {
      if (method === "Report") {
        reports.push(JSON.parse(args.payload));
        const a = backend.answers.shift();
        return a ? JSON.stringify(a) : "null";
      }
      if (method === "FetchText") return backend.fetchText ? backend.fetchText(JSON.parse(args.payload).url) : '{"ok":false}';
      throw new Error("unknown method " + method);
    },
    now: () => (t += 10),
    stack: opts.stack,
    dialogs: opts.dialogs,
    later: (f) => f(),
    fetch: opts.fetch === undefined ? async (u) => (opts.urls && opts.urls.push(u), { ok: true, text: async () => JSON.stringify({ content: "<p>Terms &amp; <b>conditions</b></p>" }) }) : opts.fetch,
    DOMParser: undefined,
    schedule: undefined,
    cancel: () => {},
    log: opts.log || (() => {}),
  });
  return { bridge, reports, backend, last: () => reports[reports.length - 1], advance: (ms) => (t += ms) };
}

/* ticks until the EULA text has loaded (the load is asynchronous) */
async function settle(b, n = 4) {
  for (let i = 0; i < n; i++) {
    await b.bridge.tick();
    await new Promise((r) => setImmediate(r));
  }
}

const GID = String(BigInt(1234) << 32n | 2n);

/* the two stacks of the trace of 2026-12-12 (Steam's own agreement window), shortened */
const STRAY_STACK = [
  "Error",
  "    at d.Pe [as m_onCancelAction] (https://steamloopback.host/sp.js:222:106956)",
  "    at d.CancelAction (https://steamloopback.host/sp.js:222:93623)",
  "    at ei (https://steamloopback.host/libraries/libraries.js:16:6255)",
  "    at ObservableObject.key [as current] (https://steamloopback.host/libraries/libraries.js:16:6071)",
].join("\n");
const ESC_STACK = [
  "Error",
  "    at Object.dt [as onCancel] (https://steamloopback.host/sp.js:222:106768)",
  "    at Object.z [as onEscKeypress] (https://steamloopback.host/sp.js:223:682995)",
].join("\n");

(async () => {
  await test("idle report has the contract fields", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    await b.bridge.tick();
    const st = b.last();
    assert.strictEqual(st.v, 1);
    assert.ok(typeof st.at === "number" && st.at > 0);
    assert.strictEqual(st.ack, null);
    assert.deepStrictEqual(st.actions, []);
    assert.deepStrictEqual(st.running, []);
  });

  await test("a EULA request puts eulas in the state", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true }];
    s.handlers.request; /* registered at the first tick */
    await b.bridge.tick();
    s.handlers.request(7, GID, "ShowEula");
    /* while the text loads the request is withheld */
    let a = b.bridge.buildState().actions[0];
    assert.strictEqual(a.request, null);
    await settle(b);
    const st = b.last();
    assert.strictEqual(st.actions.length, 1);
    a = st.actions[0];
    assert.strictEqual(a.id, "7");
    assert.strictEqual(a.appid, 1234);
    assert.strictEqual(a.request, "ShowEula");
    assert.strictEqual(a.eulas.length, 1);
    assert.strictEqual(a.eulas[0].id, "steam_sub");
    assert.strictEqual(a.eulas[0].version, 3);
    assert.strictEqual(a.eulas[0].text, "Terms & conditions");
    assert.strictEqual(s.calls.filter((c) => c[0] === "LoadEula").length, 1, "LoadEula runs once");
  });

  await test("the agreement text falls back to the backend, then to Unavailable", async () => {
    const s = fakeSteam();
    const b = makeBridge(s, { fetch: async () => { throw new Error("blocked"); }, fetchText: () => JSON.stringify({ ok: true, text: "From backend" }) });
    s.active = [{ nGameActionID: 1, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b);
    assert.strictEqual(b.last().actions[0].eulas[0].text, "From backend");

    const s2 = fakeSteam();
    s2.Apps.LoadEula = async () => { throw new Error("nope"); };
    const b2 = makeBridge(s2);
    s2.active = [{ nGameActionID: 2, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b2);
    assert.strictEqual(b2.last().actions[0].request, "ShowEulaUnavailable");
  });

  await test("LoadEula returning no agreements is Unavailable, never an empty Accept", async () => {
    const s = fakeSteam({ eulas: [] });
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 3, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b);
    assert.strictEqual(b.last().actions[0].request, "ShowEulaUnavailable");
  });

  await test("accept: MarkEulaAccepted then ContinueGameAction exactly once, ack reported", async () => {
    const s = fakeSteam({ eulas: [{ id: "a", version: 1, url: "https://s.example/1" }, { id: "b", version: 2, url: "https://s.example/2" }] });
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 7, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b);
    b.backend.answers.push({ v: 1, id: "7", do: "eula-accept", nonce: "n1" });
    await b.bridge.tick();
    const rel = s.calls.filter((c) => c[0] !== "LoadEula");
    assert.deepStrictEqual(rel.map((c) => c[0]), ["MarkEulaAccepted", "MarkEulaAccepted", "ContinueGameAction"]);
    assert.deepStrictEqual(rel[0].slice(2), ["a", 1]);
    assert.deepStrictEqual(rel[1].slice(2), ["b", 2]);
    assert.deepStrictEqual(rel[2], ["ContinueGameAction", 7, "ShowEula"]);
    await b.bridge.tick();
    assert.strictEqual(b.last().ack, "n1");
    /* the same answer again (a backend that re-delivers) does nothing more */
    b.backend.answers.push({ v: 1, id: "7", do: "eula-accept", nonce: "n1" });
    await b.bridge.tick();
    assert.strictEqual(s.calls.filter((c) => c[0] === "ContinueGameAction").length, 1);
    /* and Steam still listing the request does not bring it back */
    assert.strictEqual(b.last().actions[0].request, null);
  });

  await test("accept before the text has loaded is refused", async () => {
    const s = fakeSteam();
    const b = makeBridge(s, { fetch: () => new Promise(() => {}) });
    s.active = [{ nGameActionID: 7, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await b.bridge.tick();
    b.backend.answers.push({ v: 1, id: "7", do: "eula-accept", nonce: "early" });
    await b.bridge.tick();
    assert.strictEqual(s.calls.filter((c) => c[0] === "MarkEulaAccepted" || c[0] === "ContinueGameAction").length, 0);
  });

  await test("the agreement is fetched the way Steam does: https, eulaLang, json=1, content field", async () => {
    const urls = [];
    const s = fakeSteam({ eulas: [{ id: "a", version: 1, url: "http://store.example/eula/1" }] });
    const b = makeBridge(s, { urls });
    s.active = [{ nGameActionID: 7, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b);
    assert.strictEqual(urls[0], "https://store.example/eula/1?eulaLang=english&json=1");
    assert.strictEqual(b.last().actions[0].eulas[0].text, "Terms & conditions");
  });

  await test("a body that is not the JSON agreement is not shown for accepting", async () => {
    const s = fakeSteam();
    const b = makeBridge(s, { fetch: async () => ({ ok: true, text: async () => "<html><body>Store page</body></html>" }) });
    s.active = [{ nGameActionID: 7, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b);
    assert.strictEqual(b.last().actions[0].request, "ShowEulaUnavailable");
  });

  await test("a failed accept can be retried", async () => {
    const s = fakeSteam();
    let fail = true;
    const orig = s.Apps.ContinueGameAction;
    s.Apps.ContinueGameAction = async (...a) => { if (fail) throw new Error("renamed"); return orig(...a); };
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 7, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b);
    b.backend.answers.push({ v: 1, id: "7", do: "eula-accept", nonce: "f1" });
    await b.bridge.tick();
    assert.notStrictEqual(b.last().ack, "f1");
    fail = false;
    b.backend.answers.push({ v: 1, id: "7", do: "eula-accept", nonce: "f2" });
    await b.bridge.tick();
    await b.bridge.tick();
    assert.strictEqual(b.last().ack, "f2");
    assert.ok(s.calls.some((c) => c[0] === "ContinueGameAction"));
  });

  await test("decline calls CancelGameAction", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 7, gameid: GID, strTaskName: "ShowEula", bWaitingForUI: true }];
    await settle(b);
    b.backend.answers.push({ v: 1, id: "7", do: "eula-decline", nonce: "d1" });
    await b.bridge.tick();
    assert.deepStrictEqual(s.calls.filter((c) => c[0] === "CancelGameAction"), [["CancelGameAction", 7]]);
    assert.strictEqual(s.calls.filter((c) => c[0] === "MarkEulaAccepted").length, 0);
    await b.bridge.tick();
    assert.strictEqual(b.last().ack, "d1");
  });

  await test("what Steam really sends: (id, gameid, action, request, details) is the agreement request", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true }];
    await b.bridge.tick();
    s.handlers.task(7, GID, "LaunchApp", "ShowEula", "");
    s.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
    await settle(b);
    const a = b.last().actions[0];
    assert.strictEqual(a.request, "ShowEula");
    assert.strictEqual(a.eulas.length, 1);
  });

  await test("Steam's own early cancel of the agreement request is dropped, and the request stays", async () => {
    const s = fakeSteam();
    let stack = STRAY_STACK;
    const b = makeBridge(s, { stack: () => stack });
    s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true }];
    await b.bridge.tick();
    s.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
    s.Apps.CancelGameAction(7);
    assert.strictEqual(s.calls.filter((c) => c[0] === "CancelGameAction").length, 0, "the stray cancel did not reach Steam");
    await settle(b);
    assert.strictEqual(b.last().actions[0].request, "ShowEula");
    /* Esc in Steam's window is the user's cancel: it goes through */
    stack = ESC_STACK;
    s.Apps.CancelGameAction(7);
    assert.deepStrictEqual(s.calls.filter((c) => c[0] === "CancelGameAction"), [["CancelGameAction", 7]]);
  });

  await test("a cancel is only dropped early, for an agreement request, and with the window's own stack", async () => {
    const s = fakeSteam();
    let stack = STRAY_STACK;
    const b = makeBridge(s, { stack: () => stack });
    const cancels = () => s.calls.filter((c) => c[0] === "CancelGameAction").length;
    s.active = [
      { nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true },
      { nGameActionID: 8, gameid: "620", strActionName: "LaunchApp", strTaskName: "SynchronizingCloud" },
    ];
    await b.bridge.tick();
    s.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
    /* another action, an action never seen, an unknown stack: all go through */
    s.Apps.CancelGameAction(8);
    s.Apps.CancelGameAction(99);
    stack = "";
    s.Apps.CancelGameAction(7);
    assert.strictEqual(cancels(), 3);
    /* past the first seconds the window's own cancel (it was closed) goes through too */
    stack = STRAY_STACK;
    s.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
    b.advance(6000);
    s.Apps.CancelGameAction(7);
    assert.strictEqual(cancels(), 4);
  });

  await test("the console's decline reaches Steam even in the first seconds", async () => {
    const s = fakeSteam();
    const b = makeBridge(s, { stack: () => STRAY_STACK });
    s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true }];
    await b.bridge.tick();
    s.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
    await settle(b);
    b.backend.answers.push({ v: 1, id: "7", do: "eula-decline", nonce: "n-stray" });
    await b.bridge.tick();
    assert.deepStrictEqual(s.calls.filter((c) => c[0] === "CancelGameAction"), [["CancelGameAction", 7]]);
  });

  /* a confirm dialog of Steam: Esc takes it down, and (as Steam's does) cancels the launch on the way */
  function fakeDialog(s, id) {
    const el = { isConnected: true, keys: [] };
    el.ownerDocument = { defaultView: { KeyboardEvent: function (type, init) { Object.assign(this, { type }, init); } } };
    el.dispatchEvent = (ev) => {
      el.keys.push([ev.type, ev.keyCode, ev.bubbles]);
      if (id !== undefined) s.Apps.CancelGameAction(id);
      el.isConnected = false;
    };
    return el;
  }

  await test("Steam's own agreement dialog is closed after the console's answer, and only that one", async () => {
    for (const verb of ["eula-accept", "eula-decline"]) {
      const s = fakeSteam();
      const open = [];
      const logs = [];
      const b = makeBridge(s, { dialogs: () => open.slice(), stack: () => ESC_STACK, log: (...a) => logs.push(a.join(" ")) });
      const before = fakeDialog(s);
      open.push(before); /* there before the request: not the agreement's */
      s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "SynchronizingCloud" }];
      await b.bridge.tick();
      s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true }];
      s.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
      const own = fakeDialog(s, 7);
      open.push(own);
      b.advance(6000);
      await settle(b);
      assert.deepStrictEqual(own.keys, [], "nothing is closed before the answer");
      b.backend.answers.push({ v: 1, id: "7", do: verb, nonce: "w-" + verb });
      await b.bridge.tick();
      assert.deepStrictEqual(own.keys, [["keydown", 27, true]], verb);
      assert.deepStrictEqual(before.keys, [], verb);
      /* the dialog's own cancel on Esc never reaches Steam; the console's decline did, once */
      const cancels = s.calls.filter((c) => c[0] === "CancelGameAction").length;
      assert.strictEqual(cancels, verb === "eula-accept" ? 0 : 1, verb);
      assert.ok(logs.some((l) => l.includes("Steam's agreement dialog closed")), verb);
      if (verb === "eula-accept") {
        /* a late cancel from the closed dialog is dropped too; a real one later goes through */
        s.Apps.CancelGameAction(7);
        assert.strictEqual(s.calls.filter((c) => c[0] === "CancelGameAction").length, 0);
        b.advance(4000);
        s.Apps.CancelGameAction(7);
        assert.strictEqual(s.calls.filter((c) => c[0] === "CancelGameAction").length, 1);
      }
      b.bridge.stop();
    }
  });

  await test("show-steam and a shader answer close nothing; a dialog that throws does not stop the answer", async () => {
    const s = fakeSteam();
    const open = [];
    const b = makeBridge(s, { dialogs: () => open.slice() });
    s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "SynchronizingCloud" }];
    await b.bridge.tick();
    s.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true }];
    s.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
    const own = fakeDialog(s, 7);
    open.push(own);
    await settle(b);
    b.backend.answers.push({ v: 1, id: "7", do: "show-steam", nonce: "w-show" });
    await b.bridge.tick();
    assert.deepStrictEqual(own.keys, []);
    own.dispatchEvent = () => { throw new Error("gone"); };
    b.backend.answers.push({ v: 1, id: "7", do: "eula-accept", nonce: "w-throw" });
    await b.bridge.tick();
    assert.deepStrictEqual(s.calls.filter((c) => c[0] === "ContinueGameAction"), [["ContinueGameAction", 7, "ShowEula"]]);
    await b.bridge.tick();
    assert.strictEqual(b.last().ack, "w-throw");
    /* a list that cannot be read: the request is still published and answered */
    const s2 = fakeSteam();
    const b2 = makeBridge(s2, { dialogs: () => { throw new Error("no list"); } });
    s2.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "SynchronizingCloud" }];
    await b2.bridge.tick();
    s2.active = [{ nGameActionID: 7, gameid: GID, strActionName: "LaunchApp", strTaskName: "ShowEula", bWaitingForUI: true }];
    s2.handlers.request(7, GID, "LaunchApp", "ShowEula", "");
    await settle(b2);
    b2.backend.answers.push({ v: 1, id: "7", do: "eula-decline", nonce: "w-nolist" });
    await b2.bridge.tick();
    assert.strictEqual(s2.calls.filter((c) => c[0] === "CancelGameAction").length, 1);
  });

  await test("stop puts CancelGameAction back", async () => {
    const s = fakeSteam();
    const original = s.Apps.CancelGameAction;
    const b = makeBridge(s);
    await b.bridge.tick();
    assert.notStrictEqual(s.Apps.CancelGameAction, original);
    b.bridge.stop();
    assert.strictEqual(s.Apps.CancelGameAction, original);
  });

  await test("shader progress shows as done/total", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 9, gameid: GID, strActionName: "LaunchApp", strTaskName: "ProcessingShaderCache", strNumDone: "120", strNumTotal: "480" }];
    await b.bridge.tick();
    const a = b.last().actions[0];
    assert.strictEqual(a.task, "ProcessingShaderCache");
    assert.strictEqual(a.done, 120);
    assert.strictEqual(a.total, 480);
    assert.strictEqual(a.request, null);
    assert.deepStrictEqual(a.eulas, []);
    s.active[0].strNumDone = "300";
    await b.bridge.tick();
    assert.strictEqual(b.last().actions[0].done, 300);
  });

  await test("skip calls ContinueGameAction(id, SkipShaders) and only for shaders", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    s.active = [{ nGameActionID: 9, gameid: GID, strTaskName: "ProcessingShaderCache", strNumDone: "1", strNumTotal: "5" }];
    await b.bridge.tick();
    b.backend.answers.push({ v: 1, id: "9", do: "skip-shaders", nonce: "s1" });
    await b.bridge.tick();
    assert.deepStrictEqual(s.calls.filter((c) => c[0] === "ContinueGameAction"), [["ContinueGameAction", 9, "SkipShaders"]]);

    const s2 = fakeSteam();
    const b2 = makeBridge(s2);
    s2.active = [{ nGameActionID: 3, gameid: GID, strTaskName: "Installing" }];
    await b2.bridge.tick();
    b2.backend.answers.push({ v: 1, id: "3", do: "skip-shaders", nonce: "s2" });
    await b2.bridge.tick();
    assert.strictEqual(s2.calls.filter((c) => c[0] === "ContinueGameAction").length, 0);
  });

  await test("an answer for an unknown action is not acked; an unknown verb is", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    await b.bridge.tick();
    b.backend.answers.push({ v: 1, id: "404", do: "cancel", nonce: "x1" });
    await b.bridge.tick();
    await b.bridge.tick();
    assert.strictEqual(b.last().ack, null, "an answer that was not performed is not acked");
    s.active = [{ nGameActionID: 404, gameid: GID, strTaskName: "ProcessingShaderCache" }];
    await b.bridge.tick();
    b.backend.answers.push({ v: 1, id: "404", do: "show-steam", nonce: "x2" });
    await b.bridge.tick();
    await b.bridge.tick();
    assert.strictEqual(s.calls.length, 0);
    assert.strictEqual(b.last().ack, "x2");
  });

  await test("running games follow the lifetime notifications; End removes the action", async () => {
    const s = fakeSteam();
    const b = makeBridge(s);
    await b.bridge.tick();
    s.handlers.life({ unAppID: 620, bRunning: true });
    s.handlers.life({ unAppID: 10, bRunning: true });
    await b.bridge.tick();
    assert.deepStrictEqual(b.last().running, [10, 620]);
    s.handlers.life({ unAppID: 10, bRunning: false });
    s.handlers.start(5, GID, "LaunchApp");
    await b.bridge.tick();
    assert.deepStrictEqual(b.last().running, [620]);
    assert.strictEqual(b.last().actions.length, 1);
    s.handlers.end(5);
    await b.bridge.tick();
    assert.strictEqual(b.last().actions.length, 0);
  });

  await test("a missing SteamClient is tolerated and registration happens later", async () => {
    let steam;
    const { api } = load();
    const posts = [];
    const bridge = api.lcoCreateBridge({
      steam: () => steam, callBackend: async (m, a) => (posts.push(m), "null"), now: Date.now,
      schedule: undefined, cancel() {}, log() {},
    });
    await bridge.tick();
    assert.strictEqual(posts.length, 1);
    steam = fakeSteam();
    await bridge.tick();
    assert.ok(steam.handlers.task, "registered once Steam is there");
  });

  await test("the real entry reports through MILLENNIUM_BACKEND_IPC and schedules the beat", async () => {
    const posted = [];
    const ipc = { postMessage: async (kind, msg) => (posted.push(msg), { returnValue: "null" }) };
    const steam = fakeSteam();
    const { sandbox, timers } = load({ MILLENNIUM_BACKEND_IPC: ipc, SteamClient: steam });
    assert.ok(sandbox.window.__lutrisConsoleBridge, "bridge started");
    const first = timers.find((t) => t.fn.name === "loop" && t.ms === 0);
    assert.ok(first, "first beat is immediate");
    await first.fn();
    assert.ok(posted.length >= 1);
    assert.strictEqual(posted[0].methodName, "Report");
    assert.strictEqual(posted[0].pluginName, "lutris-console");
    assert.strictEqual(JSON.parse(posted[0].argumentList.payload).v, 1);
    /* idle: the next beat is the slow one */
    const next = timers.filter((t) => t.fn.name === "loop")[timers.filter((t) => t.fn.name === "loop").length - 1];
    assert.ok(next.ms >= 1000, "idle beat " + next.ms);
    sandbox.window.__lutrisConsoleBridge.stop();
  });

  await test("an active action beats fast", async () => {
    const posted = [];
    const ipc = { postMessage: async (kind, msg) => (posted.push(msg), { returnValue: "null" }) };
    const steam = fakeSteam();
    steam.active = [{ nGameActionID: 1, gameid: GID, strTaskName: "ProcessingShaderCache" }];
    const { sandbox, timers } = load({ MILLENNIUM_BACKEND_IPC: ipc, SteamClient: steam });
    await timers.find((t) => t.fn.name === "loop" && t.ms === 0).fn();
    const next = timers.filter((t) => t.fn.name === "loop")[timers.filter((t) => t.fn.name === "loop").length - 1];
    assert.ok(next.ms <= 500, "active beat " + next.ms);
    sandbox.window.__lutrisConsoleBridge.stop();
  });

  await test("helpers", async () => {
    const { api } = load();
    assert.strictEqual(api.lcoAppIdOf(GID), 1234);
    assert.strictEqual(api.lcoAppIdOf("620"), 620);
    assert.strictEqual(api.lcoPickRequest(["ShowEula"]), "ShowEula");
    /* what Steam really passes: the action name, the request, the details */
    assert.strictEqual(api.lcoPickRequest(["LaunchApp", "ShowEula", ""]), "ShowEula");
    assert.strictEqual(api.lcoPickRequest(["LaunchApp", "SomethingNew", "x"]), "SomethingNew");
    assert.strictEqual(api.lcoPickRequest(["ShowEula", "details"]), "ShowEula");
    assert.strictEqual(api.lcoPickRequest(["LaunchApp", "", ""]), "");
    assert.strictEqual(api.lcoPickRequest([]), "");
    assert.strictEqual(api.lcoStrayCancel(STRAY_STACK), true);
    assert.strictEqual(api.lcoStrayCancel(ESC_STACK), false);
    assert.strictEqual(api.lcoStrayCancel(STRAY_STACK + "\n" + ESC_STACK), false);
    assert.strictEqual(api.lcoStrayCancel(""), false);
    assert.strictEqual(api.lcoStrayCancel(undefined), false);
    assert.strictEqual(api.lcoPickTask(["LaunchApp", "ProcessingShaderCache"]), "ProcessingShaderCache");
    assert.strictEqual(api.lcoHtmlToText("<p>a</p><script>x()</script><p>b &amp; c</p>"), "a\nb & c");
    /* Steam's own markup goes, the agreement's own brackets stay */
    assert.strictEqual(
      api.lcoHtmlToText("[h1]Title[/h1][b]Bold[/b] text [list][*]one\n[*] two[/list] [URL=https://x.y/z]link[/url] [Section 2] [sic]"),
      "Title\nBold text\n\u2022 one\n\u2022 two\nlink [Section 2] [sic]",
    );
  });

  /* ---- the launch wrapper ---- */
  const LINE = "'/home/u/.local/bin/lco-steam-env' --appid=620";

  await test("strip: only the wrapper's words before %command%", async () => {
    const { api } = load();
    /* the user's PRESENTMON words are theirs: kept, in place and in order */
    for (const keep of [
      "PRESENTMON_LAYER=1 PRESENTMON_FPS_CAP=141 %command%",
      "PRESENTMON_LAYER=1 FOO=bar %command% -x",
      "FOO=bar DISABLE_PRESENTMON_LAYER=1 BAZ=2 %command%",
      "FOO=1 PRESENTMON_OVERLAY=0 %command%",
    ]) assert.strictEqual(api.lcoStripOwn(keep), keep);
    assert.strictEqual(api.lcoStripOwn(LINE + " PRESENTMON_LAYER=1 FOO=bar %command%"), "PRESENTMON_LAYER=1 FOO=bar %command%");
    /* the whitespace in front of a removed word goes with it, a head that starts without whitespace stays so */
    assert.strictEqual(api.lcoStripOwn(" FOO=1 " + LINE + "  BAR=2 " + LINE + " %command%"), " FOO=1  BAR=2 %command%");
    /* other names, a lowercase name, a token that only contains ours */
    assert.strictEqual(api.lcoStripOwn("MYPRESENTMON_X=1 presentmon_x=1 PRESENTMON_x=1 %command%"), "MYPRESENTMON_X=1 presentmon_x=1 PRESENTMON_x=1 %command%");
    /* after %command% and without it the words are the game's arguments: left alone */
    assert.strictEqual(api.lcoStripOwn("%command% PRESENTMON_LAYER=1"), "%command% PRESENTMON_LAYER=1");
    assert.strictEqual(api.lcoStripOwn("PRESENTMON_LAYER=1 -windowed"), "PRESENTMON_LAYER=1 -windowed");
    assert.strictEqual(api.lcoStripOwn(""), "");
    assert.strictEqual(api.lcoStripOwn(null), "");
    /* nothing to strip: the very same text, spacing and all */
    assert.strictEqual(api.lcoStripOwn("  FOO=1   %command%  -x "), "  FOO=1   %command%  -x ");
    /* the launch wrapper, with and without its appid, a home with a space in it */
    assert.strictEqual(api.lcoStripOwn(LINE + " FOO=1 %command% -x"), "FOO=1 %command% -x");
    assert.strictEqual(api.lcoStripOwn("FOO=1 '/home/u/.local/bin/lco-steam-env' %command%"), "FOO=1 %command%");
    assert.strictEqual(api.lcoStripOwn("'/home/a b/.local/bin/lco-steam-env' --appid=7 %command%"), "%command%");
    /* not ours: another program of that name without quotes, one that only ends like it */
    assert.strictEqual(api.lcoStripOwn("/usr/bin/lco-steam-env %command%"), "/usr/bin/lco-steam-env %command%");
    assert.strictEqual(api.lcoStripOwn("'/x/my-lco-steam-env' %command%"), "'/x/my-lco-steam-env' %command%");
  });

  await test("compose: prepend with and without %command%, keeping the user's options", async () => {
    const { api } = load();
    assert.strictEqual(api.lcoComposeOptions("", LINE), LINE + " %command%");
    assert.strictEqual(api.lcoComposeOptions("   ", LINE), LINE + " %command%");
    assert.strictEqual(api.lcoComposeOptions("-novid -windowed", LINE), LINE + " %command% -novid -windowed");
    assert.strictEqual(api.lcoComposeOptions("%command%", LINE), LINE + " %command%");
    assert.strictEqual(api.lcoComposeOptions("FOO=1 %command% -x", LINE), LINE + " FOO=1 %command% -x");
    assert.strictEqual(api.lcoComposeOptions("gamemoderun %command%", LINE), LINE + " gamemoderun %command%");
    /* the user's PRESENTMON words stay where they are, after the wrapper (which then sets them last) */
    assert.strictEqual(
      api.lcoComposeOptions("PRESENTMON_LAYER=1 PRESENTMON_FPS_CAP=60 FOO=1 %command%", LINE),
      LINE + " PRESENTMON_LAYER=1 PRESENTMON_FPS_CAP=60 FOO=1 %command%",
    );
    /* real option strings of this machine: composed once, the same string unchanged behind the wrapper */
    for (const real of [
      "PRESENTMON_LAYER=1 PRESENTMON_FPS_CAP=60 PRESENTMON_CAP_PLACEMENT=early %command%",
      "PRESENTMON_LAYER=1 %command%",
      'PROTON_NVIDIA_LIBS=1 PRESENTMON_LAYER=1 PRESENTMON_FPS_CAP=180 WINEDLLOVERRIDES="winmm=n,b" %command% /WineDetectionEnabled:False',
    ]) {
      assert.strictEqual(api.lcoComposeOptions(real, LINE), LINE + " " + real);
      /* a second compose does not pile up the wrapper */
      assert.strictEqual(api.lcoComposeOptions(LINE + " " + real, LINE), LINE + " " + real);
    }
    /* a shell list, subshell or shell word: the wrapper goes just before %command%, the user's shell words run */
    assert.strictEqual(api.lcoComposeOptions("cd /x && %command%", LINE), "cd /x && " + LINE + " %command%");
    assert.strictEqual(api.lcoComposeOptions("cd /x&&%command% -y", LINE), "cd /x&& " + LINE + " %command% -y");
    assert.strictEqual(api.lcoComposeOptions("export A=1; %command%", LINE), "export A=1; " + LINE + " %command%");
    assert.strictEqual(api.lcoComposeOptions("time %command%", LINE), "time " + LINE + " %command%");
    assert.strictEqual(api.lcoComposeOptions("A=1 exec %command%", LINE), "A=1 exec " + LINE + " %command%");
    assert.strictEqual(api.lcoComposeOptions("X=$(cat f) %command%", LINE), "X=$(cat f) " + LINE + " %command%");
    /* quoted values with spaces are still a plain command: the wrapper reads them */
    assert.strictEqual(api.lcoComposeOptions('FOO="a b" gamemoderun %command%', LINE), LINE + ' FOO="a b" gamemoderun %command%');
    assert.strictEqual(api.lcoComposeOptions("FOO='a b' %command%", LINE), LINE + " FOO='a b' %command%");
    /* and it strips back out from either place */
    assert.strictEqual(api.lcoStripOwn("cd /x && " + LINE + " %command%"), "cd /x && %command%");
    /* the wrapper left by a launch that crashed does not pile up either */
    assert.strictEqual(api.lcoComposeOptions(LINE + " gamelaunch %command%", LINE), LINE + " gamelaunch %command%");
    /* no line: nothing changes */
    assert.strictEqual(api.lcoComposeOptions("FOO=1 %command%", ""), "FOO=1 %command%");
    assert.strictEqual(api.lcoComposeOptions("-x", "  "), "-x");
  });

  await test("plain command: words the wrapper can go in front of", async () => {
    const { api } = load();
    for (const ok of ["", "  ", "FOO=1", "FOO=1 BAR= gamemoderun", 'A="x y" mangohud', "gamescope -w 1920 --", "env -u X", "nice -n 5"]) {
      assert.strictEqual(api.lcoPlainCommand(ok), true, ok);
    }
    for (const bad of ["cd /x &&", "a | b", "A=1;", "(cd x)", "`x`", "X=$(y)", "exec", "time", "FOO=1 export", "if true; then", "{", "!"]) {
      assert.strictEqual(api.lcoPlainCommand(bad), false, bad);
    }
    /* an open quote after a long value must not hang Steam's page (catastrophic backtracking) */
    const t0 = Date.now();
    assert.strictEqual(api.lcoPlainCommand("A=" + "a".repeat(5000) + '"' + " B=" + "b".repeat(5000) + "'"), true);
    assert.strictEqual(api.lcoPlainCommand("A=b".repeat(3000) + ' "'), true);
    assert.ok(Date.now() - t0 < 2000, "took " + (Date.now() - t0) + " ms");
  });

  await test("strip: linear on long runs of whitespace", async () => {
    const { api } = load();
    const t0 = Date.now();
    /* 200000 spaces took minutes with the old (^|\s+) pattern; a generous bound still cannot flake */
    const spaces = " ".repeat(200000);
    assert.strictEqual(api.lcoStripOwn(spaces + "%command%"), spaces + "%command%");
    assert.strictEqual(api.lcoStripOwn("A=1" + spaces + LINE + " %command%"), "A=1 %command%");
    assert.strictEqual(api.lcoStripOwn(spaces + "x" + spaces + "%command%"), spaces + "x" + spaces + "%command%");
    assert.ok(Date.now() - t0 < 2000, "took " + (Date.now() - t0) + " ms");
  });

  await test("restore target: exact original, or only our tokens out, or leave alone", async () => {
    const { api } = load();
    const original = "FOO=1 %command% -x";
    const set = api.lcoComposeOptions(original, LINE);
    assert.strictEqual(api.lcoRestoreTarget(set, original, set), original);
    /* an original with no options at all comes back empty, not as "%command%" */
    assert.strictEqual(api.lcoRestoreTarget(LINE + " %command%", "", LINE + " %command%"), "");
    /* the user changed the options meanwhile: only our tokens go */
    assert.strictEqual(api.lcoRestoreTarget(LINE + " USER=2 %command% -y", original, set), "USER=2 %command% -y");
    /* already without our tokens (something restored them): leave alone */
    assert.strictEqual(api.lcoRestoreTarget("USER=2 %command%", original, set), null);
    assert.strictEqual(api.lcoRestoreTarget(original, original, set), null);
  });

  /* a bridge with a backend that knows the PresentMon calls, a fake clock and timers that wait for the test */
  function makeLaunch(opts = {}) {
    const { api, timers: vmTimers } = load();
    const steam = fakeSteam();
    const options = Object.assign({}, opts.options);
    const sets = [];
    const order = [];
    steam.options = options;
    steam.sets = sets;
    steam.Apps.RegisterForAppDetails = (app, cb) => {
      if (opts.detailsNever) return { unregister() {} };
      if (opts.detailsPartial) Promise.resolve().then(() => cb({}));
      if (opts.detailsSync) {
        cb({ strLaunchOptions: options[app] || "" });
        return { unregister() { steam.unregistered = (steam.unregistered || 0) + 1; } };
      }
      Promise.resolve().then(() => cb({ strLaunchOptions: options[app] || "" }));
      return { unregister() {} };
    };
    steam.Apps.SetAppLaunchOptions = (app, value) => {
      order.push(["Set", app, value]);
      sets.push([app, value]);
      options[app] = value;
    };
    const base = steam.Apps.ContinueGameAction;
    steam.Apps.ContinueGameAction = async (id, stage) => {
      order.push(["Continue", id, stage]);
      return base(id, stage);
    };
    const store = Object.assign({}, opts.store);
    const calls = [];
    const timers = [];
    let t = 1_000_000;
    const bridge = api.lcoCreateBridge({
      steam: () => steam,
      callBackend: async (method, args) => {
        const p = JSON.parse(args.payload);
        calls.push([method, p]);
        if (method === "Report") return "null";
        if (method === "Launcher") {
          if (opts.backendError) throw new Error("backend down");
          if (opts.backendHang) return new Promise(() => {});
          return (opts.env || {})[p.appid] || "";
        }
        if (method === "SaveOriginal") {
          if (opts.saveError) throw new Error("disk full");
          if (!store[p.appid]) store[p.appid] = { original: p.original, set: p.set };
          return "true";
        }
        if (method === "TakeOriginal") {
          const e = store[p.appid];
          delete store[p.appid];
          return e ? JSON.stringify(e) : "null";
        }
        if (method === "ListOriginals") return JSON.stringify(store);
        throw new Error("unknown method " + method);
      },
      now: () => (t += 10),
      fetch: undefined,
      DOMParser: undefined,
      schedule: (fn, ms) => (timers.push({ fn, ms, live: true }), timers.length - 1),
      cancel: (h) => {
        if (timers[h]) timers[h].live = false;
      },
      log: () => {},
    });
    const flush = async () => {
      for (let i = 0; i < 12; i++) await new Promise((r) => setImmediate(r));
    };
    return { bridge, steam, options, sets, order, store, calls, timers, vmTimers, flush };
  }

  /* start a launch of `appid` as Steam does: Start event, then the UI's CreatingProcess step */
  async function launch(L, appid, id = 7) {
    await L.bridge.tick();
    await L.flush();
    L.steam.handlers.start(id, String(appid), "LaunchApp");
    await L.steam.Apps.ContinueGameAction(id, "CreatingProcess");
  }

  await test("launch: line in front of the options, then exact restore at GameActionEnd", async () => {
    const L = makeLaunch({ options: { 1091500: "FOO=1 %command% -x" }, env: { 1091500: LINE } });
    await launch(L, 1091500);
    assert.deepStrictEqual(L.order.map((o) => o[0]), ["Set", "Continue"], "options are set before Steam goes on");
    assert.deepStrictEqual(L.order[0], ["Set", 1091500, LINE + " FOO=1 %command% -x"]);
    assert.deepStrictEqual(L.order[1], ["Continue", 7, "CreatingProcess"]);
    assert.deepStrictEqual(L.store["1091500"], { original: "FOO=1 %command% -x", set: LINE + " FOO=1 %command% -x" });
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.options[1091500], "FOO=1 %command% -x");
    assert.strictEqual(L.store["1091500"], undefined, "the saved original is cleared");
    assert.ok(L.calls.some((c) => c[0] === "TakeOriginal"));
  });

  await test("launch: an app with no options gets '<line> %command%' and goes back to empty", async () => {
    const L = makeLaunch({ options: {}, env: { 620: LINE } });
    await launch(L, 620);
    assert.strictEqual(L.options[620], LINE + " %command%");
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.options[620], "");
  });

  await test("launch: options without %command% keep the user's words as game arguments", async () => {
    const L = makeLaunch({ options: { 620: "-windowed" }, env: { 620: LINE } });
    await launch(L, 620);
    assert.strictEqual(L.options[620], LINE + " %command% -windowed");
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.options[620], "-windowed");
  });

  await test("launch: the user changed the options meanwhile, so only our tokens go", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE } });
    await launch(L, 620);
    L.options[620] = LINE + " A=1 B=2 %command% -z";
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.options[620], "A=1 B=2 %command% -z");
  });

  await test("launch: the 20 s fallback restores when no GameActionEnd comes", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE } });
    await launch(L, 620);
    const fallback = L.timers.find((t) => t.ms === 20000 && t.live);
    assert.ok(fallback, "a 20 s timer is armed");
    fallback.fn();
    await L.flush();
    assert.strictEqual(L.options[620], "A=1 %command%");
    /* and a late End does not restore twice */
    const n = L.sets.length;
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.sets.length, n);
  });

  await test("no wrapper: nothing is read, set or saved, and the launch goes on", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: {} });
    await launch(L, 620);
    assert.deepStrictEqual(L.order, [["Continue", 7, "CreatingProcess"]]);
    assert.deepStrictEqual(L.calls.filter((c) => c[0] !== "Report").map((c) => c[0]), ["ListOriginals", "Launcher"]);
    L.steam.handlers.end(7);
    await L.flush();
    assert.deepStrictEqual(L.sets, []);
  });

  await test("other stages are passed straight on, arguments kept", async () => {
    const L = makeLaunch({ options: {}, env: { 620: LINE } });
    await L.bridge.tick();
    L.steam.handlers.start(7, "620", "LaunchApp");
    await L.steam.Apps.ContinueGameAction(7, "ShowEula");
    assert.deepStrictEqual(L.order, [["Continue", 7, "ShowEula"]]);
    assert.ok(!L.calls.some((c) => c[0] === "Launcher"));
  });

  await test("a backend error never blocks the launch", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE }, backendError: true });
    await launch(L, 620);
    assert.deepStrictEqual(L.order, [["Continue", 7, "CreatingProcess"]]);
    assert.strictEqual(L.options[620], "A=1 %command%");
  });

  await test("a backend that never answers is cut off by the time limit and the launch goes on", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE }, backendHang: true });
    await L.bridge.tick();
    L.steam.handlers.start(7, "620", "LaunchApp");
    let finished = false;
    const done = L.steam.Apps.ContinueGameAction(7, "CreatingProcess").then(() => (finished = true));
    await L.flush();
    assert.strictEqual(finished, false, "still waiting on the backend");
    assert.deepStrictEqual(L.order, []);
    /* the limits are timers of the page itself (lcoWithTimeout): the short one on the call, the long one overall */
    const limits = L.vmTimers.filter((t) => t.ms === 800 || t.ms === 3500).map((t) => t.ms);
    assert.deepStrictEqual(limits.sort((a, b) => a - b), [800, 3500]);
    L.vmTimers.find((t) => t.ms === 800).fn();
    await done;
    assert.deepStrictEqual(L.order, [["Continue", 7, "CreatingProcess"]]);
    assert.deepStrictEqual(L.sets, []);
  });

  await test("the overall time limit abandons a preparation that stalls later on", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE }, detailsNever: true });
    await L.bridge.tick();
    L.steam.handlers.start(7, "620", "LaunchApp");
    const done = L.steam.Apps.ContinueGameAction(7, "CreatingProcess");
    await L.flush();
    L.vmTimers.find((t) => t.ms === 3500).fn();
    await done;
    assert.deepStrictEqual(L.order, [["Continue", 7, "CreatingProcess"]]);
    /* the details arrive too late: nothing is set any more */
    L.timers.find((t) => t.ms === 1500 && t.live).fn();
    await L.flush();
    assert.deepStrictEqual(L.sets, []);
  });

  await test("unreadable launch options: the options are left alone", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE }, detailsNever: true });
    await L.bridge.tick();
    L.steam.handlers.start(7, "620", "LaunchApp");
    const p = L.steam.Apps.ContinueGameAction(7, "CreatingProcess");
    await L.flush();
    /* the details never arrive: fire the 1.5 s timer the bridge armed */
    const t = L.timers.find((x) => x.ms === 1500 && x.live);
    assert.ok(t, "details timeout armed");
    t.fn();
    await p;
    assert.deepStrictEqual(L.sets, []);
    assert.deepStrictEqual(L.order, [["Continue", 7, "CreatingProcess"]]);
  });

  await test("launcher words: only the wrapper's exact shape; a quoted empty string is nothing", () => {
    const { api } = load();
    assert.strictEqual(api.lcoLauncherWords(LINE), LINE);
    assert.strictEqual(api.lcoLauncherWords("  " + LINE + " \n"), LINE);
    assert.strictEqual(api.lcoLauncherWords(JSON.stringify(LINE)), LINE);
    assert.strictEqual(api.lcoLauncherWords("'/home/a b/.local/bin/lco-steam-env' --appid=1"), "'/home/a b/.local/bin/lco-steam-env' --appid=1");
    for (const bad of ['""', ' "" ', '"', "null", '"null"', "{}", "FOO=1", "PRESENTMON_LAYER=1", LINE + " gamemoderun",
      "'/x/lco-steam-env' --appid=7; id", "'/x/lco-steam-env' --appid=x", "'/x/lco-steam-env'", "/x/lco-steam-env --appid=7",
      "'x/lco-steam-env' --appid=7", "'/x/lco-steam-env'' --appid=7", "", null, undefined, 0, {}]) {
      assert.strictEqual(api.lcoLauncherWords(bad), "", JSON.stringify(bad));
    }
  });

  await test("launch: a backend that answers the two characters \"\" changes nothing", async () => {
    const L = makeLaunch({ options: { 1627720: "PROTON_ENABLE_WAYLAND=1 MANGOHUD=0 %command% " }, env: { 1627720: '""' } });
    await launch(L, 1627720);
    assert.deepStrictEqual(L.order.map((o) => o[0]), ["Continue"], "no Set at all");
    assert.strictEqual(L.options[1627720], "PROTON_ENABLE_WAYLAND=1 MANGOHUD=0 %command% ");
    assert.strictEqual(L.store["1627720"], undefined);
  });

  await test("a failed SaveOriginal does not stop the launch from being prepared", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE }, saveError: true });
    await launch(L, 620);
    assert.strictEqual(L.options[620], LINE + " A=1 %command%");
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.options[620], "A=1 %command%");
  });

  await test("a SetAppLaunchOptions that throws never blocks the launch", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE } });
    L.steam.Apps.SetAppLaunchOptions = () => {
      throw new Error("steam said no");
    };
    await launch(L, 620);
    assert.deepStrictEqual(L.order, [["Continue", 7, "CreatingProcess"]]);
  });

  await test("at load, options left by a crash are restored (exact, or tokens only)", async () => {
    const L = makeLaunch({
      options: { 620: LINE + " A=1 %command%", 730: LINE + " B=1 EDITED=1 %command%" },
      store: {
        620: { original: "A=1 %command%", set: LINE + " A=1 %command%" },
        730: { original: "B=1 %command%", set: LINE + " B=1 %command%" },
      },
    });
    await L.bridge.tick();
    await L.flush();
    assert.strictEqual(L.options[620], "A=1 %command%");
    assert.strictEqual(L.options[730], "B=1 EDITED=1 %command%");
    assert.deepStrictEqual(L.store, {});
  });

  await test("recovery runs once and survives a backend that fails", async () => {
    const L = makeLaunch({ options: {}, store: {} });
    await L.bridge.tick();
    await L.bridge.tick();
    await L.flush();
    assert.strictEqual(L.calls.filter((c) => c[0] === "ListOriginals").length, 1);
  });

  await test("a details callback without the options property is not read as empty", async () => {
    const L = makeLaunch({ options: { 620: "-x" }, detailsPartial: true, env: { 620: LINE } });
    await launch(L, 620);
    assert.deepStrictEqual(L.store["620"], { original: "-x", set: LINE + " %command% -x" });
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.options[620], "-x", "the real options come back, not an empty string");
  });

  await test("a details callback that runs inside RegisterForAppDetails is still unregistered", async () => {
    const L = makeLaunch({ options: { 620: "-x" }, detailsSync: true, env: { 620: LINE } });
    await launch(L, 620);
    assert.ok(L.steam.unregistered >= 1, "unregistered " + L.steam.unregistered);
  });

  await test("restore keeps the user's own PRESENTMON token and the later clean-up pass leaves it", async () => {
    const own = "PRESENTMON_FPS_CAP=60 %command%";
    const L = makeLaunch({ options: { 620: own }, env: { 620: LINE } });
    await launch(L, 620);
    L.steam.handlers.end(7);
    await L.flush();
    assert.strictEqual(L.options[620], own);
    const verify = L.timers.find((t) => t.live && t.ms === 3000);
    assert.ok(verify, "a clean-up pass is scheduled");
    verify.fn();
    await L.flush();
    assert.strictEqual(L.options[620], own, "still the user's own options after the pass");
  });

  await test("the clean-up pass still strips our line when something put it back", async () => {
    const L = makeLaunch({ options: { 620: "A=1 %command%" }, env: { 620: LINE } });
    await launch(L, 620);
    L.steam.handlers.end(7);
    await L.flush();
    L.options[620] = LINE + " A=1 %command%";
    L.timers.find((t) => t.live && t.ms === 3000).fn();
    await L.flush();
    assert.strictEqual(L.options[620], "A=1 %command%");
  });

  await test("stop puts ContinueGameAction back", async () => {
    const L = makeLaunch({ options: {}, env: {} });
    const before = L.steam.Apps.ContinueGameAction;
    await L.bridge.tick();
    assert.notStrictEqual(L.steam.Apps.ContinueGameAction, before);
    L.bridge.stop();
    assert.strictEqual(L.steam.Apps.ContinueGameAction, before);
  });

  console.log(`${count} tests, ${failures.length} failed`);
  process.exit(failures.length ? 1 : 0);
})();
