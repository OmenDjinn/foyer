# Steam friends, chat and pop-ups in Foyer

What the user asked for (2026-12-31): Steam's friends list in Foyer with chat, and every Steam pop-up replaced by
Foyer's own. The friends list sits where the dashboard each theme is drawn after had it.

Three layers, each with one job:

1. **Steam add-on** (`steam-plugin/lutris-console`, 0.4.0): runs inside Steam. Reads friends and chats, does what
   it is told, stops Steam's pop-ups while Foyer draws them. Decides nothing about looks or words.
2. **Rust** (`lco-core/social.rs` for the files, `lco-core/friends.rs` for the page's state): words, order, sections,
   which notice is shown, what a press does. The console and the overlay over a game use the same code.
3. **Themes**: draw the `Friends` global of Theme API 1.60 (the card about inviting: 1.63).

## 1. Files

Directory: the add-on's own, `$XDG_RUNTIME_DIR/lutris-console/steam/` (mode 0700). All files are written to a
temporary name and renamed. Chats are private: with the `/tmp` fallback directory this whole part stays off.

| File | Writer | When |
|---|---|---|
| `social.json` | add-on | when something in it changed |
| `ask-console.json` | Foyer's console | every 2 s while it wants anything, and at once on a change |
| `ask-overlay.json` | Foyer's overlay over a game | the same |

`state.json` (the launch part) gets one more field, `"social": <rev>`: the number of the newest `social.json`. It is
only there while the social part works. `state.json` is the heartbeat (2 s), so `social.json` needs none.

### 1.1 `social.json`

```json
{"v":1,"rev":12,"at":1700000000000,"boot":"k3j9","state":"ready",
 "me":{"id":"7656..","name":"..","pic":"<hash>","is":"online"},
 "friends":[{"id":"7656..","name":"..","nick":"..","pic":"<hash>","is":"online","app":620,"game":"Portal 2",
             "line":"Chapter 3","seen":1699990000,"join":true,"fav":false}],
 "requests":[{"id":"7656..","name":"..","pic":"<hash>"}],
 "chats":[{"id":"7656..","unread":2,"at":1699999000,"said":"..","mine":false,"typing":false}],
 "open":[{"id":"7656..","ready":true,"more":true,"loading":false,
          "lines":[{"id":"1699999000_0","mine":false,"at":1699999000,"text":"..","is":"sent"}]}],
 "invites":[{"id":"7656..","app":620,"game":"Portal 2","at":1699999000,"stream":false}],
 "play":{"app":620,"game":"Portal 2","invite":true,"stream":false},
 "asked":[{"id":"7656..","how":"invite","at":1699999000,"in":false}],
 "notes":[{"n":41,"type":8,"kind":"message","at":1700000000000,"who":"7656..","name":"..","app":0,"game":"",
           "title":"..","text":"..","pic":""}],
 "acks":[{"n":"c-17-..","ok":true,"why":""}]}
```

- `state`: `ready`, `loading` (list not here yet), `offline` (no connection), `signed-out` (the user is offline in
  Friends & Chat), `blocked` (parental lock, tournament mode), `idle` (nobody asks: the file then has only `v`, `rev`,
  `at`, `boot` and `state`, so no names lie about while Foyer is closed).
- `is`: `online`, `busy`, `away`, `snooze`, `offline`. `invisible` only for `me`.
- `pic`: Steam's picture hash. The picture is `https://avatars.fastly.steamstatic.com/<hash>_full.jpg`.
- `seen`: unix seconds of the last time online, 0 when unknown. `line`: the game's own words for what they do.
- `text` is raw: Steam's square-bracket codes are still in it. Rust turns them into plain words.
- `lines[].is`: `sent`, `sending`, `failed`.
- `notes`: the last 30 pop-ups that were stopped, `n` rises by one. `boot` changes when Steam starts again, and `n`
  starts over with it. The ring outlives a pause between two asks, so a reader shows only notes that are newer than its
  own start and a few seconds old at most. Some have more: `face` (the picture hash of the friend), `group` (true: type 9,
  a group chat), `progress` (`[now, most]` of an achievement that is under way), `count` (items, minutes or percent),
  `stream` (an invitation into a game on the friend's own PC).
  `pic` of an achievement is an address or a path of Steam's own server, that of a screenshot a path of it too.
- `acks`: the last 20 orders that were done.
- `invites[].stream`: the game runs on the friend's PC, the user plays along over the internet (Remote Play Together).
- `play` (0.4.0): the game the user is in, as Steam knows it, `null` without one. `invite`: friends can be asked into it from their
  own PC. `stream`: they can play along in the user's own. The words that let somebody into the game are never in the file.
- `asked` (0.4.0): who was asked into that game. `how`: `invite` or `stream`; `in`: they play along now (only `stream`).

### 1.2 `ask-*.json`

```json
{"v":1,"at":1700000000000,"takes":["message","achievement"],"watch":true,"chats":false,
 "open":"7656..","older":0,"typing":0,
 "cmds":[{"n":"c-17-..","at":1700000000000,"do":"send","who":"7656..","text":".."}]}
```

- An ask counts while `at` is under 6 s old. After that it is as if the file was not there: Steam's own pop-ups come
  back by themselves when Foyer closes or crashes.
- An ask with none of what follows is heard too, once a second: while a game runs Foyer has to know who plays along (`asked`), because
  it does not pause that game.
- `takes`: the kinds Foyer draws right now. Only the console sends it. A kind that is not named stays Steam's.
- `watch`: a friends page or a guide is open: look every 300 ms. `chats`: the conversations are shown, so their last
  words are wanted (Steam loads them).
- `open`: the conversation on screen, while Foyer is in front. The add-on loads it, publishes its lines, marks it read, and makes no note for
  its messages. `older`: how many times the user asked for older lines. `typing`: when the user last typed.
- `cmds`: orders, repeated until they are in `acks`. The add-on does each `n` once and drops one older than 15 s
  or from before it started, so nothing is ever sent twice or late. Foyer gives up after 20 s.

| `do` | with | what |
|---|---|---|
| `send` | `who`, `text` | sends the user's message |
| `join` | `who` | takes the game invite from this friend, or joins their game |
| `invite` (0.4.0) | `who`, `text` | asks a friend into the user's game; `text` is its app id, as the user saw it |
| `stream` (0.4.0) | `who`, `text` | asks them to play along in the user's own copy, over the internet |
| `unstream` (0.4.0) | `who` | takes that back, or ends it |
| `accept` / `ignore` | `who` | answers a friend request |
| `status` | `text` | `online`, `away`, `invisible`, `offline` |
| `steam-chat` | `who` | opens Steam's own chat window (voice, pictures) |
| `try` | `text` | a test pop-up: `message`, `group`, `playing`, `online`, `request`, `voice`, `achievement`, `download`, `gift`, `trade`, `cloud`, `comment`, `sale`, `survey`, `connected` and `battery` (a controller) |

`why` of an order that was not done: `late`, `empty`, `not-friends`, `nobody`, `not-open` (nothing to join), `ask` (their game
wants to be asked first), `refused`, `friends` (not a request: a friend), `unknown`, `not-ready`, `failed`; since 0.4.0 `not-installed`,
`country` (this game may not be streamed here), `offline` (the friend), `no-game` (none runs, or another than the one that was on the
screen), `no-invites`, `no-stream`, `elsewhere` (friends still play along in another game).

**Foyer only sends what the user wrote and sent.** No message, invitation, answer or status goes out by itself.

### 1.3 Playing together

Four ways into a game, in the order of Steam's own friend menu (`waysOf` in the add-on):

1. the user is in a lobby: `FriendStore.InviteToLobby`;
2. the game tells Steam how it is joined: `SteamClient.WebChat.GetPrivateConnectString`, then `FriendStore.InviteToGame`;
3. it tells it all friends: `persona.connect_string`, then the same;
4. the user's copy is played over the internet: `RemotePlayStore.BCanCreateInviteForGame`, and a group of Steam's for the game.

Steam's friends list forgets the game of somebody it counts as offline; for an invisible user the game that runs on this PC is taken
instead (`SteamUIStore.MainRunningAppID`). A game that is not Steam's has none of these ways.

A join goes through the console's own start (start page, controllers, launch options) when the game is in the library: only that it asks
the add-on instead of Lutris. In the game the friend is in too, Steam tells the running game.

## 2. Pop-ups

Steam has one gate for all of them: `NotificationStore.BShowToast(info, toast)`, for the desktop, Big Picture and the
in-game overlay alike. The add-on asks Steam's own rule first (the user's Steam settings, do not disturb, the limits
on "is online"). If Steam would show it and Foyer takes the kind, the answer becomes "no" and a note is written.
The pop-up stays in Steam's own notification list. `ChooseSound` is silenced for it, the message sound of the desktop
is a second one (`AudioPlaybackManager.PlayAudioURL`), and the chat window that Steam opens for a new message is not
opened (`UIStore.ShowAndOrActivateChat` with "do not raise").

| kind | Steam's types | in Foyer |
|---|---|---|
| `message` | 8, 9 | notice, a press opens the chat |
| `invite` | 8 with a game invite | notice, a press opens the chat, where it can be taken |
| `request` | 2, 10 | notice, a press opens the request |
| `playing` / `online` | 3 / 4 | notice, passes by |
| `voice` | 17 | notice, a press opens the chat |
| `achievement` | 5 | the award notice, with its picture |
| `download` | 1, 54 | notice |
| `gift` | 18, 19 | notice |
| `trade` | 29, 60 | notice |
| `cloud` | 15, 16 | notice that stays in the list |
| `family` | 12, 44–49, 51–53 | notice |
| `system` | 6, 7, 22, 36, 38, 61, 66 | notice |
| `capture` | 14, 56, 58 | nothing when Foyer made it, else a notice that passes by (Steam's own F12 key) |
| `community` | 27, 30, 31, 32, 39 | notice |
| `quiet` | 20, 21, 28, 34, 35, 37, 41, 42, 43, 50, 55, 57, 59, 65, 67 | nothing; it is in Steam's list |
| `ours` | 40, 62, 63, 64 | nothing: Foyer shows its own (controllers) |

Left to Steam: 23, 24, 26 (they open a window or need an answer), 33 (the overlay's own hello) and every number this
list does not know. A new kind is never lost, it just looks like Steam.

The console takes the kinds while it is in front, or while a game it started runs and the overlay is there to draw
them. On the desktop, in any other program, Steam's pop-ups are untouched, but for one thing: a controller that came or
went (63, 64) is Foyer's to tell as long as it runs, in front or not (`"pads": true` in the ask, add-on 0.4.2). Foyer is
often open on another screen, and a wireless controller that wakes up goes and comes each time. `"rest": true` says that
nothing else is wanted: the add-on reads and writes nothing then. A low battery (62) is Steam's to say on the desktop.

A controller's pop-ups (62, 63, 64) are asked about at once (since add-on 0.4.1). A receiver that starts anew does so within two
seconds of Foyer's own start, and the add-on looks for Foyer every two seconds: both pop-ups used to slip through. So the
gate stands there all the time and holds these three back for the moment the question takes; if Foyer does not take
them, Steam shows them a few milliseconds late (after one second without an answer, too). They are in no list of
Steam's, so nothing is there twice. The console says what it takes before its window is up.
