# Parts of Foyer

[Foyer](https://github.com/OmenDjinn/foyer) is a console for your games on Linux. Some of what it uses is updated on its own, without a new Foyer:
the recorder, the downloader, the controller service, Lutris, the themes and others. Their versions lie here, under
[Releases](https://github.com/OmenDjinn/foyer-components/releases).

**You do not need to download anything here yourself.** Foyer shows each part under Settings, Updates, and the official extensions under Extensions. It
fetches a version from here when you ask for it, and goes back to the one before when the new one does not work.

- Each release holds one version of one part: the package, and its source where that is not Foyer's own. The signed list of all versions lies beside it, or in a release of its own named List.
- `components.list` is signed. Foyer uses a file only when the list names it and its checksum is the same.
- What was published is never changed. A version with a fault is called back in the list, and a new one follows.

## Licences

Every package holds the licence of its program. Foyer's own parts are under the GNU GPL, version 3. The others are changed versions of
gpu-screen-recorder, aria2-next, Lutris, InputPlumber, SCSKiller and Ludusavi: `FOYER-CHANGES.md` in each source archive says what was changed and when.
mpv, FFmpeg and yt-dlp are the work of their makers, put together by us.
They are not made or supported by those projects, so please report a fault in them [here at Foyer](https://github.com/OmenDjinn/foyer/issues).
