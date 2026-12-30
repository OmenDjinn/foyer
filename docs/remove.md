# Removing Foyer

Your games, their save files and your Lutris and Steam libraries stay. So do your clips and screenshots.

Do the steps in this order. The first two need Foyer to still be there.
Skip a step if you never installed that part.
If you never ran `--install`, use the AppImage you downloaded where a command says `~/Applications/Foyer.AppImage`.

With the Arch package `foyer`, do step 1, then `sudo pacman -R foyer`, then steps 2 to 5 and step 7. pacman does not let the
other packages go while `foyer` is there.

## 1. The Steam add-on

With the AppImage:

    ~/Applications/Foyer.AppImage --steam-addon --uninstall

With the Arch package:

    /usr/share/lutris-console/scripts/install-steam-plugin.sh --uninstall

Close Steam first, or add `--restart` at the end.

Millennium itself stays. The add-on turned off Millennium's plugin `global_launch_options`; turn it on again in Millennium if you used it.

## 2. SteamGrid artwork

If you installed `foyer-steamgrid`, do this before you give up Foyer's Lutris.
If you want the normal Lutris pictures back, first choose "Reset to Lutris covers". Pictures already applied stay.

    /usr/lib/lutris-steamgrid/uninstall.sh
    sudo pacman -R foyer-steamgrid

Your SteamGridDB key stays in `~/.local/share/lutris/steamgrid`.

## 3. Lutris

Foyer's Lutris replaces your distribution's Lutris. To get the normal one back:

    sudo pacman -S lutris

pacman asks to remove `foyer-lutris`. Answer `y`. Your library and settings stay.
The setup wizard kept a copy of your library from before: `~/.local/share/lutris-console/backups/pga.db.before-setup`.

If the wizard renamed a program of your own, `~/.local/bin/lutris.before-foyer`, you can rename it back.

## 4. InputPlumber (controllers)

If you had InputPlumber before Foyer, put the normal one back:

    sudo pacman -S inputplumber

pacman asks to remove `foyer-inputplumber`. Answer `y`. Then let the normal one take over:

    sudo systemctl try-restart inputplumber

If you did not have it before, remove it:

    sudo systemctl disable --now inputplumber
    sudo pacman -R foyer-inputplumber

If you turned on the Monster Hunter Wilds controller fix, close the game and take the fix out of its folder first. Do it in this order: while the
timer is on, it puts the fix back.

    systemctl --user disable --now steaminput-shim.timer
    steaminput-shim remove --all
    sudo pacman -R foyer-steaminput

## 5. The other packages

See which ones you have:

    pacman -Qq | grep '^foyer'

Remove only the ones you see there, for example:

    sudo pacman -R foyer-recorder foyer-aria2 foyer-presentmon foyer-ludusavi

`foyer-ludusavi` leaves your backups and Ludusavi's settings (`~/.config/ludusavi`) where they are. The Ludusavi of your distribution goes on with both. The one from Flathub has settings of its own: before it makes a backup, look in its window at the folder, at how many backups are kept, and whether the games you left out or added since are there.

The wizard may also have installed other programs from your distribution (Steam, drivers, ffmpeg, mpv, Brave Origin, Spotify, yt-dlp and more) and, where ours could not be installed, Ludusavi from Flathub. Keep or remove them as you like. It also updated your system, and if you let it, turned on the multilib list, the English (US) locale and the Bluetooth service. Those are normal system settings and can stay.

If you turned off "Guide button focuses Steam" for Foyer, turn it on again in Steam, Settings, Controller.

SCSKiller, if you installed it, is the file `~/.local/bin/SCSKiller-x86_64.AppImage`. Delete it. A file of the same name from before is beside it with `.before-foyer` in its name.

## 6. Foyer itself

Close Foyer first.

**AppImage:**

    ~/Applications/Foyer.AppImage --uninstall

This removes that copy, its menu entries and icons, the entry that starts it at login, and the older version its updates kept. It leaves alone any file it did not make. Delete the AppImage you downloaded yourself.

**Arch package:**

    sudo pacman -R foyer

**Built from source** with `scripts/install.sh`:

    scripts/uninstall.sh

If Foyer still starts when you sign in, delete `~/.config/autostart/foyer.desktop`.

## 7. Settings and data

This is optional, and it cannot be undone. This removes your Foyer settings, keys and logs:

    rm -r ~/.config/lutris-console ~/.cache/lutris-console ~/.local/state/lutris-console

The folder `~/.local/share/lutris-console` holds everything else. Look into it before you delete it, and copy out what you want to keep:

- `backups/`: the copies of your Lutris library.
- `saves/`: the backups of your saves, if Foyer keeps them in its own folder. Settings › Save backups › Where and how many says where they are. **Where Ludusavi keeps its own** is another folder, usually `~/ludusavi-backup`, and nothing here deletes it.
- `nxe/my-files/`: music, trailers and pictures you put there yourself.
- `user-assets/`: pictures, sounds, music and fonts you put there for another look, such as Lumen.
- `nxe/avatars/`: the avatars you saved.
- `themes/` and `extensions/`: themes and extensions you added.
- `apps/`: the sign-ins of YouTube and the web browser. If you keep the rest, delete at least this folder.

Then:

    rm -r ~/.local/share/lutris-console

With a build from source, `scripts/uninstall.sh --purge` lists these folders, and `--purge --yes` deletes them. It keeps only `backups/`, so copy your own files (`nxe/my-files/`, `user-assets/`) and avatars out first.

Two small leftovers of the browser app and of the wizard:

    rm -f ~/.config/BraveSoftware/Brave-Origin/NativeMessagingHosts/org.lutrisconsole.browser.json
    rm -r ~/.cache/foyer-setup

The Nexus Mods key is in your system keyring. Delete it with your keyring program, or remove it in Foyer before you uninstall.

## What stays

- Recordings and screenshots: the `Foyer` folders in Videos and Pictures, and `Pictures/Screenshots`.
- Downloads: the `Foyer` folder in your Downloads folder.
