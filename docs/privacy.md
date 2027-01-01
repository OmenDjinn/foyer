# Privacy

Foyer has no account of its own. It has no telemetry, no analytics and no crash reports.
It does use the internet. Every server that is asked sees your IP address.

## What happens without you switching anything on

| What | Who is asked | How to stop it |
|---|---|---|
| Looks for a newer version: shortly after start, then once a day. Nothing about you or your games is sent. | github.com | Settings › Updates › Check every day |
| Reads the list of newer versions of its parts, once a day (the same switch). Nothing about you or your games is sent. | github.com | Settings › Updates › Check every day |
| **Online details**: facts, pictures, news and trailers of the games you look at. On for somebody new; who used Foyer 0.3.0 or an older one keeps what they had. What is sent: the game's name or its number in a store. | Steam, ProtonDB, Lutris, Wikidata, GitHub (a list of anti-cheat games), YouTube (trailers), Gematsu, Siliconera, GamingBolt. IGDB and Twitch only if you enter your own keys. | Settings › Customization › Game page › Online details |
| **Trailers from the Xbox store**, for games Steam does not have. Only while Online details is on. What is sent: the game's name. | Microsoft | Settings › Customization › Game page › Trailers from the Xbox store |
| Cover pictures of the song, while the Spotify app plays | Spotify's picture servers | remove the extension Spotify, or close Spotify |
| Downloads you started and did not finish go on | the servers you downloaded from | cancel the download |
| Foyer Setup looks for system updates when it opens. It changes nothing by doing that. | your distribution's mirrors | do not open Foyer Setup |
| Foyer starts Steam, Lutris and your games. They talk to their own services, under their own rules. | their makers | their own settings |

## What happens only after you switch it on

All of these are off with fresh settings.

| What | Who is asked | What is sent | Switch |
|---|---|---|---|
| Theme music from the internet: the music of **every game in your library** is looked for, by name and release year, by the `yt-dlp` that comes with Foyer. The sound of a trailer can stand in. | YouTube | the names and release years of your games, hidden games too | Settings › Sound › Game themes: "Your files and online" switches it on |
| SteamGridDB pictures, with your own key | steamgriddb.com | the game's name and your key | remove the key |

## What happens only when you use it

- **YouTube and the web browser** run in Brave Origin, which has its own rules. Searches go to Brave Search.
- **Downloads:** the server you download from gets the address you ask for.
- **Mods pages:** Nexus Mods gets the game and mod you look at, the name and version of Foyer, and your own API key once you enter it.
- **Save backups (Ludusavi):** updating its game list downloads it. When you have set up a cloud in Ludusavi and Foyer keeps its backups where Ludusavi keeps its own, new backups go to that cloud too, unless Ludusavi is set not to send them. To keep them on this PC: Settings › Save backups › Cloud › Backups made here. Smart sync runs only when you start it in Ludusavi's window.
- **Steam add-on:** fetches a game's licence text from Steam when Steam asks you to accept it.
- **Extensions:** an extension reaches only the addresses that its permission screen showed. An extension that runs without the sandbox, or starts other programs, is not held to that.
- **Foyer Setup** installs what its pages show, when you press the button: from your distribution, the AUR, Brave's own source and Foyer's project on GitHub.
- **Installing or updating a part or an official extension:** fetches it from github.com.
- **Opening Lutris itself:** Lutris asks lutris.net for its tools and sends your graphics card's ID. It syncs your library if you signed in there.
- **SCSKiller:** it may download a compression library from GitHub. If you open its own window, it fetches shared shader data from api.scskiller.com, and that shows which games you have. Sharing your own data is off.

## The download engine

Downloads are done by `aria2-next`. The engine Foyer starts listens on this PC only (127.0.0.1), on a port and with a secret that are new at every start.
If the download manager Varia is running, Foyer uses Varia's engine on 127.0.0.1:6801 instead. That engine is set up by Varia, not by Foyer.

## What stays on your PC

Foyer uploads none of this.

- **Recordings.** Background recording is off at first. When you switch it on (Settings › Captures › Background recording), the last minutes of the screen and the PC's sound, voice chat too, are kept while a game runs. They are saved only when you ask. The microphone is off unless you switch it on.
- **Clips and screenshots:** the `Foyer` folders in your Videos and Pictures folders, and `Pictures/Screenshots`.
- **Library data, play history and the download list** (with the full links): `~/.local/share/lutris-console`.
- **Settings:** `~/.config/lutris-console`.
- **Cache:** `~/.cache/lutris-console`. **Logs:** `~/.local/state/lutris-console` and the system journal. Logs can name your games and folders.
- **YouTube and browser sign-ins:** `~/.local/share/lutris-console/apps`. They are not protected by your keyring.
- **Keys:** the Nexus Mods key in the system keyring. The IGDB keys in `~/.config/lutris-console/igdb.toml`, the SteamGridDB key in `~/.local/share/lutris-console/lutris/steamgrid/config.json`.

How to delete all of it: [remove.md](remove.md).
