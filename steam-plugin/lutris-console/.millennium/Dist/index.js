const MILLENNIUM_IS_CLIENT_MODULE=!0,pluginName="lutris-console";function InitializePlugins(){var e,t;let n;(e=window.PLUGIN_LIST||(window.PLUGIN_LIST={}))[pluginName]||(e[pluginName]={}),(t=window.MILLENNIUM_PLUGIN_SETTINGS_STORE||(window.MILLENNIUM_PLUGIN_SETTINGS_STORE={}))[pluginName]||(t[pluginName]={}),window.MILLENNIUM_SIDEBAR_NAVIGATION_PANELS||(window.MILLENNIUM_SIDEBAR_NAVIGATION_PANELS={}),function(e){e[e.CallServerMethod=0]="CallServerMethod"}(n||(n={}));let o=window.MILLENNIUM_PLUGIN_SETTINGS_STORE[pluginName],i=`Millennium.Internal.IPC.[${pluginName}]`;const a={DropDown:["string","number","boolean"],NumberTextInput:["number"],StringTextInput:["string"],FloatTextInput:["number"],CheckBox:["boolean"],NumberSlider:["number"],FloatSlider:["number"]};function l(e,t,o){return MILLENNIUM_BACKEND_IPC.postMessage(n.CallServerMethod,{pluginName:e,methodName:"__builtins__.__update_settings_value__",argumentList:{name:t,value:o}})}o.ignoreProxyFlag=!1,async function(){for(;"undefined"==typeof MainWindowBrowserManager;)await new Promise(e=>setTimeout(e,0));MainWindowBrowserManager?.m_browser?.on("message",(e,t)=>{if(e!==i)return;const{name:n,value:a}=JSON.parse(t);o.ignoreProxyFlag=!0,o.settingsStore[n]=a,l(pluginName,n,a),o.ignoreProxyFlag=!1})}();const r=e=>new Proxy(e,{set(e,t,n){if(!(t in e))throw new TypeError(`Property ${String(t)} does not exist on plugin settings`);const r=a[e[t].type],s=e[t]?.range;if(r.includes("number")&&"number"==typeof n&&(s&&(n=function(e,t,n){return Math.max(t,Math.min(n,e))}(n,s[0],s[1])),n||(n=0)),!r.includes(typeof n))throw new TypeError(`Expected ${r.join(" or ")}, got ${typeof n}`);return e[t].value=n,((e,t)=>{o.ignoreProxyFlag||(l(pluginName,e,t),"undefined"!=typeof MainWindowBrowserManager&&MainWindowBrowserManager?.m_browser?.PostMessage(i,JSON.stringify({name:e,value:t})))})(String(t),n),!0},get:(e,t)=>"__raw_get_internals__"===t?e:t in e?e[t].value:void 0});o.DefinePluginSetting=r,o.settingsStore=r({})}InitializePlugins();

/*
 * lutris-console: the Steam side of the console's Steam bridge.
 *
 * Runs in Steam's SharedJSContext (through Millennium). It watches Steam's game actions
 * (SteamClient.Apps.RegisterForGameAction*, GetActiveGameActions), and reports them to the Lua backend
 * (Report), which writes $XDG_RUNTIME_DIR/lutris-console/steam/state.json. The console's answers come
 * back from the same call (the backend hands over and deletes answer.json).
 *
 * The plugin never accepts an agreement by itself: eula-accept is only done on the console's answer, which
 * the user gave by pressing Accept. Every SteamClient call is wrapped, so a Steam update that renames
 * something only makes this plugin quiet, it never breaks Steam.
 */
const LCO_VERSION = "0.4.2";
const LCO_EULA_REQUEST = "ShowEula";
const LCO_START_REQUEST = "ShowLaunchOption"; /* a game with more than one way to start: which one? */
const LCO_SHADER_TASK = "ProcessingShaderCache";
const LCO_EULA_TEXT_CAP = 200 * 1024;
const LCO_FAST_MS = 300;
const LCO_IDLE_MS = 2000;
const LCO_FETCH_TIMEOUT_MS = 8000;
const LCO_NONCE_KEEP = 64;
const LCO_CREATING_PROCESS = "CreatingProcess";
const LCO_BACKEND_TIMEOUT_MS = 800; /* the backend answers from local files: never worth a wait */
const LCO_DETAILS_TIMEOUT_MS = 1500; /* the app's launch options, from Steam */
const LCO_PREPARE_TIMEOUT_MS = 3500; /* all of the preparation: past this the launch goes on untouched */
const LCO_RESTORE_FALLBACK_MS = 20000; /* restore even when no GameActionEnd comes */
const LCO_VERIFY_MS = 3000; /* a second look after a restore, for a plugin that restores a copy of our line */
const LCO_STRAY_CANCEL_MS = 5000; /* how long after an agreement request Steam's own early cancel is dropped */
const LCO_CLOSE_CANCEL_MS = 3000; /* how long after closing Steam's own window of an answered request its cancels are dropped */
const LCO_START_GRACE_MS = 10000; /* a start Steam remembers is Steam's to use: only a request still open after this is passed on */
const LCO_START_LOOKS_MS = [400, 1500, 5000]; /* Steam may still be building its window when the console has answered: looked for again */
const LCO_STARTS_MAX = 40; /* ways to start of one game that are passed on */
const LCO_START_TEXT_CAP = 300;
const LCO_WISH_TRIES = 150; /* beats a change of the remembered start is tried for (about five minutes) */
/* the tasks of Steam's LaunchApp action (sp.js, LaunchAppTask_t); used to tell the task from the action name */
const LCO_KNOWN_TASKS = new Set([
  "Starting", "ConnectingToSteam", "RequestingLicense", "UpdatingAppInfo", "UpdatingAppTicket",
  "ShowCheckSystem", "GetDurationControl", "ShowDurationControl", "ShowLaunchOption", "ShowEula",
  "ShowVR2DWarning", "ShowGameArgs", "ShowCDKey", "WaitingPrevProcess", "DownloadingDepots",
  "DownloadingWorkshop", "UpdatingDRM", "ProcessingInstallScript", "RunningInstallScript",
  "SynchronizingCloud", "SynchronizingControllerConfig", "ShowNoControllerConfig",
  "ProcessingShaderCache", "VerifyingFiles", "KickingOtherSession", "DelayLaunch", "CreatingProcess",
  "WaitingGameWindow", "Completed", "Cancelled", "Failed", "None",
]);

/* A Steam gameid string to the appid the reaper's command line carries: a plain appid as it is, a non-Steam
 * shortcut id ((id << 32) | 0x02000000) as its 32-bit id. */
function lcoAppIdOf(gameid) {
  try {
    const n = BigInt(String(gameid));
    return Number(n > 0xffffffffn ? n >> 32n : n);
  } catch (e) {
    return 0;
  }
}

/* The number Steam's own calls take as appid (the plain number when it is safe, else the 32-bit id). */
function lcoRawAppId(gameid, appid) {
  const n = Number(gameid);
  return Number.isSafeInteger(n) ? n : appid;
}

/* The task name among the arguments of RegisterForGameActionTaskChange after (id, gameid). Steam's own
 * handler takes it third; the community typings put an action name before it, so look at both. */
function lcoPickTask(rest) {
  const strs = rest.filter((x) => typeof x === "string" && x.length > 0);
  const known = strs.find((x) => LCO_KNOWN_TASKS.has(x));
  if (known) return known;
  const nonAction = strs.find((x) => x !== "LaunchApp" && x !== "VerifyApp");
  return nonAction || "";
}

/* The request name among the arguments of RegisterForGameActionUserRequest after (id, gameid). Steam passes
 * (action, request, details): "LaunchApp", "ShowEula", "". A request alone, or (request, details), is read too. */
function lcoPickRequest(rest) {
  const strs = rest.filter((x) => typeof x === "string");
  const first = strs[0] || "";
  if (LCO_KNOWN_TASKS.has(first)) return first;
  if (strs.length >= 2 && strs[1].length > 0) return strs[1];
  return first === "LaunchApp" || first === "VerifyApp" ? "" : first;
}

/* Whether a CancelGameAction call comes from Steam's agreement window being taken down, not from a press in it.
 * Steam draws that window once out of sight to measure it and takes that copy down again, and the taking down
 * runs the agreement workflow's CancelAction: the launch ended within a second of asking, before anyone could
 * answer (traced 2026-12-12; it depends on whether the agreement list arrived before the measuring was over).
 * A press of Esc or Cancel also comes in through the window's onCancel, which is never taken for stray. An
 * unknown stack is not stray: Steam's own behaviour is kept. */
function lcoStrayCancel(stack) {
  const s = String(stack || "");
  if (/\[as onCancel\]|onEscKeypress/.test(s)) return false;
  return /\.CancelAction\b/.test(s);
}

/* Steam's own markup ([b], [h1], [list][*], [url=...]) out of an agreement's text. Only its known tags: other
   words in square brackets are the agreement's own. */
function lcoDropBb(text) {
  return String(text)
    .replace(/\s*\[\*\]\s*/g, "\n\u2022 ")
    .replace(/\[(?:br|hr)\s*\/?\]/gi, "\n")
    .replace(/\[\/(?:h[1-6]|p|list|olist|quote|code|table|tr)\]/gi, "\n")
    .replace(/\[\/?(?:b|i|u|s|strike|h[1-6]|p|list|olist|quote|code|noparse|spoiler|table|tr|th|td|url|img|center|color|size|font)(?:=[^\]\n]*)?\]/gi, "");
}

/* The key Steam keeps the remembered start of a game under (SteamClient.Storage): the appid and a 32 bit hash of
 * the options exactly as they came, so that a game whose options changed is asked about again. */
function lcoStartKey(appid, options) {
  const text = JSON.stringify(options);
  let h = 0;
  for (let i = 0; i < text.length; i++) h = ((h << 5) - h + text.charCodeAt(i)) | 0;
  return "Apps\\" + appid + "\\DefaultLaunchOption\\" + (h < 0 ? h + 4294967296 : h).toString(16);
}

/* One way to start as the console gets it. Steam's description is the game's own words, or one of its tokens
 * ("#Steam_LaunchOption_Game", "Play %1$s"); `text` is what Steam's own page would say. */
function lcoStartOf(option, localize) {
  const o = option || {};
  const words = String(o.strDescription || "");
  const token = words.startsWith("#") ? words : "";
  let text = words;
  if (token) {
    let known;
    try {
      known = localize ? localize(token) : undefined;
    } catch (e) {
      known = undefined;
    }
    text = typeof known === "string" ? known.replace(/%1\$s/g, () => String(o.strGameName || "")) : "";
  }
  return {
    index: Number(o.nIndex), type: Number(o.eType) || 0, vr: !!o.bIsVRLaunchOption, token,
    text: lcoCap(text.trim(), LCO_START_TEXT_CAP),
  };
}

/* An HTML agreement as plain text. DOM-based when a DOMParser exists, else tags are stripped by pattern. */
function lcoHtmlToText(html, DOMParserCtor) {
  let src = String(html).replace(/<(br|\/p|\/div|\/li|\/h[1-6]|\/tr)\b[^>]*>/gi, "$&\n");
  let text;
  if (DOMParserCtor) {
    try {
      const doc = new DOMParserCtor().parseFromString(src, "text/html");
      doc.querySelectorAll("script,style,noscript,template").forEach((n) => n.remove());
      text = (doc.body ? doc.body.textContent : doc.documentElement.textContent) || "";
    } catch (e) {
      text = undefined;
    }
  }
  if (text === undefined) {
    text = src
      .replace(/<(script|style|noscript)\b[\s\S]*?<\/\1\s*>/gi, "")
      .replace(/<!--[\s\S]*?-->/g, "")
      .replace(/<[^>]*>/g, "")
      .replace(/&nbsp;/g, " ")
      .replace(/&lt;/g, "<")
      .replace(/&gt;/g, ">")
      .replace(/&quot;/g, '"')
      .replace(/&#39;/g, "'")
      .replace(/&amp;/g, "&");
  }
  return lcoDropBb(text)
    .replace(/\r/g, "")
    .replace(/[ \t\f\v ]+/g, " ")
    .replace(/ *\n */g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

function lcoCap(text, max) {
  return text.length > max ? text.slice(0, max) : text;
}

function lcoWithTimeout(promise, ms) {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error("timeout")), ms);
  });
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

/* The words that are ours in the launch options: only the console's launch wrapper, '<home>/.local/bin/lco-steam-env'
 * with an optional --appid=N (see lcoLauncherWords). Nothing else is ours: the user's own words, PRESENTMON_*=value
 * and DISABLE_PRESENTMON_LAYER=value included, stay where they are (the wrapper is put in on every launch, so
 * taking them out would lose them for good).
 * The match only looks BEHIND itself (start of text or one whitespace character), so it never scans a long run of
 * whitespace again and again; lcoStripOwn cuts the whitespace in front of each match by hand. */
const LCO_OWN_TOKENS = /(?<=^|\s)'\/[^']*\/lco-steam-env'(?:\s+--appid=\d+)?(?=\s|$)/g;
const LCO_COMMAND = "%command%";

/* The options with our tokens (the wrapper's words) taken out, and the whitespace in front of each one with it.
 * Only the part before %command% is looked at: after it (or in options with no %command% at all) the words are
 * arguments of the game, which are the user's. Everything else, spacing included, stays as it was. */
function lcoStripOwn(options) {
  const text = String(options ?? "");
  const at = text.indexOf(LCO_COMMAND);
  if (at < 0) return text;
  const pre = text.slice(0, at);
  let out = "";
  let last = 0;
  let found = false;
  for (const m of pre.matchAll(LCO_OWN_TOKENS)) {
    found = true;
    let cut = m.index;
    while (cut > last && /\s/.test(pre[cut - 1])) cut--;
    out += pre.slice(last, cut);
    last = m.index + m[0].length;
  }
  if (!found) return text;
  out += pre.slice(last);
  if (!/^\s/.test(pre)) out = out.replace(/^\s+/, "");
  return out + text.slice(at);
}

/* Steam runs the options through a shell. The wrapper is a program, so it can only go in front of a plain
 * command: NAME=value words, then words. Before a list (`cd /x && %command%`, `export A=1; %command%`), a
 * subshell, a substitution or a shell word (`exec`, `time`, `export`...) it would be what the shell runs, and
 * fail. */
const LCO_SHELL_SEPARATORS = /[;&|()\n`]|\$\(/;
const LCO_SHELL_WORDS = new Set([
  "!", "{", "}", "[[", "[", ".", ":", "alias", "builtin", "case", "cd", "command", "declare", "do", "done", "elif",
  "else", "eval", "exec", "export", "fi", "for", "function", "if", "local", "readonly", "select", "set", "shopt",
  "source", "test", "then", "time", "trap", "ulimit", "umask", "unset", "until", "while",
]);
/* (one character per step in the value: a `+` inside the `*` would backtrack exponentially on an open quote) */
const LCO_LEADING_ASSIGNMENTS = /^\s*(?:[A-Za-z_][A-Za-z0-9_]*=(?:"[^"]*"|'[^']*'|[^\s"'])*(?:\s+|$))*/;

/* Whether the words before %command% are a plain command the wrapper can go in front of. */
function lcoPlainCommand(pre) {
  if (LCO_SHELL_SEPARATORS.test(pre)) return false;
  const rest = pre.slice(pre.match(LCO_LEADING_ASSIGNMENTS)[0].length).trim();
  return !rest || !LCO_SHELL_WORDS.has(rest.split(/\s+/)[0]);
}

/* The launch options with the console's words (the launch wrapper) put in: an old copy of the wrapper's words out,
 * the user's own options kept as they are (PRESENTMON_* words too), %command% added when it was missing (the old
 * options then follow it as the game's arguments, which is how Steam reads options without one).
 * The user's own NAME=value words win over Lutris's values when the options are a plain command (NAME=value
 * words, then program words): the wrapper goes first and sets those words last, as `env` does.
 * When the options hold shell words or a list (cd x && ..., export A=1; ..., exec ...) the wrapper goes just
 * before %command%, so the user's shell words run as they did; variables set in front of it are then only
 * inherited by the wrapper, so a Lutris value of the same name wins there. */
function lcoComposeOptions(options, line) {
  const env = String(line ?? "").trim();
  const text = String(options ?? "");
  if (!env) return text;
  const stripped = lcoStripOwn(text);
  const at = stripped.indexOf(LCO_COMMAND);
  if (at < 0) {
    const args = stripped.trim();
    return env + " " + LCO_COMMAND + (args ? " " + args : "");
  }
  const head = stripped.slice(0, at);
  if (!lcoPlainCommand(head)) {
    return head + (/\s$/.test(head) ? "" : " ") + env + " " + stripped.slice(at);
  }
  const pre = head.trim();
  return (pre ? env + " " + pre : env) + " " + stripped.slice(at);
}

/* What to put back after the game started, or null for leave it alone. `current` is what the app has now,
 * `original` what it had before we changed it, `set` what we changed it to. Equal to `set`: the exact original.
 * Anything else means the user (or another plugin) changed it meanwhile: only the wrapper's words come out and
 * everything else, the user's PRESENTMON_* words too, stays. */
function lcoRestoreTarget(current, original, set) {
  const cur = String(current ?? "");
  if (cur === String(set ?? "")) return String(original ?? "");
  const stripped = lcoStripOwn(cur);
  return stripped === cur ? null : stripped;
}

/* The words the backend's Launcher gives (the same shape as launcher_words in backend/main.lua). */
const LCO_LAUNCHER_WORDS = /^'\/[^']*\/lco-steam-env' --appid=\d+$/;

/* The launch wrapper's words out of the backend's answer, "" when there are none (the wrapper is not
 * installed). Millennium hands an empty Lua string back as the two characters "" (a JSON string), and that in
 * front of the options once made the shell run an empty command (exit 127, no game). So one layer of JSON
 * quoting comes off, and only the exact shape of the wrapper's words is taken; anything else is nothing. */
function lcoLauncherWords(out) {
  if (typeof out !== "string") return "";
  let text = out.trim();
  if (text.length >= 2 && text[0] === '"' && text[text.length - 1] === '"') {
    try {
      const v = JSON.parse(text);
      text = typeof v === "string" ? v.trim() : "";
    } catch (e) {
      return "";
    }
  }
  return LCO_LAUNCHER_WORDS.test(text) ? text : "";
}

/*
 * The bridge. deps:
 *   steam()        the SteamClient object (or undefined while Steam is still starting)
 *   callBackend(method, args) -> Promise<string>   the Lua backend
 *   now()          unix ms
 *   fetch, DOMParser   for the agreement text (either may be missing)
 *   localize(token)    Steam's words for one of its tokens (may be missing)
 *   schedule(fn, ms) -> handle, cancel(handle)
 *   log(...)
 */
function lcoCreateBridge(deps) {
  const actions = new Map(); /* "id" -> entry */
  const running = new Set();
  const seenNonces = [];
  const handles = [];
  let lastAck = null;
  let timer = null;
  let ticking = false;
  let stopped = false;
  let registered = false;
  let lastSig = "";
  /* the launch wrapper: apps whose launch options we changed, appid -> {rawApp, original, set, timer} */
  const pending = new Map();
  let wrapped = null; /* {apps, original, wrapper} while ContinueGameAction is wrapped */
  let wrappedCancel = null; /* the same for CancelGameAction */
  let closing = null; /* the action whose Steam dialog is being closed right now */
  const later = deps.later || ((f, ms) => setTimeout(f, ms));
  let recovered = false;
  /* the remembered starts the console wants changed, appid -> {index (-1: ask), tries} */
  const wishes = new Map();
  let applying = false;
  const noted = new Map(); /* appid -> what the backend keeps of its ways to start, as JSON */

  const log = deps.log || (() => {});
  const steam = () => {
    try {
      return deps.steam();
    } catch (e) {
      return undefined;
    }
  };

  function entryFor(id, gameid) {
    const key = String(id);
    let e = actions.get(key);
    if (!e) {
      const appid = lcoAppIdOf(gameid);
      e = {
        id: key, numId: Number(id), gameid: String(gameid ?? ""), appid, rawApp: lcoRawAppId(gameid, appid),
        action: "", task: "", details: "", request: null, requestAt: 0, done: 0, total: 0, eulas: [], eulaState: null,
        starts: null, startSeen: false,
        suppressed: null, accepting: false, accepted: false, before: null, windows: null, closedAt: 0, since: deps.now(), seenAt: deps.now(),
      };
      actions.set(key, e);
    } else if (gameid !== undefined && gameid !== null && e.gameid === "") {
      e.gameid = String(gameid);
      e.appid = lcoAppIdOf(gameid);
      e.rawApp = lcoRawAppId(gameid, e.appid);
    }
    return e;
  }

  /* A new task ends the pending request, unless it is itself a request or the request's own name. The question which
   * way to start ends with any other task: Steam answers it by itself when it remembers a start, and a Show* task
   * may come next. */
  function setTask(e, task) {
    if (!task || task === e.task) return;
    e.task = task;
    if (e.request && task !== e.request && (!task.startsWith("Show") || e.request === LCO_START_REQUEST)) {
      e.request = null;
      e.eulaState = null;
      e.eulas = [];
      e.starts = null;
    }
    if (e.suppressed && task !== e.suppressed) e.suppressed = null;
  }

  function setRequest(e, request) {
    e.suppressed = null;
    if (e.request !== request) {
      e.request = request || null;
      e.requestAt = deps.now();
      e.before = request === LCO_EULA_REQUEST ? dialogsNow() : null;
      e.windows = request === LCO_START_REQUEST ? startWindowsNow() : null;
      e.eulaState = null;
      e.eulas = [];
      e.starts = null;
      e.accepting = false;
    }
  }

  function register() {
    const sc = steam();
    if (registered || !sc || !sc.Apps) return;
    const reg = (fn, cb) => {
      try {
        if (typeof fn === "function") {
          const h = fn(cb);
          if (h) handles.push(h);
        }
      } catch (e) {
        log("register failed", String(e));
      }
    };
    reg(sc.Apps.RegisterForGameActionStart && sc.Apps.RegisterForGameActionStart.bind(sc.Apps),
      (id, gameid, action) => {
        const e = entryFor(id, gameid);
        e.action = String(action || e.action);
        flushSoon();
      });
    reg(sc.Apps.RegisterForGameActionTaskChange && sc.Apps.RegisterForGameActionTaskChange.bind(sc.Apps),
      (id, gameid, ...rest) => {
        const e = entryFor(id, gameid);
        setTask(e, lcoPickTask(rest));
        flushSoon();
      });
    reg(sc.Apps.RegisterForGameActionUserRequest && sc.Apps.RegisterForGameActionUserRequest.bind(sc.Apps),
      (id, gameid, ...rest) => {
        const e = entryFor(id, gameid);
        const request = lcoPickRequest(rest);
        if (request) setRequest(e, request);
        flushSoon();
      });
    reg(sc.Apps.RegisterForGameActionEnd && sc.Apps.RegisterForGameActionEnd.bind(sc.Apps), (id) => {
      const ended = actions.get(String(id));
      actions.delete(String(id));
      if (ended && ended.appid) restoreLaunchOptions(String(ended.appid)).catch(() => {});
      /* Steam's own page may have remembered another start meanwhile */
      if (ended && ended.startSeen) refreshStart(ended.rawApp);
      flushSoon();
    });
    if (sc.GameSessions && sc.GameSessions.RegisterForAppLifetimeNotifications) {
      reg(sc.GameSessions.RegisterForAppLifetimeNotifications.bind(sc.GameSessions), (n) => {
        const id = Number(n && n.unAppID);
        if (!Number.isFinite(id) || id <= 0) return;
        if (n.bRunning) running.add(id);
        else running.delete(id);
        flushSoon();
      });
    }
    wrapContinue(sc);
    wrapCancel(sc);
    registered = true;
  }

  /* ---- the launch wrapper ----
   * Steam reads an app's launch options when it creates the process. So just before that (the UI's own
   * ContinueGameAction(id, "CreatingProcess")) the console's launch wrapper, lco-steam-env, is put in front of
   * the options of every launch, whoever started it (the console, Lutris, Steam's own window); after the game
   * started they are put back. The wrapper gives the game the variables of the console's Launch options
   * (Lutris's files) and then runs the command. Nothing here may hold a launch up or break it: the preparation
   * has a time limit, every step is in a try, a wrapper that is not installed is not put there, and the original
   * ContinueGameAction is always called. */

  function backendCall(method, payload, ms) {
    return lcoWithTimeout(Promise.resolve(deps.callBackend(method, { payload: JSON.stringify(payload) })), ms);
  }

  /* the app's launch options as Steam holds them now, null when they could not be read in time */
  function readLaunchOptions(rawApp) {
    return new Promise((resolve) => {
      const sc = steam();
      let handle = null;
      let done = false;
      let timer = null;
      const finish = (value) => {
        if (done) return;
        done = true;
        if (timer !== null && deps.cancel) deps.cancel(timer);
        try {
          if (handle && typeof handle.unregister === "function") handle.unregister();
        } catch (e) {
          /* nothing to do */
        }
        resolve(value);
      };
      try {
        if (!sc || !sc.Apps || typeof sc.Apps.RegisterForAppDetails !== "function") return finish(null);
        handle = sc.Apps.RegisterForAppDetails(rawApp, (details) => {
          /* details without the options property yet: wait for the next one (or the time limit) */
          if (typeof (details && details.strLaunchOptions) !== "string") return;
          finish(details.strLaunchOptions);
        });
        if (done) {
          /* the callback ran before the handle existed, so finish() could not unregister it */
          try {
            if (handle && typeof handle.unregister === "function") handle.unregister();
          } catch (e) {
            /* nothing to do */
          }
        }
        else if (deps.schedule) timer = deps.schedule(() => finish(null), LCO_DETAILS_TIMEOUT_MS);
      } catch (e) {
        finish(null);
      }
    });
  }

  async function setLaunchOptions(rawApp, options) {
    const sc = steam();
    await sc.Apps.SetAppLaunchOptions(rawApp, options);
  }

  /* before the process is created: put the launch wrapper in front of the app's options (when it is installed) */
  async function prepareLaunch(id, token) {
    const e = actions.get(String(id));
    if (!e || !e.appid) return;
    const key = String(e.appid);
    if (pending.has(key)) return;
    const line = lcoLauncherWords(await backendCall("Launcher", { appid: key }, LCO_BACKEND_TIMEOUT_MS));
    if (!line || token.abandoned) return;
    const original = await readLaunchOptions(e.rawApp);
    if (original === null) {
      log("launch options not read in time, wrapper left out for", key);
      return;
    }
    if (token.abandoned || pending.has(key)) return;
    const set = lcoComposeOptions(original, line);
    if (set === original) return;
    if (token.abandoned) return;
    try {
      await backendCall("SaveOriginal", { appid: key, original, set }, LCO_BACKEND_TIMEOUT_MS);
    } catch (err) {
      log("original not saved", String(err)); /* the launch goes on; only a crash could not be undone */
    }
    if (token.abandoned) {
      /* the limit fired while saving: nothing was set, so the saved entry is stale */
      backendCall("TakeOriginal", { appid: key }, LCO_BACKEND_TIMEOUT_MS).catch(() => {});
      return;
    }
    await setLaunchOptions(e.rawApp, set);
    const entry = { rawApp: e.rawApp, original, set, timer: null };
    if (deps.schedule) entry.timer = deps.schedule(() => restoreLaunchOptions(key), LCO_RESTORE_FALLBACK_MS);
    pending.set(key, entry);
    log("launch options set for", key);
  }

  /* put an app's options back after its game started (or at the fallback time) */
  async function restoreLaunchOptions(key) {
    const entry = pending.get(key);
    if (!entry) return;
    pending.delete(key);
    if (entry.timer !== null && deps.cancel) deps.cancel(entry.timer);
    await restoreEntry(key, entry);
    if (deps.schedule) deps.schedule(() => verifyClean(key, entry.rawApp, entry.original), LCO_VERIFY_MS);
  }

  /* the options now vs the entry: exact original when untouched, else only the wrapper's words out */
  async function restoreEntry(key, entry) {
    try {
      const current = await readLaunchOptions(entry.rawApp);
      /* unreadable: put the original back, as the plugin this follows does */
      const target = current === null ? entry.original : lcoRestoreTarget(current, entry.original, entry.set);
      if (target !== null && target !== current) await setLaunchOptions(entry.rawApp, target);
      log("launch options restored for", key);
    } catch (err) {
      log("restore failed", key, String(err));
    }
    try {
      await backendCall("TakeOriginal", { appid: key }, LCO_BACKEND_TIMEOUT_MS * 4);
    } catch (err) {
      log("original not cleared", String(err));
    }
  }

  /* a plugin that saved the options with our line in them may put them back after we restored */
  async function verifyClean(key, rawApp, original) {
    if (pending.has(key)) return;
    try {
      const current = await readLaunchOptions(rawApp);
      /* the exact original is back (it may hold the user's own tokens): leave it */
      if (current === null || current === original) return;
      const stripped = lcoStripOwn(current);
      if (stripped !== current) await setLaunchOptions(rawApp, stripped);
    } catch (err) {
      log("verify failed", key, String(err));
    }
  }

  /* options left changed by a Steam that died mid-launch: undo them once, when Steam's API is up */
  async function recoverLeftovers() {
    let list = {};
    try {
      const out = await backendCall("ListOriginals", {}, LCO_BACKEND_TIMEOUT_MS * 4);
      list = typeof out === "string" ? JSON.parse(out) : out;
    } catch (err) {
      return;
    }
    if (!list || typeof list !== "object") return;
    for (const key of Object.keys(list)) {
      const x = list[key];
      if (!x || typeof x.original !== "string" || typeof x.set !== "string" || pending.has(key)) continue;
      const n = Number(key);
      if (!Number.isSafeInteger(n)) continue;
      await restoreEntry(key, { rawApp: n, original: x.original, set: x.set });
    }
  }

  function wrapContinue(sc) {
    const apps = sc.Apps;
    if (wrapped || typeof apps.ContinueGameAction !== "function") return;
    const original = apps.ContinueGameAction;
    const wrapper = async function (id, stage, ...rest) {
      if (stage === LCO_CREATING_PROCESS && !stopped) {
        const token = { abandoned: false };
        try {
          await lcoWithTimeout(prepareLaunch(id, token), LCO_PREPARE_TIMEOUT_MS);
        } catch (err) {
          token.abandoned = true;
          log("launch options not prepared", String(err));
        }
      }
      return original.call(this, id, stage, ...rest);
    };
    apps.ContinueGameAction = wrapper;
    wrapped = { apps, original, wrapper };
  }

  function unwrapContinue() {
    if (!wrapped) return;
    /* another plugin may have wrapped ours since: then ours only passes through (it checks `stopped`) */
    if (wrapped.apps.ContinueGameAction === wrapped.wrapper) wrapped.apps.ContinueGameAction = wrapped.original;
    wrapped = null;
  }

  /* CancelGameAction is wrapped for two calls that nobody made on purpose. Steam's own agreement window cancels the
   * launch in its first moment (lcoStrayCancel): dropped, so the request stays open for the user's answer, here or
   * in Steam's window. And a window of Steam that this plugin closes, because the console has answered its question,
   * cancels the launch on its way out. Every other cancel goes through as it came. */
  function wrapCancel(sc) {
    const apps = sc.Apps;
    if (wrappedCancel || typeof apps.CancelGameAction !== "function") return;
    const original = apps.CancelGameAction;
    const wrapper = function (id, ...rest) {
      try {
        if (!stopped && closing === String(id)) {
          /* the plugin is closing Steam's window of a request the console has answered: its cancel is not a press */
          log("cancel from Steam's closed window dropped", String(id));
          return undefined;
        }
        const e = stopped ? undefined : actions.get(String(id));
        if (e && e.closedAt && deps.now() - e.closedAt < LCO_CLOSE_CANCEL_MS) {
          log("cancel after Steam's own window was closed dropped", String(id));
          return undefined;
        }
        /* in the first moment of the request, and after the console's Accept (Steam's dialog is closed then,
         * which runs the same CancelAction, and the launch the user agreed to must go on) */
        const early = e && e.request === LCO_EULA_REQUEST && deps.now() - e.requestAt < LCO_STRAY_CANCEL_MS;
        if (e && (early || e.accepted)) {
          const stack = deps.stack ? deps.stack() : new Error().stack;
          if (lcoStrayCancel(stack)) {
            log("stray cancel of the agreement request dropped", String(id));
            return undefined;
          }
        }
      } catch (err) {
        /* the cancel goes through */
      }
      return original.call(this, id, ...rest);
    };
    apps.CancelGameAction = wrapper;
    wrappedCancel = { apps, original, wrapper };
  }

  function unwrapCancel() {
    if (!wrappedCancel) return;
    if (wrappedCancel.apps.CancelGameAction === wrappedCancel.wrapper) wrappedCancel.apps.CancelGameAction = wrappedCancel.original;
    wrappedCancel = null;
  }

  /* The confirm dialogs Steam has open now, in any of its windows. Steam draws its agreement dialog inside its
   * main window, and leaves it there when the launch is answered from the console (seen 2026-12-12). */
  function confirmDialogs() {
    if (deps.dialogs) return deps.dialogs();
    const out = [];
    const pm = typeof window !== "undefined" ? window.g_PopupManager : undefined;
    if (!pm || typeof pm.GetPopups !== "function") return out;
    for (const popup of pm.GetPopups()) {
      try {
        const doc = popup.window && popup.window.document;
        if (doc) out.push(...doc.querySelectorAll(".GenericConfirmDialog"));
      } catch (err) {
        /* a window that is going away */
      }
    }
    return out;
  }

  /* the dialogs that were there before an agreement request: never the agreement's own */
  function dialogsNow() {
    try {
      return new Set(confirmDialogs());
    } catch (err) {
      return null;
    }
  }

  /* Closes Steam's own dialog of an agreement request the console has answered: Esc on every confirm dialog
   * that came up since the request. Esc makes that dialog cancel the launch; that call is dropped in
   * wrapCancel, the console's answer stands. Without the list of before, nothing is closed. */
  function closeOwnDialogs(e) {
    const before = e.before;
    e.before = null;
    if (!before) return;
    let found = [];
    try {
      found = confirmDialogs().filter((el) => !before.has(el));
    } catch (err) {
      return;
    }
    for (const el of found) {
      e.closedAt = deps.now();
      closing = e.id;
      try {
        const win = (el.ownerDocument && el.ownerDocument.defaultView) || window;
        el.dispatchEvent(
          new win.KeyboardEvent("keydown", { key: "Escape", code: "Escape", keyCode: 27, which: 27, bubbles: true, cancelable: true })
        );
      } catch (err) {
        log("Steam's agreement dialog not closed", String(err));
      } finally {
        closing = null;
      }
      later(() => log(el.isConnected ? "Steam's agreement dialog is still open" : "Steam's agreement dialog closed", e.id), 700);
    }
  }

  /* ---- which way to start ----
   * A game can have more than one launch option (a regular one and one for VR, two graphics interfaces, an editor).
   * At every launch of such a game Steam raises ShowLaunchOption; its own page looks whether the user has ticked
   * "Always use this option", then answers by itself or asks. The console asks in Steam's place: it gets the
   * options, answers with one of them, and the tick is kept where Steam keeps it, so it counts in both.
   * Nothing is ever chosen here: without an answer Steam's own page stands as it would without the plugin. */

  function storage() {
    const sc = steam();
    const st = sc && sc.Storage;
    return st && typeof st.GetString === "function" && typeof st.SetString === "function" && typeof st.DeleteKey === "function" ? st : null;
  }

  /* the remembered index under this key, -1 when Steam would ask (a key that is not there may throw) */
  async function keptStart(key) {
    const st = storage();
    if (!st) return -1;
    let text = null;
    try {
      text = await lcoWithTimeout(Promise.resolve(st.GetString(key)), LCO_DETAILS_TIMEOUT_MS);
    } catch (err) {
      return -1;
    }
    return typeof text === "string" && /^\d{1,4}$/.test(text) ? Number(text) : -1;
  }

  /* Remembers a start in Steam's own place (-1: forgets it, and Steam asks again). True when Steam has it so. */
  async function keepStart(key, index) {
    const st = storage();
    if (!st) return false;
    let why = null;
    try {
      if (index >= 0) await st.SetString(key, String(index));
      else await st.DeleteKey(key); /* Steam calls it an error when the key is not there: that is as asked */
    } catch (err) {
      why = err;
    }
    const kept = (await keptStart(key)) === index;
    if (why && !kept) log("the start was not remembered", String(why.message || why));
    return kept;
  }

  /* The ways to start an app and the one Steam remembers, null when Steam gives none. */
  async function readStarts(rawApp) {
    const sc = steam();
    if (!sc || !sc.Apps || typeof sc.Apps.GetLaunchOptionsForApp !== "function") return null;
    const raw = await lcoWithTimeout(Promise.resolve(sc.Apps.GetLaunchOptionsForApp(rawApp)), LCO_DETAILS_TIMEOUT_MS);
    if (!Array.isArray(raw) || !raw.length) return null;
    const options = raw.slice(0, LCO_STARTS_MAX).map((o) => lcoStartOf(o, deps.localize)).filter((o) => Number.isSafeInteger(o.index) && o.index >= 0);
    if (!options.length) return null;
    const key = lcoStartKey(rawApp, raw);
    const kept = await keptStart(key);
    return { key, options, start: options.some((o) => o.index === kept) ? kept : -1 };
  }

  /* What the console's menu shows of a game (its row "Start with..."), kept by the backend in a file. */
  function noteStart(appid, got) {
    const entry = { appid, start: got.start, options: got.options };
    const text = JSON.stringify(entry);
    if (noted.get(appid) === text) return;
    backendCall("SaveStart", entry, LCO_BACKEND_TIMEOUT_MS * 4).then(
      () => noted.set(appid, text),
      (err) => log("the ways to start were not kept", String(err)),
    );
  }

  /* looks again what Steam remembers for an app */
  function refreshStart(rawApp) {
    readStarts(rawApp).then(
      (got) => {
        if (got) noteStart(rawApp, got);
      },
      (err) => log("the ways to start were not read", String(err)),
    );
  }

  /* The options of a pending request, once. Until they are there the request is not passed on. */
  function loadStarts(e) {
    const mine = { state: "loading", key: "", options: [], start: -1 };
    e.starts = mine;
    e.startSeen = true;
    readStarts(e.rawApp)
      .then((got) => {
        if (!got) {
          mine.state = "failed";
          return;
        }
        Object.assign(mine, got, { state: "ready" });
        log("ways to start", e.appid, got.options.length, "remembered", got.start, "key", got.key);
        noteStart(e.rawApp, got);
      })
      .catch((err) => {
        mine.state = "failed";
        log("the ways to start were not read", String(err));
      })
      .then(() => flushSoon());
  }

  /* Whether the user has to choose: the options are read, and Steam does not use a remembered one by itself. */
  function startOpen(e) {
    const s = e.starts;
    if (!s || s.state === "loading") return false;
    return s.state !== "ready" || s.start < 0 || deps.now() - e.requestAt >= LCO_START_GRACE_MS;
  }

  /* Steam's own windows that ask which way to start: its radio buttons are called LaunchOption */
  function startWindows() {
    if (deps.startWindows) return deps.startWindows();
    const out = [];
    const pm = typeof window !== "undefined" ? window.g_PopupManager : undefined;
    if (!pm || typeof pm.GetPopups !== "function") return out;
    for (const popup of pm.GetPopups()) {
      try {
        const doc = popup.window && popup.window.document;
        if (doc && doc.querySelector('input[type="radio"][name="LaunchOption"]')) out.push(popup);
      } catch (err) {
        /* a window that is going away */
      }
    }
    return out;
  }

  /* the ones that were there before the request: another game's */
  function startWindowsNow() {
    try {
      return new Set(startWindows());
    } catch (err) {
      return null;
    }
  }

  /* Closes Steam's own window of a start question the console has answered. A closed window cancels the launch;
   * wrapCancel drops that. Steam may still be building it, so it is looked for a few times. A window that is
   * missed goes by itself when the launch is over. */
  function closeStartWindows(e) {
    const before = e.windows;
    e.windows = null;
    if (!before) return;
    const look = () => {
      const asked = [...actions.values()].some((a) => a !== e && a.request === LCO_START_REQUEST);
      if (stopped || asked || actions.get(e.id) !== e) return;
      let found = [];
      try {
        found = startWindows().filter((w) => !before.has(w));
      } catch (err) {
        return;
      }
      for (const w of found) {
        before.add(w);
        e.closedAt = deps.now();
        closing = e.id;
        try {
          w.Close();
          log("Steam's own start window closed", e.id);
        } catch (err) {
          log("Steam's own start window not closed", String(err));
        } finally {
          closing = null;
        }
      }
    };
    look();
    for (const ms of LCO_START_LOOKS_MS) later(look, ms);
  }

  /* Changes of the remembered start the user made in the console's menu, Steam running or not: the console leaves
   * them in a file, the backend hands them over. */
  function takeWishes(apps) {
    if (!apps || typeof apps !== "object") return;
    for (const key of Object.keys(apps)) {
      const index = apps[key];
      if (/^\d+$/.test(key) && Number.isSafeInteger(index) && index >= -1) wishes.set(key, { index, tries: 0 });
    }
  }

  /* Tried at every beat until Steam has them: right after its start it may not know its user yet. */
  async function applyWishes() {
    for (const [key, w] of [...wishes]) {
      let done = false;
      try {
        const got = await readStarts(Number(key));
        if (got && w.index >= 0 && !got.options.some((o) => o.index === w.index)) {
          log("a start that is no longer there", key, w.index);
          done = true;
        } else if (got && (await keepStart(got.key, w.index))) {
          got.start = w.index;
          log("start remembered", key, w.index);
          done = true;
        }
        if (done) noteStart(Number(key), got);
      } catch (err) {
        /* the next beat */
      }
      if (wishes.get(key) !== w) continue; /* a newer one came meanwhile */
      if (done || ++w.tries >= LCO_WISH_TRIES) wishes.delete(key);
    }
    if (!wishes.size) await backendCall("DoneWishes", {}, LCO_BACKEND_TIMEOUT_MS * 4);
  }

  /* the console's own cancel: straight to Steam, past the wrapper */
  function cancelAction(apps, id) {
    if (wrappedCancel && wrappedCancel.apps === apps) return wrappedCancel.original.call(apps, id);
    return apps.CancelGameAction(id);
  }

  /* merge SteamClient.Apps.GetActiveGameActions() into the entries */
  async function poll() {
    const sc = steam();
    if (!sc || !sc.Apps || typeof sc.Apps.GetActiveGameActions !== "function") return;
    let list;
    try {
      list = await sc.Apps.GetActiveGameActions();
    } catch (e) {
      return;
    }
    if (!Array.isArray(list)) return;
    const live = new Set();
    for (const a of list) {
      if (!a || a.nGameActionID === undefined) continue;
      const e = entryFor(a.nGameActionID, a.gameid);
      live.add(e.id);
      e.seenAt = deps.now();
      if (a.strActionName) e.action = String(a.strActionName);
      setTask(e, a.strTaskName ? String(a.strTaskName) : "");
      e.details = String(a.strTaskDetails || "");
      e.done = parseInt(a.strNumDone, 10) || 0;
      e.total = parseInt(a.strNumTotal, 10) || 0;
      /* a request the plugin did not see (loaded mid-launch): Steam waits for the UI on a Show* task */
      if (a.bWaitingForUI && !e.request && e.task.startsWith("Show") && e.suppressed !== e.task) {
        e.request = e.task;
        e.requestAt = deps.now();
      }
    }
    for (const [key, e] of actions) {
      if (live.has(key)) continue;
      /* an action with a pending request stays until its End event (or ten minutes) */
      const gone = deps.now() - e.seenAt;
      if ((gone > 1500 && !e.request) || gone > 600000) actions.delete(key);
    }
  }

  /* the address Steam's own loader reads: https, the language and json=1 added */
  function eulaUrl(url, lang) {
    const u = new URL(String(url).replace("http://", "https://"));
    u.searchParams.append("eulaLang", lang);
    u.searchParams.append("json", "1");
    return u.toString();
  }

  /* the agreement text out of the JSON body, "" when it is not the agreement */
  function eulaContent(body) {
    let v;
    try {
      v = JSON.parse(body);
    } catch (e) {
      return "";
    }
    if (!v || typeof v.content !== "string") return "";
    return lcoHtmlToText(v.content, deps.DOMParser);
  }

  async function fetchEulaText(url, lang) {
    if (typeof deps.fetch === "function") {
      try {
        const res = await lcoWithTimeout(deps.fetch(eulaUrl(url, lang)), LCO_FETCH_TIMEOUT_MS);
        if (res && res.ok) {
          const body = await lcoWithTimeout(res.text(), LCO_FETCH_TIMEOUT_MS);
          const text = eulaContent(body);
          if (text) return text;
        }
      } catch (e) {
        log("eula fetch failed", String(e));
      }
    }
    try {
      const out = await deps.callBackend("FetchText", { payload: JSON.stringify({ url, lang }) });
      const v = typeof out === "string" ? JSON.parse(out) : out;
      if (v && v.ok && typeof v.text === "string" && v.text) return v.text;
    } catch (e) {
      log("eula backend fetch failed", String(e));
    }
    return "";
  }

  /* LoadEula, then the text of each agreement. Done once per ShowEula request. */
  function loadEulas(e) {
    e.eulaState = "loading";
    const request = e.request;
    (async () => {
      let state = "ready";
      let list = [];
      try {
        const sc = steam();
        const raw = await sc.Apps.LoadEula(e.rawApp);
        const each = Array.isArray(raw) ? raw : [];
        if (!each.length) state = "failed"; /* nothing to read, nothing to accept */
        const cap = Math.floor(LCO_EULA_TEXT_CAP / Math.max(1, each.length));
        list = [];
        for (const x of each) {
          const url = String((x && x.url) || "");
          const lang = String((x && (x.eulaLang || x.language)) || (deps.language && deps.language()) || "english");
          const text = url ? await fetchEulaText(url, lang) : "";
          if (!text) state = "failed"; /* never ask the user to accept text they cannot read */
          list.push({ id: String(x.id), version: Number(x.version) || 0, url, text: lcoCap(text, cap) });
        }
      } catch (err) {
        log("LoadEula failed", String(err));
        state = "failed";
      }
      if (e.request === request && e.eulaState === "loading") {
        e.eulas = list;
        e.eulaState = state;
        flushSoon();
      }
    })();
  }

  function publishable(e) {
    let request = e.request;
    if (request === LCO_EULA_REQUEST) {
      if (e.eulaState === "loading" || e.eulaState === null) request = null;
      else if (e.eulaState === "failed") request = "ShowEulaUnavailable";
    }
    /* a start request without its options (`starts` empty) is one only Steam's own window can answer */
    const ways = request === LCO_START_REQUEST && startOpen(e) ? e.starts : null;
    if (request === LCO_START_REQUEST && !ways) request = null;
    return {
      id: e.id, appid: e.appid, action: e.action, task: e.task, request,
      done: e.done, total: e.total,
      eulas: request === LCO_EULA_REQUEST ? e.eulas : [],
      starts: ways ? ways.options : [], start: ways ? ways.start : -1,
      since: e.since,
    };
  }

  function buildState() {
    const state = {
      v: 1, at: deps.now(), ack: lastAck,
      actions: [...actions.values()].map(publishable),
      running: [...running].sort((a, b) => a - b),
    };
    const social = deps.social ? deps.social() : undefined;
    if (social !== undefined) state.social = social; /* friends and chat work: the number of their newest file */
    return state;
  }

  /* what the console answered: do it once */
  async function handleAnswer(ans) {
    if (!ans || typeof ans !== "object" || typeof ans.nonce !== "string" || typeof ans.do !== "string") return;
    if (seenNonces.includes(ans.nonce)) {
      lastAck = ans.nonce;
      return;
    }
    let done = false;
    try {
      done = await perform(ans);
    } catch (err) {
      log("answer failed", ans.do, String(err));
    }
    if (done) {
      seenNonces.push(ans.nonce);
      if (seenNonces.length > LCO_NONCE_KEEP) seenNonces.shift();
      lastAck = ans.nonce;
    } else log("answer not performed", ans.do);
    flushSoon();
  }

  async function perform(ans) {
    if (ans.do === "look-start") {
      /* the game's menu opens in the console: is what it knows still so? */
      if (Number.isSafeInteger(ans.appid) && ans.appid > 0) refreshStart(ans.appid);
      return true;
    }
    const sc = steam();
    const e = actions.get(String(ans.id));
    if (!sc || !sc.Apps || !e) return false;
    const apps = sc.Apps;
    switch (ans.do) {
      case "launch-option": {
        /* the way the user chose in the console: one of those that were shown, and only once */
        const s = e.starts;
        if (e.request !== LCO_START_REQUEST || !s || s.state !== "ready" || e.accepting) return false;
        if (!s.options.some((o) => o.index === ans.index)) return false;
        e.accepting = true;
        try {
          await apps.ContinueGameAction(e.numId, String(ans.index));
        } catch (err) {
          e.accepting = false;
          throw err;
        }
        e.suppressed = LCO_START_REQUEST;
        e.request = null;
        closeStartWindows(e);
        /* as Steam's own page does after Play: the choice is remembered, or an older one forgotten */
        const keep = ans.remember === true ? ans.index : -1;
        if (!(await keepStart(s.key, keep))) log("Steam does not remember the start as asked", e.appid, keep);
        noteStart(e.rawApp, { options: s.options, start: await keptStart(s.key) });
        return true;
      }
      case "eula-accept": {
        /* only the agreement that was shown, and only once */
        if (e.request !== LCO_EULA_REQUEST || e.eulaState !== "ready" || e.accepting) return false;
        e.accepting = true;
        try {
          for (const x of e.eulas) await apps.MarkEulaAccepted(e.rawApp, x.id, x.version);
          await apps.ContinueGameAction(e.numId, LCO_EULA_REQUEST);
        } catch (err) {
          e.accepting = false;
          throw err;
        }
        e.suppressed = LCO_EULA_REQUEST;
        e.request = null;
        e.eulas = [];
        e.eulaState = null;
        e.accepted = true;
        closeOwnDialogs(e);
        return true;
      }
      case "eula-decline":
      case "cancel":
        await cancelAction(apps, e.numId);
        e.suppressed = e.request || e.task;
        e.request = null;
        closeOwnDialogs(e);
        return true;
      case "skip-shaders":
        if (e.task !== LCO_SHADER_TASK && !(e.request || "").toLowerCase().includes("shader")) return false;
        await apps.ContinueGameAction(e.numId, "SkipShaders");
        e.suppressed = e.request || e.task;
        e.request = null;
        return true;
      default:
        /* show-steam and anything new: nothing to do in Steam */
        return true;
    }
  }

  async function tick() {
    if (ticking || stopped) return;
    ticking = true;
    try {
      register();
      if (registered && !recovered) {
        recovered = true;
        recoverLeftovers().catch((err) => log("recovery failed", String(err)));
      }
      await poll();
      for (const e of actions.values()) {
        if (e.request === LCO_EULA_REQUEST && e.eulaState === null) loadEulas(e);
        if (e.request === LCO_START_REQUEST && !e.starts) loadStarts(e);
      }
      const state = buildState();
      let out = null;
      try {
        out = await deps.callBackend("Report", { payload: JSON.stringify(state) });
      } catch (err) {
        log("report failed", String(err));
      }
      let ans = null;
      if (typeof out === "string" && out && out !== "null") {
        try {
          ans = JSON.parse(out);
        } catch (err) {
          ans = null;
        }
      } else if (out && typeof out === "object") {
        ans = out;
      }
      if (ans && ans.do === "start-wishes") takeWishes(ans.apps);
      else if (ans) await handleAnswer(ans);
      if (wishes.size && !applying) {
        applying = true;
        applyWishes()
          .catch((err) => log("the remembered start was not changed", String(err)))
          .then(() => {
            applying = false;
          });
      }
      const sig = JSON.stringify(state.actions.map((a) => [a.id, a.task, a.request]));
      if (sig !== lastSig) {
        lastSig = sig;
        log("actions", sig);
      }
    } finally {
      ticking = false;
    }
  }

  function active() {
    return actions.size > 0;
  }

  function arm(ms) {
    if (stopped) return;
    if (timer !== null) deps.cancel(timer);
    timer = deps.schedule(loop, ms);
  }

  async function loop() {
    timer = null;
    try {
      await tick();
    } catch (err) {
      log("tick failed", String(err));
    }
    arm(active() ? LCO_FAST_MS : LCO_IDLE_MS);
  }

  /* an event came in: report soon rather than at the next beat */
  function flushSoon() {
    if (stopped || !deps.schedule) return;
    if (!ticking) arm(0);
  }

  function start() {
    stopped = false;
    arm(0);
  }

  function stop() {
    stopped = true;
    if (timer !== null) deps.cancel(timer);
    timer = null;
    unwrapContinue();
    unwrapCancel();
    /* a bridge that stops mid-launch leaves its pending options to the next load's recovery (the backend kept them) */
    for (const entry of pending.values()) if (entry.timer !== null && deps.cancel) deps.cancel(entry.timer);
    pending.clear();
    for (const h of handles.splice(0)) {
      try {
        if (h && typeof h.unregister === "function") h.unregister();
      } catch (e) {
        /* nothing to do */
      }
    }
  }

  return { start, stop, tick, buildState, _actions: actions };
}

function lcoCallBackend(method, args) {
  if (typeof Millennium !== "undefined" && Millennium && typeof Millennium.callServerMethod === "function") {
    return Promise.resolve(Millennium.callServerMethod(pluginName, method, args));
  }
  return MILLENNIUM_BACKEND_IPC.postMessage(0, { pluginName, methodName: method, argumentList: args }).then(
    (r) => (r ? r.returnValue : null),
  );
}

/* ---- friends, chat and pop-ups ----
 * The second job of this add-on (docs/steam-friends.md): Foyer shows Steam's friends and chats, and draws Steam's
 * pop-ups itself while it is on screen. This part reads Steam's own stores, does what Foyer's user asked for, and
 * holds a pop-up back while Foyer says it draws that kind. It never sends, answers or marks anything by itself. */

const LCO_ASK_ALIVE_MS = 6000; /* an ask older than this counts as not there: Steam's pop-ups are back */
const LCO_CMD_ALIVE_MS = 15000;
const LCO_FRIENDS_EVERY_MS = 900; /* the friends list is built this often, chats at every beat */
const LCO_NOTES_KEEP = 30;
const LCO_ACKS_KEEP = 20;
const LCO_CHATS_MAX = 40;
const LCO_CHATS_PEEK = 12;
const LCO_LINES = 60;
const LCO_LINES_MORE = 50;
const LCO_LINES_MAX = 400;
const LCO_TEXT_MAX = 4000;
const LCO_STEAM64_BASE = 0x0110000100000000n;
const LCO_FLUSH_MS = 60; /* several events at once are one report */
const LCO_MESSAGE_SOUND = "ui_steam_message";
const LCO_PLAY_EVERY_MS = 3000; /* whether friends can be asked into the game is looked up so often */
const LCO_JOIN_WAIT_MS = 6000; /* a friend's game that says later how it is joined */

/* Steam's pop-up numbers and what Foyer calls them. A number that is not here stays Steam's own. */
const LCO_KINDS = {
  1: "download", 2: "request", 3: "playing", 4: "online", 5: "achievement", 6: "system", 7: "system", 8: "message", 9: "message",
  10: "request", 12: "family", 14: "capture", 15: "cloud", 16: "cloud", 17: "voice", 18: "gift", 19: "gift", 20: "quiet",
  21: "quiet", 22: "system", 27: "community", 28: "quiet", 29: "trade", 30: "community", 31: "community", 32: "community",
  34: "quiet", 35: "quiet", 36: "system", 37: "quiet", 38: "system", 39: "community", 40: "ours", 41: "quiet", 42: "quiet",
  43: "quiet", 44: "family", 45: "family", 46: "family", 47: "family", 48: "family", 49: "family", 50: "quiet", 51: "family",
  52: "family", 53: "family", 54: "download", 55: "quiet", 56: "capture", 57: "quiet", 58: "capture", 59: "quiet", 60: "trade",
  61: "system", 62: "ours", 63: "ours", 64: "ours", 65: "quiet", 66: "system", 67: "quiet",
};
/* the kinds that are stopped without a word to Foyer: Steam's list has them, or Foyer shows its own */
const LCO_SILENT = { quiet: true, ours: true };
/* A controller's low battery, its coming and its going. A receiver that starts anew does so within moments of Foyer's own
 * start, before the next beat: for these Foyer is asked at once. They are in no list of Steam's. */
const LCO_ASKED_AT_ONCE = { 62: true, 63: true, 64: true };
/* its coming and its going: Steam says nothing of them as long as Foyer is open, in front or not (`pads` in its ask) */
const LCO_COMES_AND_GOES = { 63: true, 64: true };
const LCO_ANSWER_MS = 1000; /* without an answer Steam shows it */
const LCO_COMES_UP_MS = 30000; /* so long after its start Steam's stores are looked for at the fast pace */

const LCO_PERSONA = { 0: "offline", 1: "online", 2: "busy", 3: "away", 4: "snooze", 5: "online", 6: "online", 7: "invisible" };
const LCO_STATUS = { online: 1, away: 3, invisible: 7, offline: 0 };

/* Steam's own test pop-ups, for the row "Show a test" and for trying this part: nobody else sees them */
const LCO_TRIES = {
  message: (s) => s.TestFriendMessage(null, "Ready to play?"),
  group: (s) => s.TestGroupChatMessage(null, "Ready to play?"),
  playing: (s) => s.TestFriendIngame("Portal 2"),
  online: (s) => s.TestFriendOnline(),
  request: (s, me) => lcoServerTry(s, 2, 5, { requestor_id: me, state: 1 }),
  voice: (s) => s.TestIncomingVoiceChat(),
  achievement: (s) => s.TestAchievement(550),
  download: (s) => s.TestDownloadComplete(570),
  gift: (s, me) => lcoServerTry(s, 19, 2, { gifter_account: String(lcoAccount(me)) }),
  trade: (s, me) => lcoServerTry(s, 29, 9, { sender: String(lcoAccount(me)) }),
  cloud: (s) => s.TestCloudSyncConflict(570),
  comment: (s) => lcoServerTry(s, 31, 10, { title: "A test", body: "This is what a pop-up looks like." }),
  sale: (s) => lcoServerTry(s, 37, 6, { title: "A test sale", body: "Nothing is on sale." }),
  survey: (s) => s.TestHardwareSurvey(),
  connected: (s) => s.ControllerConnectedNotification(0),
  battery: (s) => s.ControllerLowBatteryNotification(2, 15),
};

/* A pop-up of the kind Steam's servers send. Steam's own tests of these do nothing outside its workshop, so it goes
 * through the same door here: `ProcessNotification`, not in Steam's list (no fnTray). */
function lcoServerTry(store, type, serverType, body) {
  const at = Math.floor(Date.now() / 1000);
  const item = { notification_id: "Foyer_" + at + type, notification_targets: 9, notification_type: serverType, body_data: JSON.stringify(body), read: false, viewed: 0, timestamp: at };
  store.ProcessNotification(
    { showToast: true, eFeature: 0 },
    { notificationID: item.notification_id, rtCreated: at, eType: type, eSource: 2, data: { type: serverType, item, rollup_count: 1 }, bNewIndicator: true },
    0,
  );
}

/* "7656.." or an account number, as text or number, to the account number (0: not one) */
function lcoAccount(id) {
  if (id === undefined || id === null || id === "") return 0;
  try {
    const n = BigInt(typeof id === "number" ? Math.trunc(id) : String(id));
    return n <= 0n ? 0 : Number(n & 0xffffffffn);
  } catch (err) {
    return 0;
  }
}

function lcoSteam64(account) {
  return account > 0 ? String(LCO_STEAM64_BASE + BigInt(account)) : "";
}

/* what the user typed, as Steam's own text box hands it on: square brackets are not codes */
function lcoTyped(text) {
  return String(text).replace(/[\[\\]/g, "\\$&");
}

const lcoWords = (v, max) => {
  const s = typeof v === "string" ? v : v === undefined || v === null ? "" : String(v);
  return s.length > (max || LCO_TEXT_MAX) ? s.slice(0, max || LCO_TEXT_MAX) : s;
};

/* a field of one of Steam's messages: a method on its protobuf objects */
function lcoField(data, name) {
  if (!data) return undefined;
  const v = data[name];
  return typeof v === "function" ? v.call(data) : v;
}

function lcoCreateSocial(deps) {
  const log = deps.log || (() => {});
  const app = () => deps.app() || null;
  const store = () => deps.store() || null;
  const boot = deps.boot || Math.random().toString(36).slice(2, 10);
  const since = deps.now();

  let rev = 0;
  let lastText = "";
  let asks = { console: null, overlay: null };
  let notes = [];
  let noteNo = 0;
  let acks = [];
  const doneCmds = new Map(); /* nonce -> when */
  let friends = [];
  let requests = [];
  let friendsAt = 0;
  const peeked = new Set();
  const older = new Map(); /* account -> how many times older lines were loaded */
  const typed = new Map();
  let held = new WeakSet(); /* the pop-ups that were stopped: no sound for them either */
  const passed = new WeakSet(); /* Foyer was asked about these and does not show them */
  let wraps = [];
  let timer = null;
  let ticking = false;
  let again = false;
  let stopped = false;
  let play = null; /* the game the user is in, and how a friend can come into it */
  let playKey = "";
  let playAt = 0;
  let playing = false; /* it is being looked up */
  const asked = new Map(); /* account -> the game's own invitation the user sent for the game that runs now */
  let works = false; /* a report has reached the backend */
  let idle = false; /* social.json says that nobody asks */

  const fresh = (ask) => (ask && typeof ask === "object" && Math.abs(deps.now() - ask.at) < LCO_ASK_ALIVE_MS ? ask : null);
  /* (`rest`: Foyer is open, and there is nothing to do for it but what the gate does) */
  const live = () => [fresh(asks.console), fresh(asks.overlay)].filter((a) => a && a.rest !== true);
  const takenIn = (ask, toast, kind) =>
    !!ask && ((Array.isArray(ask.takes) && ask.takes.includes(kind)) || (ask.pads === true && !!LCO_COMES_AND_GOES[Number(toast.eType)]));
  const takes = (kind) => takenIn(fresh(asks.console), {}, kind);
  const openAccounts = () => [...new Set(live().map((a) => lcoAccount(a.open)).filter(Boolean))];

  /* ---- holding pop-ups back ---- */

  /* Replaces a method of a Steam object by `make(original)`, once per object. */
  function wrap(name, obj, method, make) {
    if (!obj || typeof obj[method] !== "function") return;
    const had = wraps.find((w) => w.name === name);
    if (had) {
      if (had.obj === obj) return;
      undo(had);
      wraps = wraps.filter((w) => w !== had);
    }
    const own = Object.prototype.hasOwnProperty.call(obj, method);
    const original = obj[method];
    const wrapper = make(original);
    try {
      obj[method] = wrapper;
    } catch (err) {
      log("not wrapped", name, String(err));
    }
    if (obj[method] !== wrapper) {
      log("Steam does not let", name, "be replaced");
      return;
    }
    wraps.push({ name, obj, method, original, wrapper, own });
  }

  function undo(w) {
    if (w.obj[w.method] !== w.wrapper) return;
    if (w.own) w.obj[w.method] = w.original;
    else delete w.obj[w.method];
  }

  /* The one gate of all pop-ups: desktop, Big Picture and the overlay in a game. It stands there all the time (a
   * controller's pop-up is asked about, see `ask`), and lets everything through that Foyer does not take. */
  const GATE = ["BShowToast", "ChooseSound"];
  function gate() {
    const s = store();
    wrap("BShowToast", s, "BShowToast", (original) => function (info, toast, ...rest) {
      const show = original.call(this, info, toast, ...rest);
      try {
        if (show && (stop(toast) || ask(s, info, toast))) return false;
      } catch (err) {
        log("a pop-up was not read", String(err));
      }
      return show;
    });
    wrap("ChooseSound", s, "ChooseSound", (original) => function (info, toast, ...rest) {
      try {
        if (toast && typeof toast === "object" && (held.has(toast) || takes(kindOf(toast)))) return null;
      } catch (err) {
        /* Steam's own sound then */
      }
      return original.call(this, info, toast, ...rest);
    });
  }

  function hold() {
    gate();
    const a = app();
    /* the sound of a message on the desktop does not go through the gate */
    wrap("PlayAudioURL", a && a.AudioPlaybackManager, "PlayAudioURL", (original) => function (url, ...rest) {
      if (typeof url === "string" && url.includes(LCO_MESSAGE_SOUND) && takes("message")) return undefined;
      return original.call(this, url, ...rest);
    });
    /* Steam opens its chat window for every new message; "do not raise" (false) is only used for that */
    wrap("ShowAndOrActivateChat", a && a.UIStore, "ShowAndOrActivateChat", (original) => function (context, chat, raise, ...rest) {
      if (raise === false && takes("message")) return null;
      return original.call(this, context, chat, raise, ...rest);
    });
  }

  function release(all) {
    const goes = wraps.filter((w) => all || !GATE.includes(w.name));
    for (const w of goes) undo(w);
    wraps = wraps.filter((w) => !goes.includes(w));
  }

  /* True when this pop-up waits for Foyer's answer. If Foyer does not show it, Steam does, a few milliseconds late. */
  function ask(s, info, toast) {
    /* (one for the overlay in a game comes another way, and has no such mark: it cannot be shown later) */
    if (!toast || !LCO_ASKED_AT_ONCE[Number(toast.eType)] || !("bNewIndicator" in toast) || passed.has(toast)) return false;
    held.add(toast);
    let over = false;
    const end = (taken) => {
      if (over) return;
      over = true;
      deps.cancel(late);
      if (taken) {
        flushSoon(); /* Foyer is there: everything it takes is held from now on */
        return;
      }
      held.delete(toast);
      passed.add(toast);
      try {
        s.ProcessNotification(info, toast, 0);
      } catch (err) {
        log("a pop-up was not shown", String(err));
      }
    };
    const late = deps.schedule(() => end(false), LCO_ANSWER_MS);
    Promise.resolve()
      .then(() => deps.callBackend("Social", { payload: "" }))
      .then((out) => {
        const got = typeof out === "string" ? JSON.parse(out) : out;
        end(takenIn(fresh(got && got.console), toast, kindOf(toast)));
      })
      .catch(() => end(false));
    return true;
  }

  function kindOf(toast) {
    const type = Number(toast && toast.eType);
    if (type === 8 && inviteOf(lcoAccount(lcoField(toast.data, "steamid")), 10)) return "invite";
    return LCO_KINDS[type] || "";
  }

  /* True when Foyer draws this pop-up instead of Steam. */
  function stop(toast) {
    if (!toast || typeof toast !== "object") return false;
    const kind = kindOf(toast);
    if (!kind || !takenIn(fresh(asks.console), toast, kind)) return false;
    held.add(toast);
    if (LCO_SILENT[kind]) return true;
    const note = noteOf(toast, kind);
    /* the chat is on Foyer's screen: the message is seen there */
    if (kind === "message" && !note.group && openAccounts().includes(lcoAccount(note.who))) return true;
    noteNo += 1;
    note.n = noteNo;
    notes.push(note);
    if (notes.length > LCO_NOTES_KEEP) notes = notes.slice(-LCO_NOTES_KEEP);
    flushSoon();
    return true;
  }

  /* what a pop-up says, as plain fields */
  function noteOf(toast, kind) {
    const type = Number(toast.eType);
    const out = { n: 0, type, kind, at: deps.now(), who: "", name: "", app: 0, game: "", title: "", text: "", pic: "" };
    let who = 0;
    if (toast.eSource === 2) {
      /* one that Steam's servers keep: its words are a JSON text */
      let body = {};
      try {
        const item = toast.data && toast.data.item;
        body = JSON.parse((item && item.body_data) || "{}") || {};
      } catch (err) {
        body = {};
      }
      who = lcoAccount(body.requestor_id || body.gifter_account || body.sender || body.account_id || body.steamid || body.inviter_steamid);
      out.app = Number(body.appid || body.app_id) || 0;
      out.title = lcoWords(body.title, 300);
      out.text = lcoWords(body.body || body.text, 1000);
    } else {
      const f = (name) => lcoField(toast.data, name);
      who = lcoAccount(f("steamid") || f("steamid_sender") || f("accountid_owner"));
      out.app = Number(f("appid")) || Number(BigInt(f("game_id") || 0) & 0xffffffn) || 0;
      out.game = lcoWords(f("game_name"), 300);
      out.title = lcoWords(f("title"), 300);
      out.text = lcoWords(f("body") || f("description"), 1000);
      if (type === 9) out.group = true;
      if (type === 5) {
        out.title = lcoWords(f("name"), 300);
        out.pic = lcoWords(f("image_url"), 500);
        const max = Number(f("max_progress")) || 0;
        if (!f("achieved") && max > 0) out.progress = [Number(f("current_progress")) || 0, max];
      }
      if (type === 14) out.pic = lcoWords(f("local_url"), 500);
      const count = f("new_invite_count") || f("new_item_count") || f("seconds_remaining") || f("playtime_remaining") || f("pct_remaining");
      if (count) out.count = Number(count) || 0;
    }
    if (kind === "invite") {
      const inv = inviteOf(who, 10);
      if (inv) out.app = Number(inv.appID) || out.app;
      if (inv && inv.remoteplayString) out.stream = true;
    }
    if (who) {
      out.who = lcoSteam64(who);
      const a = app();
      const p = a && a.FriendStore && a.FriendStore.GetPlayerIfCached(who);
      if (p) {
        out.name = lcoWords(p.display_name, 200);
        out.face = lcoWords(p.persona.m_strAvatarHash, 64);
      }
    }
    if (out.app && !out.game) out.game = lcoWords(deps.appName ? deps.appName(out.app) : "", 300);
    return out;
  }

  /* the game invite of a friend that still stands; `within`: only one from the last seconds */
  function inviteOf(account, within) {
    const a = app();
    const all = a && a.ChatStore && a.ChatStore.GameInviteStore;
    if (!account || !all || typeof all.GetPendingInvite !== "function") return null;
    try {
      const inv = all.GetPendingInvite(account);
      if (!inv) return null;
      if (within && deps.now() / 1000 - Number(inv.rtTimestamp) > within) return null;
      return inv;
    } catch (err) {
      return null;
    }
  }

  /* ---- what Foyer sees ---- */

  function stateWord(a) {
    try {
      if (a.ParentalStore && a.ParentalStore.BIsFriendsBlocked()) return "blocked";
      if (a.SettingsStore && a.SettingsStore.IsSteamInTournamentMode()) return "blocked";
      if (a.CMInterface && a.CMInterface.logged_on === false) return "offline";
      if (a.FriendStore.BIsOfflineMode()) return "signed-out";
      return a.FriendStore.friends_list_ready && a.FriendStore.self ? "ready" : "loading";
    } catch (err) {
      return "loading";
    }
  }

  function personOf(p) {
    const persona = p.persona;
    const out = {
      id: String(p.steamid64), name: lcoWords(persona.m_strPlayerName, 200), nick: lcoWords(p.nickname, 200),
      pic: lcoWords(persona.m_strAvatarHash, 64), is: LCO_PERSONA[persona.m_ePersonaState] || "offline",
    };
    if (persona.is_ingame) {
      out.app = Number(persona.m_unGamePlayedAppID) || 0;
      out.game = lcoWords(persona.GetCurrentGameName(), 300);
      out.line = lcoWords(persona.GetCurrentGameStatus(), 300);
      out.join = !!persona.is_in_joinable_game;
    }
    return out;
  }

  function buildFriends(a) {
    const s = a.FriendStore;
    const liked = new Set();
    try {
      for (const f of s.FavoritesStore.favorites) if (f && f.friend) liked.add(f.friend.accountid);
    } catch (err) {
      /* without the stars then */
    }
    const list = [];
    for (const p of s.all_friends) {
      if (!p) continue;
      try {
        const one = personOf(p);
        if (one.is === "invisible") one.is = "offline";
        if (one.is === "offline") one.seen = Number(p.persona.last_seen_online) || 0;
        if (liked.has(p.accountid)) one.fav = true;
        list.push(one);
      } catch (err) {
        log("a friend was not read", String(err));
      }
    }
    list.sort((x, y) => (x.id < y.id ? -1 : x.id > y.id ? 1 : 0)); /* Foyer sorts; here only: no change without one */
    friends = list;
    try {
      requests = s.FriendGroupStore.incoming_invites_group.member_list_unsorted
        .filter(Boolean)
        .map((p) => ({ id: String(p.steamid64), name: lcoWords(p.display_name, 200), pic: lcoWords(p.persona.m_strAvatarHash, 64) }));
    } catch (err) {
      requests = [];
    }
  }

  function buildChats(a) {
    const self = a.FriendStore.self.accountid;
    const out = [];
    for (const c of a.ChatStore.FriendChatStore.GetAllChats()) {
      const at = Number(c.time_last_message) || 0;
      const unread = Number(c.unread_message_count) || 0;
      const typing = !!c.is_friend_typing;
      if (c.is_blocked_friend || (!at && !unread && !typing)) continue;
      out.push({
        id: lcoSteam64(c.accountid_partner), unread, at, typing,
        said: lcoWords(c.m_strLastMessage, 300), mine: !!c.m_accountIDLastMessage && c.m_accountIDLastMessage === self,
      });
    }
    out.sort((x, y) => y.at - x.at);
    return out.slice(0, LCO_CHATS_MAX);
  }

  /* The last words of the newest conversations: Steam loads them when they are asked for, once each. */
  function peek(a) {
    const all = a.ChatStore.FriendChatStore.GetAllChats()
      .filter((c) => Number(c.time_last_message) > 0)
      .sort((x, y) => y.time_last_message - x.time_last_message)
      .slice(0, LCO_CHATS_PEEK);
    for (const c of all) {
      if (peeked.has(c.accountid_partner)) continue;
      peeked.add(c.accountid_partner);
      if (!c.m_strLastMessage) c.GetLastMessage();
    }
  }

  function lineOf(m, self) {
    const own = m.m_iLocalEchoID !== undefined;
    const failed = Number(m.eErrorSending) || 0;
    const sent = typeof m.BHasServerAcknowledged === "function" ? m.BHasServerAcknowledged() : true;
    return {
      id: own ? "e" + m.m_iLocalEchoID : String(m.UniqueKey()),
      mine: m.unAccountID === self, at: Number(m.rtTimestamp) || 0, text: lcoWords(m.strMessage),
      is: failed ? "failed" : sent ? "sent" : "sending",
    };
  }

  /* A conversation on Foyer's screen: loaded, its lines passed on, and read by the user. */
  function buildOpen(a, account) {
    const c = a.ChatStore.GetFriendChat(account);
    if (!c) return null;
    if (!c.m_bChatLogsLoaded) Promise.resolve(c.LoadChatLogs()).then(flushSoon, (err) => log("a chat did not load", String(err)));
    const wanted = Math.max(0, ...live().filter((x) => lcoAccount(x.open) === account).map((x) => Number(x.older) || 0));
    const had = older.get(account) || 0;
    const loading = Number(c.m_nLoadingHistoryInProgressCount) > 0;
    const all = c.chat_messages.filter((m) => !(typeof m.BIsServerMessage === "function" && m.BIsServerMessage()) && m.strMessage);
    const show = Math.min(LCO_LINES_MAX, LCO_LINES + wanted * LCO_LINES_MORE);
    if (wanted > had && !loading) {
      older.set(account, wanted);
      if (all.length < show && c.IsMoreHistoryAvailable()) c.LoadMoreHistory().then(flushSoon, () => {});
    }
    const ready = !!c.m_bReceivedChatLogs;
    if (ready && Number(c.m_cUnreadChatMessages) > 0) c.OnActivate(); /* the user has it open: read */
    const self = a.FriendStore.self.accountid;
    return {
      id: lcoSteam64(account), ready, loading,
      more: show < LCO_LINES_MAX && (all.length > show || !!c.IsMoreHistoryAvailable()),
      lines: all.slice(-show).map((m) => lineOf(m, self)),
    };
  }

  /* ---- playing together ---- */

  /* The game the user is in, as Steam knows it. Steam's friends list forgets the game of somebody it counts as offline, an invisible user
   * too: then the one that runs on this PC. */
  function gameNow(a) {
    const p = a.FriendStore.self && a.FriendStore.self.persona;
    const app = Number(p && p.m_unGamePlayedAppID) || 0;
    const id = p && p.m_gameid ? String(p.m_gameid) : "0";
    if (app || id !== "0") {
      const lobby = p.m_game_lobby_id ? String(p.m_game_lobby_id) : "0";
      return { app, id: id !== "0" ? id : String(app), lobby: lobby !== "0" ? lobby : "", connect: p.connect_string || "" };
    }
    const r = deps.running ? deps.running() : null;
    return r && r.id ? { app: Number(r.app) || 0, id: String(r.id), lobby: "", connect: "" } : null;
  }

  /* Steam's group for playing the user's own game over the internet (Remote Play Together) */
  function hosted(a, id) {
    const s = a.RemotePlayStore;
    return s && typeof s.GetGroupForHostedGameID === "function" ? s.GetGroupForHostedGameID(id) || null : null;
  }

  /* The ways into this game, in the order of Steam's own friend menu: its lobby, the words it wants to be joined with, and the stream. */
  async function waysOf(a, g) {
    const out = { id: g.id, app: g.app, how: "", word: "", stream: false };
    if (g.app && g.lobby) {
      out.how = "lobby";
      out.word = g.lobby;
    } else if (g.app) {
      let own = "";
      try {
        own = (deps.connectString && (await deps.connectString(g.app))) || "";
      } catch (err) {
        /* an older Steam: what the friends list says of it then */
      }
      out.word = own || g.connect;
      out.how = out.word ? "game" : "";
    }
    try {
      out.stream = !!(a.RemotePlayStore && (await a.RemotePlayStore.BCanCreateInviteForGame(g.id, false)) && hosted(a, g.id));
    } catch (err) {
      /* not over the internet then */
    }
    return out;
  }

  /* keeps `play` up to date; what is asked of Steam is answered later, and reported then */
  function lookPlay(a) {
    const g = gameNow(a);
    if (!g) {
      play = null;
      playKey = "";
      asked.clear();
      return;
    }
    if (!play || play.id !== g.id) {
      play = { id: g.id, app: g.app, how: "", word: "", stream: false };
      playKey = "";
      asked.clear();
    }
    const key = [g.id, g.lobby, g.connect].join(" ");
    if (playing || (key === playKey && deps.now() - playAt < LCO_PLAY_EVERY_MS)) return;
    playing = true;
    playKey = key;
    playAt = deps.now();
    waysOf(a, g).then(
      (w) => {
        playing = false;
        if (!play || play.id !== w.id) return;
        const other = play.how !== w.how || play.stream !== w.stream;
        play = w;
        if (other) flushSoon();
      },
      (err) => {
        playing = false;
        log("the game was not looked at", String(err));
      },
    );
  }

  /* who was asked into the game that runs now: by the game's own invitation, and over the internet (what Steam's own windows did counts) */
  function buildAsked(a) {
    const out = [...asked].map(([account, x]) => ({ id: lcoSteam64(account), how: "invite", at: x.at, in: false }));
    const group = play && hosted(a, play.id);
    for (const s of group && typeof group.GetAllSessions === "function" ? group.GetAllSessions() : []) {
      const account = s && s.bSession && s.playerID && !s.bGuest ? lcoAccount(s.playerID.steamid) : 0;
      if (account) out.push({ id: lcoSteam64(account), how: "stream", at: 0, in: !!s.bJoined });
    }
    return out;
  }

  const pause = (ms) => new Promise((done) => deps.schedule(done, ms));

  /* The user asks a friend into the game they saw on the screen (`cmd.text`, its app id). */
  async function invite(a, cmd, account) {
    const f = a.FriendStore.GetFriendIfCached(account);
    if (!f) return "not-friends";
    if (!f.persona.is_online) return "offline";
    const g = gameNow(a);
    if (!g || (cmd.text !== undefined && cmd.text !== "" && String(cmd.text) !== String(g.app))) return "no-game";
    const w = await waysOf(a, g);
    if (cmd.do === "invite") {
      if (!w.how) return "no-invites";
      if (w.how === "lobby") a.FriendStore.InviteToLobby(f, g.app, w.word);
      else a.FriendStore.InviteToGame(f, g.app, w.word);
      asked.set(account, { at: Math.floor(deps.now() / 1000) });
      return "";
    }
    if (!w.stream) return "no-stream";
    const s = a.RemotePlayStore;
    if (s.HasInviteAndSession(account)) return ""; /* they were asked already */
    /* Steam's own menu wants those ended first: nobody is thrown out of a game by asking somebody else */
    if (s.HasInviteAndSessionForGameIDOtherThan(g.id)) return "elsewhere";
    return resultOf(await hosted(a, g.id).CreateInviteAndSession(account, a.GetDefaultBrowserContext()));
  }

  /* one of Steam's result numbers, 1 is fine; some calls give none */
  const resultOf = (r) => (typeof r === "number" && r !== 1 ? "refused" : "");

  /* Into the game of a friend: by their invitation, or because it is open to friends. */
  async function join(a, account) {
    const inv = inviteOf(account);
    if (inv) {
      if (inv.remoteplayString) {
        /* it runs on their PC; some games may not be streamed into some countries */
        const words = String(inv.remoteplayString).split("&").find((x) => x.startsWith("restricted_countries="));
        const s = a.RemotePlayStore;
        if (s && !(await s.BCanAcceptInviteForGame(String(inv.appID), words ? words.slice(21) : ""))) return "country";
      } else if (!deps.installed(Number(inv.appID) || 0)) {
        return "not-installed";
      }
      inv.AcceptGameInvite();
      return "";
    }
    const p = a.FriendStore.GetFriendIfCached(account);
    const persona = p && p.persona;
    if (!persona || !persona.is_in_joinable_game) return "not-open";
    const game = persona.m_unGamePlayedAppID;
    if (!deps.installed(game)) return "not-installed";
    /* some games say only after a moment how they are joined; Steam has a window "Joining..." for that */
    const until = deps.now() + LCO_JOIN_WAIT_MS;
    const lobby = () => persona.is_in_valid_lobby && persona.m_game_lobby_id;
    while (persona.has_joinable_game_flag && !lobby() && !persona.connect_string) {
      if (deps.now() >= until) return "ask";
      await pause(250);
      if (persona.m_unGamePlayedAppID !== game) return "not-open";
    }
    const id = lcoSteam64(account);
    const connect = persona.connect_string;
    deps.openUrl(lobby() ? `steam://joinlobby/${game}/${lobby()}/${id}` : `steam://rungame/${game}/${id}` + (connect !== undefined ? "/" + encodeURIComponent(connect) : ""));
    return "";
  }

  function build() {
    const out = { v: 1, boot, state: "loading", me: null, friends: [], requests: [], chats: [], open: [], invites: [], play: null, asked: [], notes, acks };
    const a = app();
    if (!a || !a.FriendStore || !a.ChatStore) return out;
    out.state = stateWord(a);
    const self = a.FriendStore.self;
    if (self) {
      out.me = personOf(self);
      if (a.FriendStore.BIsInvisibleMode()) out.me.is = "invisible";
    }
    if (out.state !== "ready") return out;
    if (deps.now() - friendsAt >= LCO_FRIENDS_EVERY_MS) {
      friendsAt = deps.now();
      buildFriends(a);
    }
    out.friends = friends;
    out.requests = requests;
    lookPlay(a);
    if (play) out.play = { app: play.app, game: deps.appName ? deps.appName(play.app) : "", invite: !!play.how, stream: play.stream };
    try {
      out.asked = buildAsked(a);
    } catch (err) {
      /* nobody then */
    }
    if (live().some((x) => x.chats === true)) peek(a);
    for (const account of openAccounts()) {
      const one = buildOpen(a, account);
      if (one) out.open.push(one);
    }
    out.chats = buildChats(a); /* after the open one: it may just have been read */
    try {
      out.invites = a.ChatStore.GameInviteStore.GetPendingInvites(() => true)
        .map((i) => ({ id: lcoSteam64(i.unAccountIDInviter), app: Number(i.appID) || 0, at: Number(i.rtTimestamp) || 0, game: deps.appName ? deps.appName(Number(i.appID)) : "", stream: !!i.remoteplayString }));
    } catch (err) {
      /* none then */
    }
    return out;
  }

  /* ---- what Foyer asks ---- */

  function typing(a) {
    for (const ask of live()) {
      const account = lcoAccount(ask.open);
      const at = Number(ask.typing) || 0;
      if (!account || !at || deps.now() - at > LCO_ASK_ALIVE_MS || typed.get(account) === at) continue;
      typed.set(account, at);
      const c = a.ChatStore.GetFriendChat(account);
      if (c) c.OnTyping(); /* Steam itself says it at most every ten seconds */
    }
  }

  function obey() {
    for (const ask of live()) {
      for (const cmd of Array.isArray(ask.cmds) ? ask.cmds : []) {
        if (!cmd || typeof cmd.n !== "string" || typeof cmd.do !== "string" || doneCmds.has(cmd.n)) continue;
        doneCmds.set(cmd.n, deps.now()); /* before it runs: whatever happens, never twice */
        /* one from before this script began: whether it was done then is not known any more */
        if (!(Math.abs(deps.now() - Number(cmd.at)) < LCO_CMD_ALIVE_MS) || Number(cmd.at) < since) {
          answer(cmd.n, false, "late");
          continue;
        }
        Promise.resolve()
          .then(() => perform(cmd))
          .then(
            (why) => answer(cmd.n, !why, why || ""),
            (err) => {
              log("order failed", cmd.do, String(err));
              answer(cmd.n, false, "failed");
            },
          );
      }
    }
    for (const [n, at] of doneCmds) if (deps.now() - at > LCO_CMD_ALIVE_MS * 8) doneCmds.delete(n);
  }

  function answer(n, ok, why) {
    acks = [...acks, { n, ok, why }].slice(-LCO_ACKS_KEEP);
    friendsAt = 0;
    flushSoon();
  }

  /* does one order; the answer is "" or why not */
  async function perform(cmd) {
    if (cmd.do === "try") {
      const s = store();
      const run = Object.prototype.hasOwnProperty.call(LCO_TRIES, cmd.text) ? LCO_TRIES[cmd.text] : null;
      if (!s || !run) return "unknown";
      const a = app();
      run(s, a && a.FriendStore && a.FriendStore.self ? String(a.FriendStore.self.steamid64) : lcoSteam64(1));
      return "";
    }
    const a = app();
    if (!a || !a.FriendStore || !a.ChatStore || !a.FriendStore.self) return "not-ready";
    if (cmd.do === "status") {
      if (!Object.prototype.hasOwnProperty.call(LCO_STATUS, cmd.text)) return "unknown";
      a.FriendStore.SetUserPersonaState(LCO_STATUS[cmd.text]);
      return "";
    }
    const account = lcoAccount(cmd.who);
    if (!account) return "nobody";
    switch (cmd.do) {
      case "send": {
        const text = typeof cmd.text === "string" ? cmd.text.trim() : "";
        if (!text) return "empty";
        /* only to a friend: Foyer has no way to write to anyone else */
        if (!a.FriendStore.GetFriendIfCached(account)) return "not-friends";
        const c = a.ChatStore.GetFriendChat(account);
        if (!c) return "nobody";
        const sent = c.SendChatMessage(lcoTyped(text));
        if (sent && typeof sent.then === "function") sent.then(flushSoon, flushSoon); /* the line itself says how it went */
        return "";
      }
      case "join":
        return join(a, account);
      case "invite":
      case "stream":
        return invite(a, cmd, account);
      case "unstream": {
        /* only for the game that runs: who plays along is out of it */
        const g = gameNow(a);
        if (!g || !a.RemotePlayStore) return "no-game";
        return resultOf(await a.RemotePlayStore.CancelInviteAndSession(g.id, account));
      }
      case "accept": {
        const got = await a.FriendStore.SendFriendInviteBySteamID(lcoSteam64(account));
        return got && got.eResult !== undefined && got.eResult !== 1 ? "refused" : "";
      }
      case "ignore":
        /* Steam's own "Ignore" of a request: it is dropped, nobody is blocked. Never for a friend. */
        if (a.FriendStore.GetFriendIfCached(account)) return "friends";
        await a.FriendStore.RemoveFriendBySteamID(lcoSteam64(account));
        return "";
      case "steam-chat":
        a.UIStore.ShowFriendChatDialog(a.GetDefaultBrowserContext(), account, true, true);
        return "";
      default:
        return "unknown";
    }
  }

  /* ---- the beat ---- */

  async function tick() {
    if (stopped) return;
    if (ticking) {
      again = true;
      return;
    }
    ticking = true;
    try {
      gate();
      let text = "";
      if (live().length) {
        hold();
        const body = JSON.stringify(build());
        if (body !== lastText) {
          rev += 1;
          lastText = body;
          text = `{"rev":${rev},"at":${deps.now()},` + body.slice(1);
        }
        idle = false;
      } else if (!idle) {
        /* nobody asks any more: Steam is as it was, and no chat is left lying in the file */
        release();
        rev += 1;
        lastText = "";
        text = JSON.stringify({ rev, at: deps.now(), v: 1, boot, state: "idle" });
      }
      const out = await deps.callBackend("Social", { payload: text });
      const got = typeof out === "string" ? JSON.parse(out) : out;
      if (got && typeof got === "object") {
        works = true;
        if (text && !live().length) idle = true;
        const was = live().length;
        asks = { console: got.console || null, overlay: got.overlay || null };
        if (live().length) {
          if (!was) {
            friendsAt = 0;
            idle = false;
            hold(); /* from now on, not from the next beat */
            again = true;
          }
          const a = app();
          if (a && a.FriendStore && a.FriendStore.self && a.ChatStore) typing(a);
          obey();
        }
      } else {
        works = false; /* the backend has no private place for this: the whole part stays off */
        lastText = "";
      }
    } catch (err) {
      works = false;
      lastText = "";
      log("social beat failed", String(err && err.stack ? err.stack : err));
    }
    ticking = false;
  }

  function delay() {
    const now = live();
    if (!store() && deps.now() - since < LCO_COMES_UP_MS) return LCO_FAST_MS;
    if (!works || !now.length) return LCO_IDLE_MS;
    return now.some((x) => x.watch === true || x.open) ? LCO_FAST_MS : LCO_IDLE_MS / 2;
  }

  function loop() {
    if (stopped) return;
    tick()
      .catch((err) => log("social beat failed", String(err)))
      .then(() => {
        arm(again ? LCO_FLUSH_MS : delay());
        again = false;
      });
  }

  function arm(ms) {
    if (stopped) return;
    if (timer !== null) deps.cancel(timer);
    timer = deps.schedule(loop, ms);
  }

  function flushSoon() {
    if (stopped) return;
    if (ticking) {
      again = true;
      return;
    }
    arm(LCO_FLUSH_MS);
  }

  return {
    start: loop,
    stop() {
      stopped = true;
      if (timer !== null) deps.cancel(timer);
      release(true);
    },
    tick,
    delay,
    rev: () => (works ? rev : undefined),
  };
}

/* start once; wait for SteamClient when Steam is still coming up */
function lcoStartBridge() {
  try {
    if (window.__lutrisConsoleBridge) window.__lutrisConsoleBridge.stop();
    if (window.__lutrisConsoleSocial) window.__lutrisConsoleSocial.stop();
    const log = (...a) => console.log("[lutris-console]", ...a);
    const client = () => (typeof SteamClient !== "undefined" ? SteamClient : undefined);
    const social = lcoCreateSocial({
      app: () => window.g_FriendsUIApp,
      store: () => window.NotificationStore,
      callBackend: lcoCallBackend,
      now: () => Date.now(),
      appName: (id) => {
        try {
          const app = window.appStore && window.appStore.GetAppOverviewByAppID(id);
          return (app && app.display_name) || "";
        } catch (err) {
          return "";
        }
      },
      openUrl: (url) => client().URL.ExecuteSteamURL(url),
      /* the game that runs on this PC, whoever started it in Steam */
      running: () => {
        const ui = window.SteamUIStore;
        const app = ui && ui.MainRunningAppID;
        if (!app) return null;
        const o = window.appStore && window.appStore.GetAppOverviewByAppID(app);
        return { app: app < 0x80000000 ? app : 0, id: String((o && o.gameid) || app) };
      },
      /* what a friend's game needs to hear to join this one; the games keep it from everybody else */
      connectString: (app) => {
        const w = client().WebChat;
        return w && typeof w.GetPrivateConnectString === "function" ? w.GetPrivateConnectString(app) : "";
      },
      installed: (id) => {
        const o = window.appStore && window.appStore.GetAppOverviewByAppID(id);
        return !!(o && o.installed);
      },
      schedule: (fn, ms) => setTimeout(fn, ms),
      cancel: (h) => clearTimeout(h),
      log,
    });
    const bridge = lcoCreateBridge({
      steam: client,
      social: social.rev,
      callBackend: lcoCallBackend,
      now: () => Date.now(),
      fetch: typeof fetch === "function" ? (u) => fetch(u, { credentials: "include" }) : undefined,
      DOMParser: typeof DOMParser === "function" ? DOMParser : undefined,
      localize: (token) => (window.LocalizationManager ? window.LocalizationManager.LocalizeString(token, true) : undefined),
      schedule: (fn, ms) => setTimeout(fn, ms),
      cancel: (h) => clearTimeout(h),
      log,
    });
    window.__lutrisConsoleBridge = bridge;
    window.__lutrisConsoleSocial = social;
    bridge.start();
    social.start();
  } catch (e) {
    console.warn("[lutris-console] bridge did not start", e);
  }
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { lcoStripOwn, lcoPlainCommand, lcoComposeOptions, lcoRestoreTarget, lcoLauncherWords, lcoCreateBridge, lcoHtmlToText, lcoAppIdOf, lcoPickTask, lcoPickRequest, lcoStrayCancel, lcoStartKey, lcoStartOf, lcoStartBridge, lcoCreateSocial, lcoAccount, lcoSteam64, lcoTyped, LCO_KINDS, LCO_SILENT };
}

/* the bridge does not depend on Millennium's panel code below working */
lcoStartBridge();

let PluginEntryPointMain = function () {
  return (function (e, api) {
    "use strict";
    const panel = api.definePlugin(() => {
      return {
        title: "Foyer",
        icon: window.SP_REACT.createElement(api.IconsModule.Settings, null),
        content: window.SP_REACT.createElement(
          api.Field,
          {
            label: "Foyer",
            description:
              "Bridges Steam's launch prompts (agreement, which way to start, shader processing), friends, chat and pop-ups to Foyer. Set in Foyer.",
            focusable: false,
          },
        ),
      };
    });
    e.default = panel;
    Object.defineProperty(e, "__esModule", { value: true });
    return e;
  })({}, window.MILLENNIUM_API);
};

function ExecutePluginModule(){let e=window.MILLENNIUM_PLUGIN_SETTINGS_STORE[pluginName];e.OnPluginConfigChange=function(t,n,o){t in e.settingsStore&&(e.ignoreProxyFlag=!0,e.settingsStore[t]=o,e.ignoreProxyFlag=!1)},MILLENNIUM_BACKEND_IPC.postMessage(0,{pluginName:pluginName,methodName:"__builtins__.__millennium_plugin_settings_parser__"}).then(async t=>{"string"==typeof t.returnValue&&(e.ignoreProxyFlag=!0,e.settingsStore=e.DefinePluginSetting(Object.fromEntries(JSON.parse(atob(t.returnValue)).map(e=>[e.functionName,e]))),e.ignoreProxyFlag=!1);let n=PluginEntryPointMain();Object.assign(window.PLUGIN_LIST[pluginName],{...n,__millennium_internal_plugin_name_do_not_use_or_change__:pluginName});let o=await n.default();var i;o&&(i=o)&&void 0!==i.title&&void 0!==i.icon&&void 0!==i.content?(window.MILLENNIUM_SIDEBAR_NAVIGATION_PANELS[pluginName]=o,MILLENNIUM_BACKEND_IPC.postMessage(1,{pluginName:pluginName})):console.warn(`Plugin ${pluginName} does not contain proper SidebarNavigation props and therefor can't be mounted by Millennium. Please ensure it has a title, icon, and content.`)})}ExecutePluginModule();