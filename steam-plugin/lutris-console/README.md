# lutris-console (Millennium plugin)

Bridges Steam's own launch prompts to the lutris-console front end, so a Steam game can be started from the
console without Steam's windows coming up. It also hands Steam's friends, chats and pop-ups to the console (see Friends,
chat and pop-ups). It has two parts:

- `.millennium/Dist/index.js` runs inside Steam (SharedJSContext). It watches `SteamClient.Apps` game actions
  and reports them every 300 ms while one is active, every 2 s otherwise.
- `backend/main.lua` writes the report to a file and hands the console's answer back. It also supplies the launch
  wrapper's words and keeps the launch options it replaced, so they can be put back (see Launch wrapper), and it
  keeps the ways to start a game for the console's menu (see Which way to start).

The console side is `crates/lco-core/src/steam_bridge.rs` and `steam_starts.rs` beside it.

## Protocol

Directory: `$XDG_RUNTIME_DIR/lutris-console/steam/` (fallback `/tmp/lutris-console-<uid>/steam`). Inside Steam's pressure-vessel container the backend uses `/run/host/root$XDG_RUNTIME_DIR` when it exists (the container's own `/run/user/<uid>` is private). `answer.json` carries `"at"` (unix ms); the backend drops an answer without it or more than 15 s off, and clears any leftover answer when it loads.

`state.json`, written by the plugin (temporary file, then rename):

```json
{"plugin":"0.4.2","v":1,"at":1700000000000,"ack":null,
 "actions":[{"id":"7","appid":1234,"action":"LaunchApp","task":"ShowEula","request":"ShowEula",
             "done":0,"total":0,"eulas":[{"id":"..","version":3,"url":"..","text":".."}],
             "starts":[],"start":-1,"since":1700000000000}],
 "running":[620]}
```

`answer.json`, written by the console (temporary file, then rename):

```json
{"v":1,"id":"7","do":"eula-accept","nonce":"...","at":1700000000000}
```

`do` is one of `eula-accept`, `eula-decline`, `launch-option` (with `"index"` and `"remember"`), `skip-shaders`,
`cancel`, `show-steam`, `look-start` (with `"appid"`; it belongs to no action). The backend renames
`answer.json` away, reads it, deletes it and returns it to the frontend. The frontend does it once and reports
the nonce as `ack` in the next state. The plugin counts as alive while `at` is under 6 s old; the console falls
back to showing Steam's own dialog when it is not.

## Behaviour

- Agreement (`ShowEula`): the plugin loads the agreement with `LoadEula`, fetches the text, and only then
  publishes the request, so the console never shows an empty agreement. If loading fails the request is
  `ShowEulaUnavailable` (the console treats it as a prompt it cannot show). Accept calls `MarkEulaAccepted` for
  each agreement, then `ContinueGameAction(id, "ShowEula")`. Decline calls `CancelGameAction(id)`. Nothing is
  ever accepted without an answer from the console, and the console asks every time.
- Which way to start (`ShowLaunchOption`): a game with more than one launch option. See below.
- Shaders (`ProcessingShaderCache`): the state carries `done` and `total`. `skip-shaders` calls
  `ContinueGameAction(id, "SkipShaders")`.
- `running` lists the app ids Steam reports as running.
- Steam's own dialog may still exist for a moment (or stay) next to the console's; that is Steam's window and
  is hidden by the console's other steps.

## Friends, chat and pop-ups

Since 0.3.0. The files, the orders and the table of pop-up kinds are in `docs/steam-friends.md`. In short: the console (and
its overlay over a game) writes what it wants to `ask-console.json` and `ask-overlay.json`; while one of them is under 6 s
old the plugin writes `social.json` and stops the pop-ups whose kinds are named there. With no fresh ask nothing is
read and every pop-up is Steam's; only the gate stays wrapped, because a controller's pop-up (62, 63, 64) is asked about at
once: Steam shows it a few milliseconds late unless the console takes it. The plugin never writes a message, answers a
request or changes the status by itself: each comes from an order the user gave, is done once and is dropped when it is
over 15 s old. `social.json` has private words in it, so without `$XDG_RUNTIME_DIR` this part stays off.

## Which way to start

A game can have more than one launch option: a regular one and one for VR, two graphics interfaces, an editor. At
every launch of such a game Steam raises `ShowLaunchOption`. Its own page reads the options
(`GetLaunchOptionsForApp`) and looks whether the user has ticked "Always use this option"; then it goes on with the
remembered one, or asks.

- The plugin reads the same options and the same tick. With nothing remembered it passes the request on, with the
  options in `starts` (`{"index":1,"type":16,"vr":true,"token":"#Steam_LaunchOption_openxr","text":".."}`: `type` is
  Steam's `ELaunchOptionType`, `token` is empty when the words are the game's own, `text` is what Steam's page would
  say) and `start` = -1. A remembered start is Steam's to use: the request is held back, and passed on only when it
  is still open after 10 s (`start` is the remembered index then).
- `launch-option` calls `ContinueGameAction(id, "<index>")`, once, for an index that was in the list. With
  `"remember": true` the choice is stored, else an older one is deleted, as Steam's own page does.
- The tick is kept where Steam keeps it, so it counts in Steam and in the console, and the game's properties in Steam
  show it: `SteamClient.Storage`, key `Apps\<appid>\DefaultLaunchOption\<hash>`, the hash being the 32 bit string hash
  (`h * 31 + c`) of the options as JSON. A game whose options changed is asked about again.
- Steam's own window with the question stands until the console has answered (it is the way out when the console
  cannot show the question, or its options could not be read: `starts` is empty then). After the answer the plugin
  closes it; the cancel a closed window sends is dropped.
- For the console's menu the backend keeps what the plugin learned in `starts.json`, beside `originals.json`:
  `{"v":1,"apps":{"<appid>":{"start":-1,"options":[..]}}}`, for games with two or more options. It is brought up to date
  at every launch that raises the question, and on `look-start`.
- A change made in that menu is in `start-wishes.json` there, `{"v":1,"apps":{"<appid>":1}}` (-1: ask every time),
  written by the console, whether Steam runs or not. `Report` hands it over as `{"do":"start-wishes","apps":{..}}`; the
  plugin tries it at every beat until Steam has it, and `DoneWishes` removes the file.

## Launch wrapper

Steam builds a game's environment itself, so the variables of the console's Launch options (PresentMon, MangoHud,
Proton switches...) cannot come from the console or Lutris process. Instead the console's launch wrapper,
`~/.local/bin/lco-steam-env` (`crates/lco-core/src/steam_env.rs`), goes in front of the launch options of every
Steam game for the one launch, whoever starts it (the console, Lutris's window, Steam's own window). The wrapper
finds the game by its appid in Lutris (`pga.db` and the game files), reads the same levels Lutris does (system,
Steam runner, game), sets them, and runs the rest of the command. When Steam was started by Lutris with a game's
variables (`LUTRIS_GAME_UUID` in the environment), it first takes out every name Lutris or the console could have
put there, so the leak of one game does not reach another. A Steam the console starts can be a lean one (the
setting `steam_lean`): it has memory settings for the C library in `GLIBC_TUNABLES`, which everything Steam starts
gets too, and the wrapper takes exactly that value off again. A launch the plugin leaves untouched keeps it. When the
plugin did not answer after a start of Steam, the console's next start is a normal one. The wrapper writes one line
per launch (names only, no values) to `launcher.log` in the protocol directory.

The backend's `Launcher({"appid":..})` gives `'<HOME>/.local/bin/lco-steam-env' --appid=N` when that file exists
(looked at directly and under `/run/host/root`, for a backend inside Steam's container), else `""`: a missing
program in front of the options would stop the game. The file must start with the four bytes of an ELF program
(`0x7F E L F`), so a directory, an empty file, a text file or a file not yet written is refused too. The backend
cannot see the execute bit; the install script copies the file in atomically so it is never half written.

The frontend wraps `SteamClient.Apps.ContinueGameAction`; at the stage `CreatingProcess` it asks `Launcher` for the
app. With words it reads the app's launch options, puts `<words> ` in front (an old copy of the wrapper's words
out; `%command%` added, the old words after it as the game's arguments, when there was none), saves the original
with `SaveOriginal` and sets the new options. The user's own words stay where they are, `PRESENTMON_*` words too
(a `PRESENTMON_*` word typed into Steam's launch options is the user's: for a plain command it wins over the
console's PresentMon setting of that game).
The user's own `NAME=value` words win over Lutris's values when the options are a plain command (`NAME=value`
words, then program words). When the options hold shell words or a list (`cd x && ...`, `export A=1; ...`,
`exec ...`) the wrapper goes just before `%command%`, and variables set in front of it are only inherited, so a
Lutris value of the same name wins there. Without words, or when anything fails or takes too long (0.8 s backend, 1.5 s reading the
options, 3.5 s all together), the launch goes on untouched. After the game started (`GameActionEnd` of the app,
else after 20 s) the options go back: exactly the original when they still are what the plugin set, otherwise
only the wrapper's words before `%command%` are taken out; everything else stays. A second look 3 s later removes
the wrapper's words again if another plugin put back a copy that had them. If the options could not be read in
time, the wrapper is left out of that launch and one line says so in the Steam log.

This replaces the `global_launch_options` plugin (its `gamelaunch %command%`): the install script turns that one off.

The originals are in `$XDG_STATE_HOME/lutris-console/steam-plugin/originals.json` (default
`~/.local/state/...`, not the runtime directory, so a reboot after a freeze keeps them). At frontend load every
left original is restored by the same rule (`ListOriginals`, then `TakeOriginal` per app).

## Install

`scripts/install-steam-plugin.sh` copies the plugin to `~/.local/share/millennium/plugins/lutris-console`
and enables it in `~/.config/millennium/config.json` (backed up first, edited only while Steam is down).
`--restart` shuts Steam down, installs and starts Steam again (never with `-silent`, which left it windowless and
logged off); `--uninstall` reverses it.

Raise the version with every change, in `plugin.json`, `index.js`, `main.lua` and the example above. Foyer Setup offers its
own copy to everybody whose files are not the same, unless the version there is higher: without a new number an older Foyer
would put its older add-on over a newer one.

## Tests

Run from this folder:

```
node tests/bridge.test.js        # frontend, with a fake SteamClient and a fake MILLENNIUM_BACKEND_IPC
node tests/social.test.js        # friends, chat and pop-ups, with fake stores of Steam
luajit tests/backend_test.lua    # backend, with stub millennium/json/logger/fs/http modules
```

## Caveats

The Steam client's JS API is undocumented. The order of the arguments of the task-change event is not certain,
so the plugin also polls `GetActiveGameActions`, which is the authoritative source. Behaviour inside a live
Steam has to be checked by launching a game that needs an agreement or shader processing.
