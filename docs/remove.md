# Removing Foyer

Your games, their save files and your Lutris and Steam libraries stay. So do your clips and screenshots.

Do the steps in this order: Foyer takes its own parts out, so it has to be there still.

## 1. Close Steam and your games

Some parts of Foyer have files in Steam or in the folders of games. They can only be taken out while those are closed.

## 2. Foyer

**AppImage:**

    ~/Applications/Foyer.AppImage --uninstall

If you never ran `--install`, use the AppImage you downloaded. This removes the copy, its menu entries and icons, the entry that starts it at
login, and the older version its updates kept. It leaves alone any file it did not make. Delete the AppImage you downloaded yourself.

**Arch package:**

    lutris-console --components leave
    sudo pacman -R foyer

**Built from source** with `scripts/install.sh`:

    scripts/uninstall.sh

All three also take out the parts of Foyer that were updated or installed on their own:

- the add-on in Steam. Millennium itself stays. The add-on turned off Millennium's plugin `global_launch_options`; turn it on again in Millennium
  if you used it;
- SCSKiller, with its recorder in your games, and PresentMon;
- the controller fix for Monster Hunter Wilds, with its file in the game's folder;
- the Lutris, recorder, Ludusavi, aria2, mpv, yt-dlp and picture chooser of Foyer. The library of Foyer's Lutris stays until you delete it (section 6). A Lutris of
  your system has its own and is not touched;
- the controller service and the recorder's helper, which lie in the system. Your password is asked for, and your system gets back what was there before.
  Where you use our Arch package of the service, it stays: see the next section.

If a part cannot be taken out right now, for example because a game still runs, it says so, and nothing else of Foyer is removed. Do what the line
says and run it again. If another copy of Foyer is on this PC, the parts stay for it.

If Foyer still starts when you sign in, delete `~/.config/autostart/foyer.desktop`.

## 3. The controller service (InputPlumber)

If Foyer is gone already and could not take out what lies in the system, this does it:

    sudo sh /usr/local/lib/foyer-parts/remove

The file is there only while something is left. A Foyer until 0.3.0 did not write it; then:

    sudo rm -f /etc/systemd/system/inputplumber.service.d/zz-foyer-part.conf /etc/systemd/system/foyer-controllers-back.service
    sudo rm -rf /usr/local/lib/foyer-parts
    sudo systemctl daemon-reload

The rest of this section is for the package `foyer-inputplumber`, which the wizard installed until 0.3.0 and you may have built yourself.

If you had InputPlumber before Foyer, put the normal one back:

    sudo pacman -S inputplumber

pacman asks to remove `foyer-inputplumber`. Answer `y`. Then let the normal one take over:

    sudo systemctl try-restart inputplumber

If you did not have it before, remove it:

    sudo systemctl disable --now inputplumber
    sudo pacman -R foyer-inputplumber

## 4. The packages

See which ones of ours you have:

    pacman -Qq | grep '^foyer'

A new Foyer installs none of them: everything comes as its own parts. Version 0.3.0 installed `foyer-recorder` and `foyer-inputplumber`, and until 0.2.4 the
wizard installed more. Remove only the ones you see there, for example:

    sudo pacman -R foyer-recorder

Some of the older ones need more than that:

- `foyer-lutris` took the place of the normal Lutris. `sudo pacman -S lutris` puts that back; pacman asks to remove `foyer-lutris`, answer `y`.
  Your library and settings stay. If `foyer-steamgrid` is there, remove that first:

      /usr/lib/lutris-steamgrid/uninstall.sh
      sudo pacman -R foyer-steamgrid

  If you want the normal Lutris pictures back, first choose "Reset to Lutris covers". Pictures already applied stay.
- `foyer-steaminput`: close the game and take the fix out of its folder first, in this order, because the timer puts it back:

      systemctl --user disable --now steaminput-shim.timer
      steaminput-shim remove --all
      sudo pacman -R foyer-steaminput

- `foyer-ludusavi` leaves your backups and Ludusavi's settings (`~/.config/ludusavi`) where they are.
- SCSKiller of an older Foyer: run `~/.local/bin/SCSKiller-x86_64.AppImage --cli record remove-all`, then delete that file. A file of the same name
  from before is beside it with `.before-foyer` in its name.
- The Steam add-on of an older Foyer: `--steam-addon --uninstall` of the AppImage, or
  `/usr/share/lutris-console/scripts/install-steam-plugin.sh --uninstall`, before you remove Foyer.

## 5. What the setup changed

- A copy of your Lutris library from before is `~/.local/share/lutris-console/backups/pga.db.before-setup`.
- If the wizard renamed a program of your own, `~/.local/bin/lutris.before-foyer`, you can rename it back.
- Ludusavi's backups go on with the Ludusavi of your distribution. The one from Flathub has settings of its own: before it makes a backup, look in its
  window at the folder, at how many backups are kept, and whether the games you left out or added since are there.
- The wizard may have installed other programs from your distribution (Steam, Millennium, Brave Origin, Spotify, and until 0.3.0
  drivers, Lutris, ffmpeg, mpv and yt-dlp). Keep or remove them as you like. It also updated your system, and if you let it, turned on the multilib list, the English (US) locale
  and the Bluetooth service. Those are normal system settings and can stay.
- If you turned off "Guide button focuses Steam" for Foyer, turn it on again in Steam, Settings, Controller.

## 6. Settings and data

This is optional, and it cannot be undone. This removes your Foyer settings, keys and logs:

    rm -r ~/.config/lutris-console ~/.cache/lutris-console ~/.local/state/lutris-console

The folder `~/.local/share/lutris-console` holds everything else. Look into it before you delete it, and copy out what you want to keep:

- `lutris/`: the library and the settings of Foyer's Lutris, with the Wine versions it fetched. The games themselves lie elsewhere, unless you chose
  this folder for one.
- `backups/`: the copies of your Lutris libraries.
- `saves/`: the backups of your saves, if Foyer keeps them in its own folder. Tools › Save backups › Settings › Where and how many says where they are. **Where Ludusavi keeps its own** is another folder, usually `~/ludusavi-backup`, and nothing here deletes it.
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
