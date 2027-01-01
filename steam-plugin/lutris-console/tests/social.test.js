/* Tests of the friends, chat and pop-up part of .millennium/Dist/index.js with a fake Steam (docs/steam-friends.md).
 * Run: node tests/social.test.js (from the plugin dir). Nothing touches the real machine and no timer starts. */
"use strict";
const fs = require("fs");
const path = require("path");
const vm = require("vm");
const assert = require("assert");

const src = fs.readFileSync(path.join(__dirname, "..", ".millennium", "Dist", "index.js"), "utf8");
function load() {
  const sandbox = {
    module: { exports: {} },
    window: { MILLENNIUM_PLUGIN_SETTINGS_STORE: { "lutris-console": {} }, PLUGIN_LIST: { "lutris-console": {} } },
    MILLENNIUM_BACKEND_IPC: { postMessage: () => new Promise(() => {}) },
    console: { log() {}, warn() {} },
    setTimeout: () => 1,
    clearTimeout() {},
    URL,
  };
  vm.createContext(sandbox);
  vm.runInContext(src, sandbox, { filename: "index.js" });
  return sandbox.module.exports;
}
const api = load();

let count = 0;
const failures = [];
async function test(name, fn) {
  count++;
  try {
    await fn();
  } catch (e) {
    failures.push(name);
    console.log("FAIL " + name + ": " + (e && e.stack));
  }
}
/* values from the other vm context: compared as plain ones */
const same = (a, b, ...m) => assert.deepStrictEqual(JSON.parse(JSON.stringify(a)), b, ...m);

const ANNA = 1001, BEN = 1002, CARA = 1003, STRANGER = 1009, ME = 1000;
const id = (n) => api.lcoSteam64(n);

function person(account, name, o = {}) {
  const persona = Object.assign(
    {
      m_strPlayerName: name, m_strAvatarHash: "a" + account, m_ePersonaState: 1, m_unGamePlayedAppID: 0, last_seen_online: 1699,
      is_ingame: false, is_in_joinable_game: false, GetCurrentGameName: () => o.game || "", GetCurrentGameStatus: () => o.line || "",
    },
    o.persona,
  );
  return { accountid: account, steamid64: id(account), display_name: o.nick || name, nickname: o.nick, persona };
}

/* Steam's own chat, as far as this part looks into it */
function chat(account, o = {}) {
  const c = {
    calls: [], accountid_partner: account, time_last_message: 0, m_cUnreadChatMessages: 0, is_friend_typing: false, is_blocked_friend: false,
    m_strLastMessage: undefined, m_accountIDLastMessage: undefined, m_bChatLogsLoaded: false, m_bReceivedChatLogs: false,
    m_nLoadingHistoryInProgressCount: 0, chat_messages: [], more: false,
    get unread_message_count() { return c.m_cUnreadChatMessages; },
    LoadChatLogs: async () => { c.calls.push("load"); c.m_bChatLogsLoaded = true; c.m_bReceivedChatLogs = true; },
    LoadMoreHistory: async () => { c.calls.push("more"); },
    IsMoreHistoryAvailable: () => c.more,
    OnActivate: () => { c.calls.push("read"); c.m_cUnreadChatMessages = 0; },
    OnTyping: () => c.calls.push("typing"),
    GetLastMessage: () => { c.calls.push("peek"); c.m_strLastMessage = "peeked"; },
    SendChatMessage: async (text) => { c.calls.push(["send", text]); },
  };
  return Object.assign(c, o);
}
const msg = (account, at, text, o = {}) => Object.assign({ unAccountID: account, rtTimestamp: at, unOrdinal: 0, strMessage: text, eErrorSending: 0, BHasServerAcknowledged: () => true, BIsServerMessage: () => false, UniqueKey: () => at }, o);

/* the notification store: its real order of calls (ProcessNotification: BShowToast, then ChooseSound) */
class Store {
  constructor() { this.shown = []; this.sounds = []; this.settings = { online: false }; this.asked = 0; }
  BShowToast(info) { this.asked++; return typeof info.showToast === "function" ? info.showToast(this) : !!info.showToast; }
  ChooseSound(info) { return info.sound || null; }
  Process(type, data, o = {}) {
    const info = Object.assign({ showToast: true, sound: 7 }, o.info);
    const toast = Object.assign({ eType: type, eSource: 1, data, notificationID: 5, bNewIndicator: true }, o.toast);
    return this.ProcessNotification(info, toast, 0);
  }
  ProcessNotification(info, toast) {
    const show = this.BShowToast(info, toast);
    const sound = this.ChooseSound(info, toast);
    if (show) this.shown.push(toast);
    if (sound) this.sounds.push(sound);
    return show;
  }
  TestDownloadComplete(app) { this.Process(1, proto({ appid: app })); }
}
const proto = (o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, () => v]));

function world(o = {}) {
  const calls = [];
  const players = new Map([
    [ME, person(ME, "Me")],
    [ANNA, person(ANNA, "Anna", { game: "Portal 2", line: "Chapter 3", persona: { is_ingame: true, m_unGamePlayedAppID: 620, is_in_joinable_game: true } })],
    [BEN, person(BEN, "Ben", { nick: "Benny", persona: { m_ePersonaState: 0 } })],
    [CARA, person(CARA, "Cara", { persona: { m_ePersonaState: 3 } })],
    [STRANGER, person(STRANGER, "Stranger")],
  ]);
  const friendIds = [CARA, ANNA, BEN];
  const chats = new Map();
  const store = new Store();
  const invites = new Map();
  class UI { ShowAndOrActivateChat(c, x, raise) { calls.push(["window", x.accountid_partner, raise]); return "view"; } ShowFriendChatDialog(c, a) { calls.push(["steam-chat", a]); } }
  const app = {
    ParentalStore: { BIsFriendsBlocked: () => false }, SettingsStore: { IsSteamInTournamentMode: () => false }, CMInterface: { logged_on: true },
    AudioPlaybackManager: { PlayAudioURL: (u) => calls.push(["sound", u]) }, UIStore: new UI(), GetDefaultBrowserContext: () => ({}),
    FriendStore: {
      friends_list_ready: true, self: players.get(ME), BIsOfflineMode: () => false, BIsInvisibleMode: () => false,
      get all_friends() { return friendIds.map((i) => players.get(i)); },
      GetPlayerIfCached: (a) => players.get(a), GetFriendIfCached: (a) => (friendIds.includes(a) ? players.get(a) : null),
      FavoritesStore: { favorites: [{ friend: players.get(BEN) }] },
      FriendGroupStore: { incoming_invites_group: { member_list_unsorted: [] } },
      SetUserPersonaState: (s) => calls.push(["status", s]),
      SendFriendInviteBySteamID: async (i) => (calls.push(["accept", i]), { eResult: o.refuse ? 15 : 1 }),
      RemoveFriendBySteamID: async (i) => void calls.push(["remove", i]),
    },
    ChatStore: {
      FriendChatStore: { GetAllChats: () => [...chats.values()] },
      GetFriendChat: (a) => { if (!chats.has(a)) chats.set(a, chat(a)); return chats.get(a); },
      GameInviteStore: {
        GetPendingInvite: (a) => invites.get(a), GetPendingInvites: (ok) => [...invites.values()].filter((i) => ok(i.unAccountIDInviter)),
      },
    },
  };
  const w = { calls, players, friendIds, chats, store, invites, app, files: [], asks: { console: null, overlay: null }, t: 1_700_000_000_000, opened: [], timers: [], late: [], hang: false, off: false, running: null, missing: [], connect: "", pauses: 0 };
  w.social = api.lcoCreateSocial({
    app: () => w.app, store: () => w.store, boot: "b1", now: () => w.t,
    callBackend: async (m, a) => {
      assert.strictEqual(m, "Social");
      if (w.off) return "null";
      if (w.hang) return new Promise(() => {});
      if (a.payload) w.files.push(JSON.parse(a.payload));
      return JSON.stringify(w.asks);
    },
    appName: (n) => ({ 620: "Portal 2", 570: "Dota 2" })[n] || "",
    openUrl: (u) => w.opened.push(u),
    running: () => w.running, installed: (n) => !w.missing.includes(n), connectString: async (n) => (w.calls.push(["connect?", n]), w.connect),
    schedule: (fn, ms) => { w.timers.push(ms); if (ms === 1000 && w.hang) w.late.push(fn); if (ms === 250) { w.t += ms; w.pauses++; if (w.onPause) w.onPause(); setImmediate(fn); } return w.timers.length; }, cancel() {},
    log: (...a) => process.env.DBG && console.log(...a),
  });
  w.ask = (o2) => { w.asks.console = Object.assign({ v: 1, at: w.t, takes: [], cmds: [] }, o2); };
  w.beat = async (ms = 1000) => { w.t += ms; for (const k of ["console", "overlay"]) if (w.asks[k] && w.asks[k].keep !== false) w.asks[k].at = w.t; await w.social.tick(); await new Promise((r) => setImmediate(r)); };
  w.last = () => w.files[w.files.length - 1];
  return w;
}
const settle = async () => { for (let i = 0; i < 80; i++) await new Promise((r) => setImmediate(r)); };
/* the user plays Portal 2; Steam's Remote Play part with one group of theirs */
function plays(w, o = {}) {
  Object.assign(w.players.get(ME).persona, { m_unGamePlayedAppID: 620, m_gameid: "620", is_ingame: true }, o.persona);
  for (const a of [ANNA, BEN, CARA]) w.players.get(a).persona.is_online = w.players.get(a).persona.m_ePersonaState !== 0;
  w.app.FriendStore.InviteToGame = (f, app, word) => w.calls.push(["game", f.accountid, app, word]);
  w.app.FriendStore.InviteToLobby = (f, app, lobby) => w.calls.push(["lobby", f.accountid, app, lobby]);
  w.sessions = [];
  const group = {
    GetAllSessions: () => w.sessions,
    CreateInviteAndSession: async (a) => { w.calls.push(["stream", a]); if (w.streamSays === undefined) w.sessions.push({ bSession: true, bJoined: false, bGuest: false, gameID: "620", playerID: { steamid: id(a), guestid: 0 } }); return w.streamSays; },
  };
  w.app.RemotePlayStore = {
    BCanCreateInviteForGame: async (g) => (w.calls.push(["can?", g]), !!o.stream), GetGroupForHostedGameID: (g) => (g === "620" && !o.noGroup ? group : undefined),
    HasInviteAndSession: (a) => w.sessions.some((s) => s.playerID.steamid === id(a)), HasInviteAndSessionForGameIDOtherThan: () => !!w.other,
    CancelInviteAndSession: async (g, a) => { w.calls.push(["unstream", g, a]); w.sessions = w.sessions.filter((s) => s.playerID.steamid !== id(a)); return 1; },
    BCanAcceptInviteForGame: async (g, c) => (w.calls.push(["may?", g, c]), !w.country),
  };
}
const did = (w) => w.calls.filter((c) => !["can?", "connect?", "window"].includes(c[0]));
const cmd = (w, n, what, o = {}) => Object.assign({ n, at: w.t, do: what }, o);

(async () => {
  await test("nobody asks: Steam is left alone and the file says so", async () => {
    const w = world();
    await w.beat();
    assert.strictEqual(w.last().state, "idle");
    await w.beat();
    assert.strictEqual(w.files.length, 1);
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(ANNA), body: "hi" })), true);
    assert.deepStrictEqual(w.store.sounds, [7]);
    assert.ok(!Object.prototype.hasOwnProperty.call(w.app.UIStore, "ShowAndOrActivateChat"));
    assert.strictEqual(w.social.delay(), 2000);
  });

  await test("the friends: names, state, game, stars, last seen", async () => {
    const w = world();
    w.ask({});
    await w.beat();
    await w.beat();
    const f = w.last();
    assert.strictEqual(f.state, "ready");
    assert.strictEqual(f.me.name, "Me");
    same(f.friends.map((x) => x.name), ["Anna", "Ben", "Cara"]);
    same(f.friends[0], { id: id(ANNA), name: "Anna", nick: "", pic: "a1001", is: "online", app: 620, game: "Portal 2", line: "Chapter 3", join: true });
    same(f.friends[1], { id: id(BEN), name: "Ben", nick: "Benny", pic: "a1002", is: "offline", seen: 1699, fav: true });
    assert.strictEqual(f.friends[2].is, "away");
    const n = w.files.length;
    await w.beat();
    assert.strictEqual(w.files.length, n, "nothing new, nothing written");
    assert.strictEqual(w.social.rev(), f.rev);
  });

  await test("a friend who is invisible to nobody else looks offline; blocked, offline and signed out are said", async () => {
    const w = world();
    w.players.get(CARA).persona.m_ePersonaState = 7;
    w.ask({});
    await w.beat(); await w.beat();
    assert.strictEqual(w.last().friends[2].is, "offline");
    w.app.FriendStore.BIsOfflineMode = () => true;
    await w.beat();
    assert.strictEqual(w.last().state, "signed-out");
    same(w.last().friends, []);
    w.app.CMInterface.logged_on = false;
    await w.beat();
    assert.strictEqual(w.last().state, "offline");
    w.app.ParentalStore.BIsFriendsBlocked = () => true;
    await w.beat();
    assert.strictEqual(w.last().state, "blocked");
  });

  await test("a taken message: no window of Steam's, no sound, a note for Foyer", async () => {
    const w = world();
    w.ask({ takes: ["message"] });
    await w.beat();
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(ANNA), title: "Anna", body: "hi there" })), false);
    same(w.store.shown, []);
    same(w.store.sounds, []);
    await w.beat();
    const n = w.last().notes[0];
    assert.strictEqual(n.kind, "message");
    assert.strictEqual(n.who, id(ANNA));
    assert.strictEqual(n.name, "Anna");
    assert.strictEqual(n.text, "hi there");
    assert.strictEqual(n.face, "a1001");
    assert.strictEqual(n.n, 1);
  });

  await test("a kind Foyer does not take stays Steam's, and one nobody knows too", async () => {
    const w = world();
    w.ask({ takes: ["message", "achievement", "quiet", "ours"] });
    await w.beat();
    assert.strictEqual(w.store.Process(1, proto({ appid: 570 })), true);
    for (const type of [24, 26, 33, 999]) assert.strictEqual(w.store.Process(type, proto({})), true, String(type));
    assert.strictEqual(w.store.shown.length, 5);
    assert.strictEqual(w.store.sounds.length, 5);
  });

  await test("Steam's own no stays a no: the user's settings count, and Foyer hears nothing", async () => {
    const w = world();
    w.ask({ takes: ["online"] });
    await w.beat();
    assert.strictEqual(w.store.Process(4, proto({ steamid: id(ANNA) }), { info: { showToast: () => false } }), false);
    assert.strictEqual(w.store.asked, 1, "Steam's rule is asked once: it counts");
    same(w.store.sounds, [], "nor its sound alone");
    await w.beat();
    same(w.last().notes, []);
  });

  await test("quiet kinds and Foyer's own ones are stopped without a note", async () => {
    const w = world();
    w.ask({ takes: ["quiet", "ours"] });
    await w.beat();
    assert.strictEqual(w.store.Process(37, null, { toast: { eSource: 2, data: { item: { body_data: '{"title":"Sale"}' } } } }), false);
    assert.strictEqual(w.store.Process(63, proto({ controller_index: 0 })), false);
    await w.beat();
    same(w.last().notes, []);
  });

  await test("an achievement, a gift, a download, a family request", async () => {
    const w = world();
    w.ask({ takes: ["achievement", "gift", "download", "family", "request"] });
    await w.beat();
    w.store.Process(5, proto({ appid: 620, name: "Wake Up Call", description: "Survive", image_url: "https://x/y.jpg", achieved: true }));
    w.store.Process(5, proto({ appid: 620, name: "Collector", achieved: false, current_progress: 3, max_progress: 10 }));
    w.store.Process(19, null, { toast: { eSource: 2, data: { item: { body_data: JSON.stringify({ gifter_account: String(BEN) }) } } } });
    w.store.Process(1, proto({ appid: 570, dlc_appid: 0 }));
    w.store.Process(2, null, { toast: { eSource: 2, data: { item: { body_data: JSON.stringify({ requestor_id: id(STRANGER), state: 1 }) } } } });
    w.store.Process(47, null, { toast: { eSource: 2, data: { item: { body_data: "{oops" } } } });
    await w.beat();
    const n = w.last().notes;
    same([n[0].title, n[0].text, n[0].pic, n[0].game], ["Wake Up Call", "Survive", "https://x/y.jpg", "Portal 2"]);
    same(n[1].progress, [3, 10]);
    same([n[2].kind, n[2].name], ["gift", "Benny"]);
    same([n[3].kind, n[3].game], ["download", "Dota 2"]);
    same([n[4].kind, n[4].who], ["request", id(STRANGER)]);
    same([n[5].kind, n[5].title], ["family", ""]);
  });

  await test("a message with a game invite is an invite", async () => {
    const w = world();
    w.ask({ takes: ["message", "invite"] });
    await w.beat();
    w.invites.set(ANNA, { unAccountIDInviter: ANNA, appID: 620, rtTimestamp: w.t / 1000 - 1, AcceptGameInvite: () => w.calls.push("took") });
    w.store.Process(8, proto({ steamid: id(ANNA), body: "[gameinvite appid=620][/gameinvite]" }));
    await w.beat();
    same([w.last().notes[0].kind, w.last().notes[0].game], ["invite", "Portal 2"]);
    same(w.last().invites, [{ id: id(ANNA), app: 620, at: w.last().invites[0].at, game: "Portal 2", stream: false }]);
    w.ask({ cmds: [cmd(w, "j1", "join", { who: id(ANNA) })] });
    await w.beat(100);
    assert.ok(w.calls.includes("took"));
  });

  /* a receiver starts anew two seconds after Foyer did, and the add-on looks every two seconds */
  await test("a controller's pop-up before the next beat: Foyer is asked at once", async () => {
    const w = world();
    await w.beat();
    w.ask({ takes: ["ours"] });
    for (const type of [62, 63, 64]) assert.strictEqual(w.store.Process(type, proto({ controller_index: 0 })), false);
    await settle();
    same([w.store.shown, w.store.sounds], [[], []]);
    assert.ok(w.timers.includes(60), "and the next beat comes at once");
    /* another kind does not wait: it would be in Steam's list twice */
    assert.strictEqual(w.store.Process(1, proto({ appid: 570 })), true);
  });

  await test("a controller's pop-up without Foyer, or while it is behind other windows, is Steam's: once, with its sound", async () => {
    for (const takes of [null, []]) {
      const w = world();
      if (takes) w.ask({ takes });
      await w.beat();
      w.store.Process(63, proto({ controller_index: 0 }));
      assert.strictEqual(w.store.shown.length, 0);
      await settle();
      assert.strictEqual(w.store.shown.length, 1);
      same(w.store.sounds, [7]);
      await settle();
      assert.strictEqual(w.store.shown.length, 1);
      /* the user switched it off in Steam: nobody is asked */
      w.store.Process(64, proto({}), { info: { showToast: () => false } });
      await settle();
      assert.strictEqual(w.store.shown.length, 1);
    }
  });

  await test("Foyer is open behind other windows: a controller comes and goes without a word of Steam, all else is Steam's", async () => {
    for (const beats of [0, 1, 3]) {
      const w = world();
      await w.beat(); /* the add-on is there before Foyer */
      const wrote = w.files.length;
      w.ask({ takes: [], pads: true, rest: true });
      for (let i = 0; i < beats; i++) await w.beat();
      w.store.Process(64, proto({ controller_index: 0 }));
      w.store.Process(63, proto({ controller_index: 0 }));
      await settle();
      same([beats, w.store.shown, w.store.sounds], [beats, [], []]);
      w.store.Process(62, proto({ controller_index: 0 }));
      await settle();
      assert.strictEqual(w.store.shown.length, 1, "a low battery is said");
      w.store.Process(1, proto({ appid: 570 }));
      assert.strictEqual(w.store.shown.length, 2);
      /* nothing is read of Steam, and nothing is written, for this */
      assert.strictEqual(w.files.length, wrote);
      assert.strictEqual(w.social.delay(), 2000);
      /* over a game with Steam's own overlay, once the add-on knows */
      if (beats) assert.strictEqual(w.store.BShowToast({ showToast: true }, { eType: 63, eSource: 1, data: proto({}), notificationID: 9 }), false);
    }
  });

  await test("a controller's pop-up is not lost when nobody answers", async () => {
    const w = world();
    w.store.Process(63, proto({}));
    await w.beat();
    w.hang = true;
    w.store.Process(63, proto({}));
    await settle();
    assert.strictEqual(w.store.shown.length, 1);
    w.late.forEach((f) => f());
    assert.strictEqual(w.store.shown.length, 2);
    w.late.forEach((f) => f());
    assert.strictEqual(w.store.shown.length, 2, "once");
    /* over a game with Steam's own overlay it cannot be shown later: it stays as it was */
    w.hang = false;
    const before = w.store.shown.length;
    const toast = { eType: 63, eSource: 1, data: proto({}), notificationID: 9 };
    assert.strictEqual(w.store.BShowToast({ showToast: true }, toast), true);
    assert.strictEqual(w.store.shown.length, before);
  });

  await test("Foyer goes silent: after six seconds Steam's pop-ups are back, chats leave the file", async () => {
    const w = world();
    w.ask({ takes: ["message"], keep: false });
    await w.beat(10);
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(ANNA), body: "one" })), false);
    w.t += 6001;
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(ANNA), body: "two" })), true, "at once, without a beat");
    same(w.store.sounds, [7]);
    await w.social.tick();
    assert.strictEqual(w.last().state, "idle");
    assert.strictEqual(w.last().notes, undefined);
    assert.ok(!Object.prototype.hasOwnProperty.call(w.app.UIStore, "ShowAndOrActivateChat"), "Steam's own method is back");
    assert.strictEqual(w.app.UIStore.ShowAndOrActivateChat({}, chat(ANNA), false), "view");
  });

  await test("only the console says what is taken, an overlay does not", async () => {
    const w = world();
    w.asks.overlay = { v: 1, at: w.t, takes: ["message"], cmds: [] };
    await w.beat();
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(ANNA), body: "hi" })), true);
  });

  await test("Steam's chat window and message sound: not for a new message, still for the user's own click", async () => {
    const w = world();
    w.ask({ takes: ["message"] });
    await w.beat();
    assert.strictEqual(w.app.UIStore.ShowAndOrActivateChat({}, chat(ANNA), false), null);
    assert.strictEqual(w.app.UIStore.ShowAndOrActivateChat({}, chat(ANNA), true), "view");
    w.app.AudioPlaybackManager.PlayAudioURL("https://c/public/sounds/webui/ui_steam_message_old_smooth.m4a");
    w.app.AudioPlaybackManager.PlayAudioURL("https://c/public/sounds/webui/ui_steam_smoother_friend_join.m4a");
    same(w.calls.filter((c) => c[0] === "sound").map((c) => c[1].split("/").pop()), ["ui_steam_smoother_friend_join.m4a"]);
  });

  await test("an open chat: loaded, shown, read, and no note for its messages", async () => {
    const w = world();
    const c = chat(ANNA, { time_last_message: 50, m_cUnreadChatMessages: 2, m_strLastMessage: "yo", m_accountIDLastMessage: ANNA });
    c.chat_messages = [msg(ANNA, 40, "hey"), msg(ME, 45, "x", { m_iLocalEchoID: 3, BHasServerAcknowledged: () => false }), msg(ME, 46, "y", { m_iLocalEchoID: 4, eErrorSending: 2 }), msg(ANNA, 50, "yo"), msg(0, 51, "srv", { BIsServerMessage: () => true })];
    w.chats.set(ANNA, c);
    w.ask({ takes: ["message"], keep: true });
    await w.beat(); await w.beat();
    same(w.last().chats, [{ id: id(ANNA), unread: 2, at: 50, typing: false, said: "yo", mine: false }]);
    same(w.last().open, []);
    assert.ok(!c.calls.includes("read"), "looking at the list reads nothing");
    w.ask({ takes: ["message"], open: id(ANNA), watch: true });
    await w.beat(); await w.beat(300); await w.beat(300);
    const o = w.last().open[0];
    same(o.lines, [
      { id: "40", mine: false, at: 40, text: "hey", is: "sent" }, { id: "e3", mine: true, at: 45, text: "x", is: "sending" },
      { id: "e4", mine: true, at: 46, text: "y", is: "failed" }, { id: "50", mine: false, at: 50, text: "yo", is: "sent" },
    ]);
    same([o.ready, o.more, o.loading], [true, false, false]);
    assert.strictEqual(c.calls.filter((x) => x === "load").length, 1);
    assert.strictEqual(c.calls.filter((x) => x === "read").length, 1);
    assert.strictEqual(w.last().chats[0].unread, 0);
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(ANNA), body: "more" })), false, "held");
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(CARA), body: "me too" })), false);
    await w.beat(300);
    same(w.last().notes.map((n) => n.name), ["Cara"], "a note only for the chat that is not on screen");
    assert.strictEqual(w.social.delay(), 300);
  });

  await test("older lines: from what is loaded, then from Steam, once per ask", async () => {
    const w = world();
    const c = chat(ANNA, { time_last_message: 50, more: true });
    c.chat_messages = Array.from({ length: 80 }, (_, i) => msg(ANNA, i + 1, "m" + i));
    w.chats.set(ANNA, c);
    w.ask({ open: id(ANNA) });
    await w.beat(); await w.beat(300);
    assert.strictEqual(w.last().open[0].lines.length, 60);
    assert.strictEqual(w.last().open[0].more, true);
    w.ask({ open: id(ANNA), older: 1 });
    await w.beat(300); await w.beat(300); await w.beat(300);
    assert.strictEqual(w.last().open[0].lines.length, 80);
    assert.strictEqual(c.calls.filter((x) => x === "more").length, 1);
  });

  await test("sending: once, only to a friend, brackets as typed, and never late", async () => {
    const w = world();
    const c = chat(ANNA);
    w.chats.set(ANNA, c);
    w.ask({ open: id(ANNA), cmds: [cmd(w, "a", "send", { who: id(ANNA), text: " hi [b]you[/b] \\o/ " }), cmd(w, "b", "send", { who: id(STRANGER), text: "hi" }), cmd(w, "c", "send", { who: id(ANNA), text: "  " }), Object.assign(cmd(w, "d", "send", { who: id(ANNA), text: "old" }), { at: w.t - 20000 })] });
    await w.beat(100); await w.beat(300); await w.beat(300);
    same(c.calls.filter((x) => x[0] === "send"), [["send", "hi \\[b]you\\[/b] \\\\o/"]]);
    same(Object.fromEntries(w.last().acks.map((a) => [a.n, a.ok || a.why])), { a: true, b: "not-friends", c: "empty", d: "late" });
  });

  await test("an order from before Steam (re)started this script is not done again", async () => {
    const w = world();
    const c = chat(ANNA);
    w.chats.set(ANNA, c);
    w.ask({ cmds: [Object.assign(cmd(w, "a", "send", { who: id(ANNA), text: "hi" }), { at: w.t - 1 })] });
    await w.beat(100); await w.beat(300);
    same(c.calls.filter((x) => x[0] === "send"), []);
    same(w.last().acks, [{ n: "a", ok: false, why: "late" }]);
  });

  await test("the same order in both files is done once", async () => {
    const w = world();
    const c = chat(ANNA);
    w.chats.set(ANNA, c);
    const one = cmd(w, "same", "send", { who: id(ANNA), text: "x" });
    w.ask({ cmds: [one] });
    w.asks.overlay = { v: 1, at: w.t, cmds: [one] };
    await w.beat(100); await w.beat(300);
    assert.strictEqual(c.calls.filter((x) => x[0] === "send").length, 1);
  });

  await test("typing is told once per time the user typed", async () => {
    const w = world();
    const c = chat(ANNA);
    w.chats.set(ANNA, c);
    w.ask({ open: id(ANNA), typing: w.t });
    await w.beat(100); await w.beat(300); await w.beat(300);
    assert.strictEqual(c.calls.filter((x) => x === "typing").length, 1);
    w.asks.console.typing = w.t;
    await w.beat(300);
    assert.strictEqual(c.calls.filter((x) => x === "typing").length, 2);
  });

  await test("friend requests, status, Steam's own chat window", async () => {
    const w = world();
    w.app.FriendStore.FriendGroupStore.incoming_invites_group.member_list_unsorted = [w.players.get(STRANGER)];
    w.ask({ cmds: [cmd(w, "1", "accept", { who: id(STRANGER) }), cmd(w, "2", "ignore", { who: id(STRANGER) }), cmd(w, "3", "ignore", { who: id(ANNA) }), cmd(w, "4", "status", { text: "invisible" }), cmd(w, "5", "status", { text: "toString" }), cmd(w, "6", "steam-chat", { who: id(ANNA) }), cmd(w, "7", "dance", { who: id(ANNA) })] });
    await w.beat(100); await w.beat(300);
    same(w.last().requests, [{ id: id(STRANGER), name: "Stranger", pic: "a1009" }]);
    same(w.calls.filter((c) => c[0] !== "window"), [["accept", id(STRANGER)], ["remove", id(STRANGER)], ["status", 7], ["steam-chat", ANNA]]);
    same(Object.fromEntries(w.last().acks.map((a) => [a.n, a.why])), { 1: "", 2: "", 3: "friends", 4: "", 5: "unknown", 6: "", 7: "unknown" });
  });

  await test("joining: a lobby, an open server, one that wants to be asked, none", async () => {
    const w = world();
    const p = w.players.get(ANNA).persona;
    const go = async (n) => { w.ask({ cmds: [cmd(w, n, "join", { who: id(ANNA) })] }); await w.beat(100); await w.beat(300); return w.last().acks.find((a) => a.n === n); };
    Object.assign(p, { is_in_valid_lobby: true, m_game_lobby_id: "777" });
    assert.strictEqual((await go("l")).ok, true);
    Object.assign(p, { is_in_valid_lobby: false, connect_string: "+connect 1.2.3.4" });
    assert.strictEqual((await go("s")).ok, true);
    same(w.opened, [`steam://joinlobby/620/777/${id(ANNA)}`, `steam://rungame/620/${id(ANNA)}/%2Bconnect%201.2.3.4`]);
    Object.assign(p, { connect_string: undefined, has_joinable_game_flag: true });
    w.ask({ cmds: [cmd(w, "q", "join", { who: id(ANNA) })], keep: true });
    await w.beat(100);
    await settle();
    await w.beat(100); await w.beat(300);
    assert.strictEqual(w.last().acks.find((a) => a.n === "q").why, "ask");
    assert.strictEqual(w.pauses, 24, "six seconds");
    p.is_in_joinable_game = false;
    assert.strictEqual((await go("n")).why, "not-open");
    assert.strictEqual(w.opened.length, 2);
  });

  await test("joining: a game that says a moment later how it is joined", async () => {
    const w = world();
    const p = w.players.get(ANNA).persona;
    p.has_joinable_game_flag = true;
    w.onPause = () => { if (w.pauses === 3) p.connect_string = "+join 5"; };
    w.ask({ cmds: [cmd(w, "j", "join", { who: id(ANNA) })], keep: true });
    await w.beat(100);
    await settle();
    await w.beat(300);
    same([w.opened, w.last().acks], [[`steam://rungame/620/${id(ANNA)}/%2Bjoin%205`], [{ n: "j", ok: true, why: "" }]]);
  });

  await test("joining: a game that is not installed is not asked of Steam, one on the friend's own PC needs nothing", async () => {
    const w = world();
    plays(w);
    w.missing = [620];
    const go = async (n) => { w.ask({ cmds: [cmd(w, n, "join", { who: id(ANNA) })] }); await w.beat(100); await settle(); await w.beat(300); return w.last().acks.find((a) => a.n === n).why; };
    assert.strictEqual(await go("a"), "not-installed");
    const inv = { unAccountIDInviter: ANNA, appID: 620, rtTimestamp: w.t / 1000, AcceptGameInvite: () => w.calls.push(["took"]) };
    w.invites.set(ANNA, inv);
    assert.strictEqual(await go("b"), "not-installed");
    inv.remoteplayString = "x=1&restricted_countries=ZZ,YY&y=2";
    assert.strictEqual(await go("c"), "");
    assert.strictEqual(w.last().invites[0].stream, true);
    w.country = true;
    assert.strictEqual(await go("d"), "country");
    same(did(w), [["may?", "620", "ZZ,YY"], ["took"], ["may?", "620", "ZZ,YY"]]);
    same(w.opened, []);
  });

  await test("inviting: the lobby first, then what the game says, then what the friends list says", async () => {
    const w = world();
    plays(w, { persona: { m_game_lobby_id: "777" } });
    w.connect = "+own";
    const go = async (n, who = ANNA, o = {}) => { w.ask({ cmds: [cmd(w, n, "invite", Object.assign({ who: id(who), text: "620" }, o))] }); await w.beat(100); await settle(); await w.beat(300); return w.last().acks.find((a) => a.n === n).why; };
    assert.strictEqual(await go("1"), "");
    const me = w.players.get(ME).persona;
    me.m_game_lobby_id = "0";
    assert.strictEqual(await go("2"), "");
    w.connect = "";
    me.connect_string = "+seen";
    assert.strictEqual(await go("3", CARA), "");
    same(did(w), [["lobby", ANNA, 620, "777"], ["game", ANNA, 620, "+own"], ["game", CARA, 620, "+seen"]]);
    same(w.last().asked.map((x) => [x.id, x.how, x.in]), [[id(ANNA), "invite", false], [id(CARA), "invite", false]]);
    me.connect_string = "";
    assert.strictEqual(await go("4"), "no-invites");
    assert.strictEqual(await go("5", BEN), "offline");
    assert.strictEqual(await go("6", STRANGER), "not-friends");
    assert.strictEqual(await go("7", ANNA, { text: "570" }), "no-game", "another game than the one on the screen");
    Object.assign(me, { m_unGamePlayedAppID: 0, m_gameid: "0" });
    assert.strictEqual(await go("8"), "no-game");
    same([did(w).length, w.last().asked, w.last().play], [3, [], null]);
  });

  await test("what the user plays and how friends come into it is in the file, never the words that let somebody in", async () => {
    const w = world();
    plays(w, { stream: true });
    w.connect = "+secret 1234";
    w.ask({ watch: true });
    await w.beat(); await w.beat(); await settle(); await w.beat(300);
    same(w.last().play, { app: 620, game: "Portal 2", invite: true, stream: true });
    assert.ok(!JSON.stringify(w.files).includes("secret"));
    const asked = () => w.calls.filter((c) => c[0] === "connect?").length;
    const had = asked();
    await w.beat(300); await w.beat(300);
    assert.strictEqual(asked(), had, "not at every look");
    await w.beat(3000);
    assert.strictEqual(asked(), had + 1);
    w.players.get(ME).persona.m_game_lobby_id = "9";
    w.connect = "";
    await w.beat(300); await settle(); await w.beat(300);
    same(w.last().play.invite, true, "a lobby that opens is seen at once");
  });

  await test("an invisible user: Steam's list forgets the game, the one that runs here counts", async () => {
    const w = world();
    plays(w, { persona: { m_unGamePlayedAppID: 0, m_gameid: "0" } });
    w.running = { app: 620, id: "620" };
    w.connect = "+own";
    w.ask({ cmds: [cmd(w, "1", "invite", { who: id(ANNA), text: "620" })] });
    await w.beat(100); await settle(); await w.beat(300); await settle(); await w.beat(300);
    same([w.last().acks[0].ok, w.last().play.invite, did(w)], [true, true, [["game", ANNA, 620, "+own"]]]);
  });

  await test("over the internet: asked once, taken back, refused, and never while friends play along elsewhere", async () => {
    const w = world();
    plays(w, { stream: true });
    const go = async (n, what, who = ANNA) => { w.ask({ cmds: [cmd(w, n, what, { who: id(who), text: "620" })] }); await w.beat(100); await settle(); await w.beat(300); return w.last().acks.find((a) => a.n === n).why; };
    assert.strictEqual(await go("1", "stream"), "");
    assert.strictEqual(await go("2", "stream"), "");
    same(did(w), [["stream", ANNA]]);
    same(w.last().asked, [{ id: id(ANNA), how: "stream", at: 0, in: false }]);
    w.sessions[0].bJoined = true;
    await w.beat();
    assert.strictEqual(w.last().asked[0].in, true);
    assert.strictEqual(await go("3", "unstream"), "");
    same([did(w)[1], w.last().asked], [["unstream", "620", ANNA], []]);
    w.streamSays = 2;
    assert.strictEqual(await go("4", "stream"), "refused");
    w.other = true;
    assert.strictEqual(await go("5", "stream", CARA), "elsewhere");
    assert.strictEqual(did(w).length, 3);
  });

  await test("over the internet: not for a game Steam does not stream, nor without a group of Steam's", async () => {
    for (const o of [{}, { stream: true, noGroup: true }]) {
      const w = world();
      plays(w, o);
      w.ask({ cmds: [cmd(w, "1", "stream", { who: id(ANNA), text: "620" })] });
      await w.beat(100); await settle(); await w.beat(300);
      same([w.last().acks[0].why, w.last().play.stream, did(w)], ["no-stream", false, []]);
    }
  });

  await test("the last words of the newest chats: once, and only when the list is shown", async () => {
    const w = world();
    const c = chat(ANNA, { time_last_message: 50 });
    w.chats.set(ANNA, c);
    w.ask({});
    await w.beat(); await w.beat();
    same(c.calls, []);
    w.ask({ chats: true });
    await w.beat(); await w.beat();
    same(c.calls, ["peek"]);
    assert.strictEqual(w.last().chats[0].said, "peeked");
  });

  await test("no private place for the file: the whole part is off", async () => {
    const w = world();
    w.off = true;
    w.ask({ takes: ["message"] });
    await w.beat(); await w.beat();
    assert.strictEqual(w.social.rev(), undefined);
    assert.strictEqual(w.store.Process(8, proto({ steamid: id(ANNA), body: "hi" })), true);
    assert.strictEqual(w.social.delay(), 2000);
  });

  await test("Steam is not ready yet, or has other names inside: no crash, Steam's pop-ups stay", async () => {
    const w = world();
    w.app = undefined;
    w.store = undefined;
    w.ask({ takes: ["message"] });
    await w.beat(); await w.beat();
    assert.strictEqual(w.last().state, "loading");
    w.app = {};
    w.store = {};
    await w.beat();
    assert.strictEqual(w.last().state, "loading");
  });

  await test("a new store after a sign-in is held too, the old one is as it was", async () => {
    const w = world();
    const old = w.store;
    w.ask({ takes: ["download"] });
    await w.beat();
    w.store = new Store();
    await w.beat();
    assert.strictEqual(w.store.Process(1, proto({ appid: 570 })), false);
    assert.ok(!Object.prototype.hasOwnProperty.call(old, "BShowToast"));
    w.social.stop();
    assert.strictEqual(w.store.Process(1, proto({ appid: 570 })), true);
  });

  await test("Steam's test pop-ups by name", async () => {
    const w = world();
    w.ask({ takes: ["download"], cmds: [cmd(w, "t", "try", { text: "download" }), cmd(w, "u", "try", { text: "constructor" })] });
    await w.beat(100); await w.beat(300);
    assert.strictEqual(w.last().notes[0].game, "Dota 2");
    same(w.last().acks.map((a) => a.why).sort(), ["", "unknown"]);
  });

  await test("notes are the last thirty, their numbers go on", async () => {
    const w = world();
    w.ask({ takes: ["download"] });
    await w.beat();
    for (let i = 0; i < 35; i++) w.store.Process(1, proto({ appid: 570 }));
    await w.beat();
    const n = w.last().notes;
    same([n.length, n[0].n, n[29].n], [30, 6, 35]);
  });

  await test("account numbers", async () => {
    assert.strictEqual(api.lcoAccount(String(0x0110000100000001n)), 1);
    assert.strictEqual(api.lcoAccount(5), 5);
    assert.strictEqual(api.lcoAccount("x"), 0);
    assert.strictEqual(api.lcoAccount(undefined), 0);
    assert.strictEqual(api.lcoSteam64(1), String(0x0110000100000001n));
  });

  console.log(`${count} tests, ${failures.length} failed`);
  process.exit(failures.length ? 1 : 0);
})();
