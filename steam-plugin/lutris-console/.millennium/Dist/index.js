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
const LCO_VERSION = "0.2.0";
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
    return {
      v: 1, at: deps.now(), ack: lastAck,
      actions: [...actions.values()].map(publishable),
      running: [...running].sort((a, b) => a - b),
    };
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

/* start once; wait for SteamClient when Steam is still coming up */
function lcoStartBridge() {
  try {
    if (window.__lutrisConsoleBridge) window.__lutrisConsoleBridge.stop();
    const bridge = lcoCreateBridge({
      steam: () => (typeof SteamClient !== "undefined" ? SteamClient : undefined),
      callBackend: lcoCallBackend,
      now: () => Date.now(),
      fetch: typeof fetch === "function" ? (u) => fetch(u, { credentials: "include" }) : undefined,
      DOMParser: typeof DOMParser === "function" ? DOMParser : undefined,
      localize: (token) => (window.LocalizationManager ? window.LocalizationManager.LocalizeString(token, true) : undefined),
      schedule: (fn, ms) => setTimeout(fn, ms),
      cancel: (h) => clearTimeout(h),
      log: (...a) => console.log("[lutris-console]", ...a),
    });
    window.__lutrisConsoleBridge = bridge;
    bridge.start();
  } catch (e) {
    console.warn("[lutris-console] bridge did not start", e);
  }
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { lcoStripOwn, lcoPlainCommand, lcoComposeOptions, lcoRestoreTarget, lcoLauncherWords, lcoCreateBridge, lcoHtmlToText, lcoAppIdOf, lcoPickTask, lcoPickRequest, lcoStrayCancel, lcoStartKey, lcoStartOf, lcoStartBridge };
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
              "Bridges Steam's launch prompts (agreement, which way to start, shader processing) to Foyer. Nothing to set.",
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