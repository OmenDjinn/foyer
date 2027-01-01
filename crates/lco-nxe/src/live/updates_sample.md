# Foyer 0.3.0

The parts Foyer is made of now have versions of their own. When one of them breaks or gets better, you update that one, and do not wait for a new Foyer.

If you have an older version, Foyer finds this one by itself: Settings › Updates.

## New

- **Parts are updated one by one.** Settings › Updates lists the recorder, downloads, Lutris, game pictures, controllers, the Steam Input fix, the web browser, game details and the three themes. Each has its version, what is new in it, and its own button.
  - Foyer checks every download, tries the part, and goes back to the version before if it does not start. You can go back by hand, too.
  - It waits while you play, record or download.
  - "Install updates by themselves" does it without asking. It is off until you turn it on.
  - A part is offered only if it fits your Foyer.
- **Official extensions.** PresentMon, SCSKiller, Ludusavi, Spotify and the Steam add-on are optional. They are in Settings › Extensions, in a tab of their own beside the community's. What needs one that is not installed is switched off and says where to get it.
  - **You keep what you have.** What an earlier Foyer Setup installed goes on working and is updated here. Spotify stays on if you had Foyer before.
- **Your friends on Steam.** Who is online, what they play, and a chat, in Foyer and over a game. It needs Steam and the Steam add-on 0.4.0.
  - **Invite them into your game** with X, also to play along on your PC over the internet (Remote Play Together). Y joins theirs.
  - In NXE's guide, the row Friends says how many messages are new.
- **A new download engine**, aria2-next 3.1.5 in place of aria2 1.37. Downloads that an older Foyer began go on where they stopped. A speed limit is steady now.
- **Lumen has a button for your collections** in the library, beside Filter, Sort and Search.
- **When nobody touches the controller**, Foyer shows your games, one blending into the next, in three ways. An OLED mode dims the screen and moves what stands still.
- **Foyer Setup has ten pages in place of thirteen.** One button installs all of a page. Lutris and our InputPlumber come together, and the extensions share a page. It checks that a part is there, that it is the right one, and that it starts.
- **For makers of themes:** the Theme API is 1.63. New are `Friends` with the card for invitations, the settings of the attract mode, and the official extensions with their tabs.

## Repaired

- Foyer records again after a system update that brought another gpu-screen-recorder (6.2.3 to 6.2.5). The repaired recorder comes with this version.
- A recorder that hangs no longer stops Foyer from recording.
- Switches in a list no longer flip while the list scrolls.
- A download from a server that breaks off again and again ends with a message instead of hanging.
- In the library, a collection that was renamed or deleted no longer leaves a list without a tab.

## Changed

- The download is smaller, because the extensions are no longer inside. The wizard fetches those you choose, and needs the internet for them. The other parts come along and install without it.

Do you come from 0.2.3 or older? Then read about [0.2.4](https://github.com/OmenDjinn/foyer/blob/main/docs/releases/0.2.4.md), too.

## Download

Take **`Foyer-0.3.0-x86_64.AppImage`**. Make it executable and start it: a setup wizard explains the rest. [README](https://github.com/OmenDjinn/foyer#readme)

You do not need the other files. `latest.json` and the `.zip` are what Foyer reads when it updates itself, and the `foyer-source-*` files are source code. You can check the files against `SHA256SUMS`.

## Your PC needs

- A 64-bit Intel or AMD processor (x86-64).
- KDE Plasma 6 on Wayland. Plasma 5 (Kubuntu 24.04) and other desktops are not supported.
- A graphics card with Vulkan.
- glibc 2.38 or newer.

On **Arch Linux, CachyOS, EndeavourOS, Garuda and Manjaro** the wizard installs everything. Nobody has tried it on a real PC with the last three yet. Elsewhere it installs Foyer's own parts and names the rest, which you install yourself. You need Lutris 0.5.17 or newer from your distribution there.

## Known limits

- Tested only on Arch-based Linux with an NVIDIA card.
- Lumen and Iris are newer than NXE and less tested.
- The Monster Hunter Wilds fix was played with on one PC only.
- The web browser and YouTube need Brave Origin. Replacing the regular Brave was tried on Arch-based Linux only, not on Debian, Ubuntu or Fedora.
- Our InputPlumber is made from version 0.85.0. It does not know controllers and handhelds that newer versions added.
- Not tested on a Steam Deck. Its built-in controls may be missing from the controller pages.
- The recorder and PresentMon need glibc 2.43, which few systems outside Arch have yet. Where they cannot run, Foyer says so and does not install them.
- Our InputPlumber is a package of your system (Arch only), so an update of it asks for your password.
- The question how a Steam game starts was tried with one real game, in its regular way. Nobody has started a game in VR with it yet.
- Smart sync, and deleting a backup from Ludusavi's cloud, were tried with a folder in place of the cloud. Our package has not been tried between two real PCs with a real cloud service yet.
- MangoHud up to 0.8.4 can crash a game when it is shown or hidden while the game runs. With such a version the row in the guide is grey and says "Needs an update". `packaging/arch/mangohud` in the source builds a repaired 0.8.4 for Arch.
- By default a game is paused when you leave it. Online games may disconnect. You can change this in Settings.
- Without KWin, that pause can freeze a game that is closing.
- Flatpak Lutris and Flatpak Steam are not supported.
- Clips are recorded in HEVC. Some players and websites need extra codecs for it.
- Nexus Mods needs your own API key.
- If you go back to an older Foyer or to the older download engine, unfinished downloads begin again.
- An invitation to a friend, and a friend who plays along over the internet, have not been tried with two real people yet.
- Filters by play time or last start leave Steam games out.
- The DLSS launch options page also shows on AMD and Intel cards, where it does nothing.
- The console clock has 12 hour time only.
- The Cyberpunk 2077 mods extension is not included.
- The list of the parts is signed. Foyer's own updates are not.

To remove Foyer, see [remove.md](https://github.com/OmenDjinn/foyer/blob/main/docs/remove.md). What it sends over the network: [privacy.md](https://github.com/OmenDjinn/foyer/blob/main/docs/privacy.md).

## Source

The source of Foyer is this repository at the tag `v0.3.0`. The source of the changed programs is in the `foyer-source-*.tar.gz` files of this release. Where to get the rest: [docs/sources.md](https://github.com/OmenDjinn/foyer/blob/main/docs/sources.md). Licences: [NOTICE.md](https://github.com/OmenDjinn/foyer/blob/main/NOTICE.md).
