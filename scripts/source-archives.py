#!/usr/bin/env python3
"""The source archives of the changed programs, which go out beside the downloads of a release.

  scripts/source-archives.py OUT_DIR          one foyer-source-<program>-<version>.tar.gz each, for a release of Foyer
  scripts/source-archives.py OUT_DIR PART     <part>-<version>-source.tar.gz of one part, the name its sheet in
                                              packaging/components gives (docs/components.md, "Publishing")

Each is of the commit its Arch package is built from, without history. With PART only the clone of that one is needed.
The clones are named as for packaging/arch/build.sh: FOYER_ARIA2_CLONE, FOYER_RECORDER_CLONE,
FOYER_INPUTPLUMBER_CLONE, FOYER_LUTRIS_CLONE, FOYER_STEAMGRID_CLONE, FOYER_PRESENTMON_CLONE, FOYER_LUDUSAVI_CLONE,
FOYER_STEAMINPUT_CLONE, and FOYER_SCSKILLER_CLONE.
FOYER_RECORDER_SOURCES names the folder "sources" that packaging/components/recorder.sh made: what is built into the recorder.
The two git crates of InputPlumber come from cargo's store, so InputPlumber must have been built here once.

It stops when an archive would hold the name or a private mail address of whoever made our commits, or a path of
this PC. A folder of /mnt is replaced by /mnt/games first. Nothing in any clone is changed.
"""
import gzip
import hashlib
import io
import json
import os
import pathlib
import pwd
import re
import socket
import subprocess
import sys
import tarfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
ARCH = ROOT / "packaging" / "arch"
HANDLE = "OmenDjinn"


def die(text):
    sys.exit(f"source-archives: {text}")


def git(repo, *args, data=None):
    r = subprocess.run(["git", "-C", str(repo), *args], input=data, capture_output=True)
    if r.returncode:
        die(f"git {args[0]} in {repo}: {r.stderr.decode(errors='replace').strip()}")
    return r.stdout


def clone(name):
    value = os.environ.get(f"FOYER_{name}_CLONE")
    if not value:
        die(f"FOYER_{name}_CLONE names the folder to pack from")
    return pathlib.Path(value)


def pkgbuild(package, key):
    found = re.search(rf"^{key}=(\S+)", (ARCH / package / "PKGBUILD").read_text(), re.M)
    if not found:
        die(f"no {key} in the PKGBUILD of {package}")
    return found.group(1)


def tree(repo, commit, prefix="", want=lambda path: True):
    """The files of a commit as {path: (mode, bytes)}, exactly as git holds them."""
    listed = []
    for line in git(repo, "ls-tree", "-r", "-z", "--full-tree", commit).split(b"\0"):
        if not line:
            continue
        meta, path = line.split(b"\t", 1)
        mode, kind, blob = meta.decode().split()
        path = path.decode()
        if kind == "blob" and want(path):
            listed.append((mode, blob, path))
    stream = io.BytesIO(git(repo, "cat-file", "--batch", data="".join(f"{b}\n" for _, b, _ in listed).encode()))
    files = {}
    for mode, blob, path in listed:
        size = int(stream.readline().split()[2])
        files[prefix + path] = (mode, stream.read(size))
        stream.read(1)
    return files


def submodules(repo, commit, prefix="", want=lambda path: True):
    """The submodules of a commit, and theirs, as far as they are checked out and wanted."""
    files, listed = {}, []
    for line in git(repo, "ls-tree", "-r", "-z", "--full-tree", commit).split(b"\0"):
        if line.startswith(b"160000"):
            meta, path = line.split(b"\t", 1)
            listed.append((path.decode(), meta.split()[2].decode()))
    for path, at in listed:
        sub, full = pathlib.Path(repo) / path, prefix + path
        if not (sub / ".git").exists():
            continue
        files.update(tree(sub, at, full + "/", lambda p, full=full: want(f"{full}/{p}")))
        files.update(submodules(sub, at, full + "/", want))
    return files


def crate(folder, url_name, at):
    """One of InputPlumber's git crates, from cargo's store."""
    store = pathlib.Path(os.environ.get("CARGO_HOME") or pathlib.Path.home() / ".cargo") / "git" / "db"
    for repo in sorted(store.glob(f"{url_name}-*")):
        if subprocess.run(["git", "-C", str(repo), "cat-file", "-e", f"{at}^{{commit}}"], capture_output=True).returncode == 0:
            return tree(repo, at, f"foyer-crates/{folder}/")
    die(f"{url_name} at {at} is not in cargo's store: build foyer-inputplumber once")


# the programs that are built for every distribution: what builds them, beside the PKGBUILD of the Arch package
BUILT_IN_UBUNTU = {
    "foyer-aria2": ["packaging/components/aria2-next.sh"],
    "foyer-recorder": ["packaging/components/recorder.sh"],
    "foyer-inputplumber": ["packaging/components/controllers.sh"],
}


def packaging(package):
    """The build file of our package and what lies beside it."""
    files = {}
    paths = git(ROOT, "ls-files", "-z", "-co", "--exclude-standard", "--", f"packaging/arch/{package}", "packaging/arch/makepkg.conf",
                *BUILT_IN_UBUNTU.get(package, []))
    for path in filter(None, paths.decode().split("\0")):
        source = ROOT / path
        mode = "100755" if os.access(source, os.X_OK) else "100644"
        files[f"foyer-packaging/{source.name}"] = (mode, source.read_bytes())
    return files


# ---- what each program is -------------------------------------------------------------------------------------------

def day(repo, commit):
    return git(repo, "show", "-s", "--format=%cs", commit).decode().strip()


def change_dates(repo, base, commit):
    days = sorted(set(git(repo, "log", "--format=%as", f"{base}..{commit}").decode().split()))
    return ", ".join(days)


def changed_files(repo, base, commit):
    words = {"A": "added", "M": "changed", "D": "removed", "T": "changed"}
    out = []
    for line in git(repo, "diff", "--name-status", "--no-renames", base, commit).decode().splitlines():
        kind, path = line.split("\t", 1)
        out.append(f"- {words.get(kind[0], 'changed')}: {path}")
    return "\n".join(out)


def build_words(package, checkout=True):
    text = "`foyer-packaging/` holds the build file of the Arch package Foyer installs (`PKGBUILD`) and what it needs.\n"
    if checkout:
        var = f"FOYER_{package.removeprefix('foyer-').upper()}_GIT"
        text += f"""The PKGBUILD reads a git repository. To build from this folder, make it one and name it:

```
git init -q && git add -A -f && git commit -qm source
sed -i "s/^_commit=.*/_commit=$(git rev-parse HEAD)/" foyer-packaging/PKGBUILD
cd foyer-packaging && {var}="file://$(realpath ..)" makepkg -s
```
"""
    return text


def document(title, based, dates, words, files, building, more=""):
    changes = "\n".join(f"- {w}" for w in words)
    text = f"""# {title}: what Foyer's copy changes

This is the source of the program as it comes with Foyer. Changed by {HANDLE} (and, where a part was taken from another
branch of the program's project, by its authors). The history is not in this archive.

## Based on

{based}

## When it was changed

{dates}

## What was changed

{changes}
"""
    if files:
        text += f"\n## Which files\n\n{files}\n"
    text += f"\n## Building\n\n{building}"
    if more:
        text += f"\n{more}"
    return text.encode()


def forked(repo, package, base, title, address, base_name, words, building=None, more="", at=None):
    commit = pkgbuild(package, "_commit")
    full = git(repo, "rev-parse", f"{commit}^{{commit}}").decode().strip()
    files = tree(repo, full)
    files.update(packaging(package))
    based = f"{base_name} of {address} ({at or f'commit {base}'}). This archive is our commit {full}."
    files["FOYER-CHANGES.md"] = ("100644", document(
        title, based, change_dates(repo, base, full), words, changed_files(repo, base, full),
        building or build_words(package), more))
    return files, repo, full


def aria2():
    return forked(
        clone("ARIA2"), "foyer-aria2", "v3.1.5", "aria2-next", "https://github.com/AnInsomniacy/aria2-next", "aria2-next 3.1.5",
        ["Downloads with a speed limit go at an even speed: the limit is shared out among the connections of a file.",
         "A file whose server has no ranges fails once its tries are used up, instead of waiting for ever."],
        at="its tag v3.1.5",
        more="The program in the releases is built on Ubuntu 24.04 with `foyer-packaging/aria2-next.sh SOURCE OUT COMMIT`.\n")


def recorder():
    # the libraries that are built into the one for every distribution, as their makers gave them out
    given = os.environ.get("FOYER_RECORDER_SOURCES")
    libraries = sorted(pathlib.Path(given).iterdir()) if given else []
    for name in ("ffmpeg", "x264"):
        if not any(f.name.startswith(f"{name}-") for f in libraries):
            die(f"FOYER_RECORDER_SOURCES names the folder with the source of {name} (packaging/components/recorder.sh makes it)")
    files, repo, full = forked(
        clone("RECORDER"), "foyer-recorder", "b8633f7", "gpu-screen-recorder",
        "https://git.dec05eba.com/gpu-screen-recorder", "gpu-screen-recorder 6.2.2",
        ["Replay mode can be paused, and takes screenshots and reports its state over IPC.",
         "A pause leaves no trace in the clip: the join is settled, a leap of the game after it is repaired with "
         "motion compensated frames or caught up with, and the sound stays with the picture without holes."],
        more="The program that Foyer brings and updates is built on Ubuntu 24.04 with `foyer-packaging/recorder.sh SOURCE VULKAN OUT`. "
             "These are built into it, unchanged; their source is in `libraries/`:\n\n"
             + "".join(f"- {f.name}\n" for f in libraries))
    files.update({f"libraries/{f.name}": ("100644", f.read_bytes()) for f in libraries})
    return files, repo, full


def inputplumber():
    repo = clone("INPUTPLUMBER")
    words = [
        "Input layers: button combinations open them, with events, hold and toggle, and checks of the profile.",
        "D-Bus methods for gyro aiming (gate, right stick offset, mouse motion) and analog trigger gates.",
        "A file in /etc/inputplumber/devices.d replaces the packaged device file of the same name.",
        "Gamepad device nodes are published over D-Bus; dead zones and trigger ranges; stick calibration per profile.",
        "Players keep their seats and can be reordered without rebuilding their pads.",
        "A composite device stops when its last source dies; a crash is survived.",
        "A DualSense works fully over Bluetooth.",
        "steaminput-shim comes along (XInput for Proton games when Steam Input does not reach them).",
    ]
    more = """The two crates InputPlumber takes from git are in `foyer-crates/`, at the commits Cargo.lock names:
evdev 42b58ee08508b7799322a13bf89121a1d29cf0a2 (https://github.com/emberian/evdev) and virtual-usb
5c4c551a23b56f627a36d6775a5876c174be9eb3 (https://github.com/ShadowBlip/virtual-usb-rs). Cargo fetches them by
itself; to build with these copies instead, add to Cargo.toml:

```
[patch."https://github.com/emberian/evdev.git"]
evdev = { path = "foyer-crates/evdev" }
[patch."https://github.com/ShadowBlip/virtual-usb-rs.git"]
virtual-usb = { path = "foyer-crates/virtual-usb-rs" }
```

and leave `--locked` out of the PKGBUILD: `Cargo.lock` changes then. The program that Foyer brings and updates is built on Ubuntu 24.04 with
`foyer-packaging/controllers.sh SOURCE OUT`. The other Rust crates are on https://crates.io at the versions and check sums
in Cargo.lock.
"""
    files, repo, full = forked(repo, "foyer-inputplumber", "0f4b199", "InputPlumber",
                               "https://github.com/ShadowBlip/InputPlumber", "InputPlumber v0.85.0", words, more=more)
    lock = files["Cargo.lock"][1].decode()
    for folder, store, repo_name in (("evdev", "evdev", "evdev"), ("virtual-usb-rs", "virtual-usb-rs", "virtual-usb-rs")):
        at = re.search(rf"/{repo_name}\.git\?rev=[0-9a-f]+#([0-9a-f]{{40}})", lock)
        if not at:
            die(f"Cargo.lock of InputPlumber names no {repo_name}")
        files.update(crate(folder, store, at.group(1)))
    return files, repo, full


def lutris():
    files, repo, full = forked(
        clone("LUTRIS"), "foyer-lutris", "b9320331c", "Lutris", "https://github.com/lutris/lutris", "Lutris v0.5.23",
        ["Uses much less memory while a game runs: the wrapper no longer imports Lutris, less game output is kept, "
         "Vulkan is asked in a short child process, smaller library and store objects, optional parts loaded when used.",
         "The game's exit code is kept, a finished game is not reported as still running, and the runner list request "
         "has a time limit.",
         "It can have a library and settings of its own, beside those of another Lutris on the same PC.",
         "It can run on a Python, GTK and WebKit that come with it, and finds programs that come with it (umu).",
         "The changes of Arch Linux's 0.5.23-2 package are in as well."],
        more="Foyer's helper, which comes with this Lutris when it is updated from within Foyer, is in `foyer-helper/`.\n\n"
             "The part also holds `tools/umu-run`: umu-launcher 1.4.4 (GPL-3.0), the file of its makers with another first line. "
             "It is a zip file with its source in it; <https://github.com/Open-Wine-Components/umu-launcher/tree/1.4.4> has the "
             "whole project. What Lutris runs on (Python, GTK, WebKit) is a part of its own: "
             "<https://github.com/OmenDjinn/foyer/blob/main/docs/sources.md#the-base-of-lutris>.\n")
    for path in filter(None, git(ROOT, "ls-files", "-z", "--", "helper").decode().split("\0")):
        mode = "100755" if os.access(ROOT / path, os.X_OK) else "100644"
        files[f"foyer-{path}"] = (mode, (ROOT / path).read_bytes())
    return files, repo, full


def steamgrid():
    repo = clone("STEAMGRID")
    commit = pkgbuild("foyer-steamgrid", "_commit")
    full = git(repo, "rev-parse", f"{commit}^{{commit}}").decode().strip()
    files = tree(repo, full)
    files.update(packaging("foyer-steamgrid"))
    files.setdefault("LICENSE", files["foyer-packaging/LICENSE"])
    files["FOYER-CHANGES.md"] = ("100644", document(
        "SteamGrid for Lutris",
        f"No other program: it is {HANDLE}'s own code, a mod loaded into Lutris. This is commit {full}.",
        day(repo, full),
        ["Covers, wide covers, heroes and logos for Lutris, and Steam shortcuts.",
         "The Arch package also applies `foyer-packaging/system-folder.patch` (installed for the whole system)."],
        "", build_words("foyer-steamgrid")))
    return files, repo, full


def presentmon():
    repo = clone("PRESENTMON")
    if git(repo, "status", "--porcelain").strip():
        die(f"{repo} has changes that are not committed: the package would not be built from a commit")
    full = git(repo, "rev-parse", "HEAD").decode().strip()
    # as packaging/arch/build.sh: of Granite only what the build reads
    granite = "third_party/pyrofling/Granite/"
    read = tuple(granite + "third_party/" + p for p in
                 ("khronos/vulkan-headers/include/", "khronos/vulkan-headers/LICENSE.md",
                  "khronos/vulkan-headers/LICENSES/", "stb/"))
    files = tree(repo, full)
    files.update(submodules(repo, full, want=lambda p: not p.startswith(granite) or p.startswith(read)))
    files.update(packaging("foyer-presentmon"))
    pins = "\n".join(
        f"- `third_party/{name}`: {address}, commit {git(repo, 'rev-parse', f'HEAD:third_party/{name}').decode().strip()}, unchanged"
        for name, address in (("PresentMon", "https://github.com/GameTechDev/PresentMon"),
                              ("imgui", "https://github.com/ocornut/imgui"),
                              ("pyrofling", "https://github.com/Themaister/pyrofling")))
    days = sorted(set(git(repo, "log", "--format=%as").decode().split()))
    named = f"foyer-presentmon-{pkgbuild('foyer-presentmon', 'pkgver')}"
    files["FOYER-CHANGES.md"] = ("100644", document(
        "presentmon-linux",
        f"{HANDLE}'s own program (https://github.com/OmenDjinn/presentmon-linux). This is commit {full}. It builds on:\n\n{pins}",
        f"Written from {days[0]} to {days[-1]}.",
        ["A Linux front end and Vulkan layer around Intel's PresentMon: frame times, overlay, recording, frame limits.",
         "Of pyrofling's Granite only the Vulkan headers and stb are here: the build reads nothing else of it."],
        "", build_words("foyer-presentmon", checkout=False) +
        "The PKGBUILD takes a tar file of this folder, named as its `source=` says, with a folder of the same name inside:\n\n"
        f"```\ncd .. && tar -czf {named}.tar.gz --transform 's,^[^/]*,{named},' <this folder>\n"
        "```\n\nPut it into `foyer-packaging/` and run `makepkg -s` there.\n"))
    return files, repo, full


def ludusavi():
    return forked(
        clone("LUDUSAVI"), "foyer-ludusavi", "b35d1a6", "Ludusavi", "https://github.com/mtkennerly/ludusavi", "Ludusavi 0.32.2",
        ["Smart sync: the backups of each game are kept the same on several PCs through the user's own cloud, in both directions; "
         "where both sides changed, the user is asked.",
         "Backups can be deleted, here and in the cloud: in the window and with `backups delete`.",
         "The games of whole stores (Steam, GOG, Epic and others) can be left out of the backups, with exceptions: in the window, and as "
         "`backup.filter.stores` in its settings.",
         "Finds the saves of games that were added to Steam by hand, also when the game's list only names its Steam folder.",
         "Takes over the settings of the Flatpak version at its first start, when it has none of its own.",
         "A package can turn off its look for updates and name its desktop entry; both are used in Foyer's package.",
         "The Arch package adds `foyer-packaging/older-math.c`, so that it runs with glibc 2.38."])


def steaminput():
    repo = clone("STEAMINPUT")
    commit = pkgbuild("foyer-steaminput", "_commit")
    full = git(repo, "rev-parse", f"{commit}^{{commit}}").decode().strip()
    files = tree(repo, full)
    files.update(packaging("foyer-steaminput"))
    files["FOYER-CHANGES.md"] = ("100644", document(
        "steaminput-shim",
        f"No other program: it is {HANDLE}'s own code. This is commit {full}.",
        day(repo, full),
        ["Controllers in Proton games that only listen to Steam Input, when Steam does not pass the controller on."],
        "", build_words("foyer-steaminput")))
    return files, repo, full


def scskiller():
    repo = clone("SCSKILLER")
    full = git(repo, "rev-parse", "299f6e46^{commit}").decode().strip()
    base = git(repo, "rev-parse", "70aa79d^{commit}").decode().strip()
    files = tree(repo, full)
    files.update(tree(repo, base, "foyer-upstream-1.4.10/"))
    image = ROOT / "packaging" / "appimage" / "scskiller-image.sh"
    files["foyer-packaging/scskiller-image.sh"] = ("100755", image.read_bytes())
    building = """The program in Foyer's image is built from this folder: the window (`SCSKiller.Ui`), the command line
(`scskiller`), what they share and the .NET 10 runtime beside them (10.0.16), all by the project's own script:

```
build/publish-linux.sh --version 1.4.10 --windows WIN --sums SHA256SUMS --linux-native LINUX
```

`WIN` holds the Windows tools that run under Proton and `LINUX` the four Linux ones. Of these,

- `d3d12.dll`, `d3d9.dll`, `scskiller_ags.dll` and `VkLayer_scskiller.dll` are ours: cross built from `proxy/` with
  clang-cl and the xwin copy of the Windows SDK and CRT (below);
- all others are taken unchanged from `usr/bin/native/` of the published SCSKiller 1.4.10 Linux AppImage:
  `amd_ags_x64.dll`, `fossilize-replay.exe`, `scskiller_warm.exe`, `segheap/scskiller_warm.exe`, `x86/d3d9.dll`,
  `preload/dinput8.dll`, `preload/version.dll`, `preload/winmm.dll`, and for Linux `libVkLayer_scskiller.so`,
  `VkLayer_scskiller.json`, `scskiller_warm`, `fossilize-replay`. Their source is in `foyer-upstream-1.4.10/`
  (commit %s), built as its `build/publish.ps1` and `build/linux-layer.sh` say.

`SHA256SUMS` lists the files of `WIN` as `SCSKiller/native/<file>`. The folder `dist/SCSKiller-linux` that comes out
takes the place of `usr/bin` in the published AppImage, whose start files are kept, and
`foyer-packaging/scskiller-image.sh` packs it: it adds the changed-build notice and a marker that stops SCSKiller's own
updater.

### The cross build, as far as it is known

The toolchain file used for these four DLLs (`clangcl.cmake`) was not kept. What is known of it: the compiler is
clang-cl, the headers and libraries are xwin's (the winrt headers added with `/imsvc <xwin>/sdk/include/winrt`), and
`-DWIN32=ON` has to be passed, or `stubs.asm` is left out. A file written again along these lines is below. It has not
been tried, and a build with it will not be byte for byte the DLLs in the image.

```
set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_C_COMPILER clang-cl)
set(CMAKE_CXX_COMPILER clang-cl)
set(CMAKE_LINKER lld-link)
set(CMAKE_RC_COMPILER llvm-rc)
set(X $ENV{XWIN})
set(inc "/imsvc ${X}/crt/include /imsvc ${X}/sdk/include/ucrt /imsvc ${X}/sdk/include/um \\
/imsvc ${X}/sdk/include/shared /imsvc ${X}/sdk/include/winrt")
set(CMAKE_C_FLAGS_INIT "--target=x86_64-pc-windows-msvc ${inc}")
set(CMAKE_CXX_FLAGS_INIT "--target=x86_64-pc-windows-msvc ${inc}")
set(CMAKE_EXE_LINKER_FLAGS_INIT "/libpath:${X}/crt/lib/x86_64 /libpath:${X}/sdk/lib/um/x86_64 /libpath:${X}/sdk/lib/ucrt/x86_64")
set(CMAKE_SHARED_LINKER_FLAGS_INIT "${CMAKE_EXE_LINKER_FLAGS_INIT}")
```

```
cmake -S proxy -B build-win -DCMAKE_TOOLCHAIN_FILE=clangcl.cmake -DCMAKE_BUILD_TYPE=Release -DWIN32=ON
```

### Parts the build fetches

`proxy/CMakeLists.txt` downloads Fossilize and what its replayer needs (rapidjson, volk, SPIRV-Headers, dirent,
SPIRV-Tools), each at a pinned commit with a SHA-256, then applies `proxy/third_party/fossilize/scskiller.patch`. The
addresses are `https://codeload.github.com/<owner>/<name>/tar.gz/<commit>` with the pins in that file (FZ_SOURCES).
They are not in this archive. AMD's AGS library is fetched the same way and is covered by LICENSE-EXCEPTION.txt.
""" % base
    files["FOYER-CHANGES.md"] = ("100644", document(
        "SCSKiller", f"SCSKiller 1.4.10 of https://github.com/BlueHeisenberg/SCSKiller (commit {base}). This is commit {full}.",
        change_dates(repo, base, full),
        ["The Witcher 3's shader caches of version 6 are read.",
         "The recorder finds Wine when its exports are hidden, hides its modules from RE Engine's anti-tamper, and its "
         "preloader loads under Proton. Proton's newer script is understood.",
         "Recordings can be synced with an rclone remote. The game data folder can be moved.",
         "The command line tool prints status, queue and game data as JSON.",
         "Coverage shows the cache hit rate where the driver caches whole pipelines."],
        changed_files(repo, base, full), building))
    return files, repo, full


def fetched(part, variable):
    """A part that is put together from what others publish: every file as it was fetched, and what builds the part."""
    def collect():
        here = pathlib.Path(os.environ.get(variable, "")).resolve()
        sheets = ROOT / "packaging" / "components"
        files = {"LICENSE": ("100644", (ROOT / "LICENSE").read_bytes())}
        names = []
        for line in (sheets / f"{part}.sources").read_text().splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            name, _, sum_ = line.split()
            path = here / name
            if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != sum_:
                die(f"{part}: {name} is not in {variable}, or is another file: packaging/components/{part}.sh OUT leaves them in OUT.sources")
            files[f"libraries/{name}"] = ("100644", path.read_bytes())
            names.append(name)
        for path in sorted([*sheets.glob(f"{part}.*"), *sheets.glob(f"{part}-*"), *(sheets / part).glob("*")]):
            if path.is_file():
                rel = path.relative_to(sheets)
                files[f"foyer-packaging/{rel}"] = ("100755" if os.access(path, os.X_OK) else "100644", path.read_bytes())
        files["README.md"] = ("100644", (
            f"# What the part \"{part}\" of Foyer is made of\n\n"
            "`libraries/` holds the files as their makers publish them; `foyer-packaging/` is what Foyer adds: the script that builds the part, the\n"
            f"address and the checksum of each file (`{part}.sources`) and the changes, if there are any (`*.patch`).\n\n"
            f"To build it again, in an Ubuntu 24.04: `CACHE=libraries foyer-packaging/{part}.sh OUT`\n\n"
            "Each file in `libraries/` has its own licence in it. What Foyer adds is under the GPL-3.0-only (`LICENSE`).\n").encode())
        commit = git(ROOT, "log", "-1", "--format=%H", "--", f"packaging/components/{part}.sources").decode().strip()
        if not commit:
            die(f"{part}: packaging/components/{part}.sources is not committed yet")
        return files, ROOT, commit
    return collect


PROGRAMS = {  # the name in the archive: (what collects it, the package that has its version)
    "aria2-next": (aria2, "foyer-aria2"),
    "gpu-screen-recorder": (recorder, "foyer-recorder"),
    "inputplumber": (inputplumber, "foyer-inputplumber"),
    "lutris": (lutris, "foyer-lutris"),
    "lutris-steamgrid": (steamgrid, "foyer-steamgrid"),
    "presentmon-linux": (presentmon, "foyer-presentmon"),
    "ludusavi": (ludusavi, "foyer-ludusavi"),
    "steaminput-shim": (steaminput, "foyer-steaminput"),
    "scskiller": (scskiller, None),
    "mpv": (fetched("mpv", "FOYER_MPV_SOURCES"), None),
    "yt-dlp": (fetched("yt-dlp", "FOYER_YT_DLP_SOURCES"), None),
}

# the parts that are updated on their own and whose source goes with them as an archive: the name here
PARTS = {
    "recorder": "gpu-screen-recorder",
    "downloads": "aria2-next",
    "lutris": "lutris",
    "pictures": "lutris-steamgrid",
    "controllers": "inputplumber",
    "steaminput": "steaminput-shim",
    "ludusavi": "ludusavi",
    "scskiller": "scskiller",
    "mpv": "mpv",
    "yt-dlp": "yt-dlp",
}


def sheet_version(name):
    """Of what has no package: the version of its sheet, without our number behind the dash. A new image of ours of the same SCSKiller."""
    if name == "scskiller":
        return "1.4.10"
    says = json.loads((ROOT / "packaging" / "components" / f"{name}.json").read_text())["version"]
    return says.rsplit("-", 1)[0]


def part_version(part, name, version):
    """The version its sheet gives, which has to be the one the package has."""
    says = json.loads((ROOT / "packaging" / "components" / f"{part}.json").read_text())["version"]
    package = PROGRAMS[name][1]
    have = f"{version}-{pkgbuild(package, 'pkgrel')}" if package else says
    if says != have or not says.startswith(version):
        die(f"{part}: its sheet says {says}, the package is {have}")
    return says


# where a program says its own version; those without a line here are not checked
SAYS = {
    "aria2-next": ("CMakeLists.txt", r"VERSION (\d+\.\d+\.\d+)"),
    "gpu-screen-recorder": ("meson.build", r"version : '([^']+)'"),
    "inputplumber": ("Cargo.toml", r'^version = "([^"]+)"'),
    "lutris": ("lutris/__init__.py", r'^__version__ = "([^"]+)"'),
    "lutris-steamgrid": ("lutris_steamgrid/__init__.py", r'^__version__ = "([^"]+)"'),
    "presentmon-linux": ("CMakeLists.txt", r"project\(\S+ VERSION (\S+)"),
    "ludusavi": ("Cargo.toml", r'^version = "([^"]+)"'),
}


def same_version(name, version, repo, commit):
    """The folder an archive is made from can stand on another version than the package was built from."""
    if name not in SAYS:
        return
    path, pattern = SAYS[name]
    found = re.search(pattern, git(repo, "show", f"{commit}:{path}").decode(errors="replace"), re.M)
    if not found or found.group(1) != version:
        die(f"{name}: the package is {version}, but {path} at {commit[:8]} in {repo} says {found.group(1) if found else 'nothing'}")


# ---- what must not go out -------------------------------------------------------------------------------------------

def forbidden(repos):
    """What no archive may hold, taken from this PC when it runs so that none of it is written here."""
    people = set()
    for repo, commit in repos:
        # the newest commit of each is ours, so who made it is who must not be named
        people.update(git(repo, "show", "-s", "--format=%an%x00%ae%x00%cn%x00%ce", commit).decode().strip().split("\0"))
    for key in ("user.name", "user.email"):
        people.add(subprocess.run(["git", "config", "--global", key], capture_output=True, text=True).stdout.strip())
    account = pwd.getpwuid(os.getuid())
    full_name = account.pw_gecos.split(",")[0]
    people.add(full_name)
    words = set()
    for value in people:
        value = value.strip()
        if not value or value == HANDLE or value.endswith("noreply.github.com") or value in ("GitHub", "noreply@github.com"):
            continue
        words.add(value)
        if "@" not in value:
            words.update(part for part in value.split() if len(part) >= 4)
    words.add(account.pw_name)
    host = socket.gethostname()
    if host not in ("localhost", "archlinux", "cachyos"):
        words.add(host)
    patterns = [rb"(?<![A-Za-z0-9])" + re.escape(w.encode()) + rb"(?![A-Za-z0-9])" for w in sorted(words) if len(w) >= 3]
    paths = [str(pathlib.Path.home()), f"/home/{account.pw_name}", "/tmp/claude-"]
    patterns += [re.escape(p.encode()) for p in paths]
    patterns += [rb"/mnt/" + re.escape(d.encode()) + rb"/" for d in drives()]
    return re.compile(b"|".join(patterns), re.I)


def drives():
    try:
        return [d for d in os.listdir("/mnt") if d != "games"]
    except OSError:
        return []


def clean(files):
    replaced = []
    if drives():
        mounted = re.compile(rb"/mnt/(" + b"|".join(re.escape(d.encode()) for d in drives()) + rb")(?![A-Za-z0-9_-])")
        for path, (mode, data) in files.items():
            new = mounted.sub(b"/mnt/games", data)
            if new != data:
                files[path] = (mode, new)
                replaced.append(path)
    return replaced


def pack(files, top, stamp, out):
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.GNU_FORMAT) as tar:
        for path in sorted(files):
            mode, data = files[path]
            entry = tarfile.TarInfo(f"{top}/{path}")
            entry.mtime, entry.uid, entry.gid = stamp, 0, 0
            if mode == "120000":
                entry.type, entry.linkname, entry.mode = tarfile.SYMTYPE, data.decode(), 0o777
                tar.addfile(entry)
            else:
                entry.size, entry.mode = len(data), 0o755 if mode == "100755" else 0o644
                tar.addfile(entry, io.BytesIO(data))
    with open(out, "wb") as f, gzip.GzipFile(filename="", mode="wb", fileobj=f, mtime=0) as z:
        z.write(raw.getvalue())


def main():
    part = sys.argv[2] if len(sys.argv) == 3 else None
    if len(sys.argv) not in (2, 3) or (part and part not in PARTS):
        die(f"usage: scripts/source-archives.py OUT_DIR [{'|'.join(PARTS)}]")
    out = pathlib.Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    made = {}
    for name, (collect, package) in PROGRAMS.items():
        if part and name != PARTS[part]:
            continue
        version = pkgbuild(package, "pkgver") if package else sheet_version(name)
        made[name] = (version, *collect())
        same_version(name, version, *made[name][2:])
    refused = forbidden([(repo, commit) for _, _, repo, commit in made.values()])
    bad = []
    for name, (_, files, _, _) in made.items():
        replaced = clean(files)
        for path in replaced:
            print(f"{name}: {path}: a folder of /mnt replaced by /mnt/games")
        if replaced:
            mode, text = files["FOYER-CHANGES.md"]
            files["FOYER-CHANGES.md"] = (mode, text + (
                "\n## Not as in the commit\n\nIn these files the name of a folder on the builder's PC reads `/mnt/games`; "
                "nothing else differs:\n\n" + "".join(f"- {path}\n" for path in replaced)).encode())
        for path, (_, data) in sorted(files.items()):
            for text in (path.encode(), data):
                hit = refused.search(text)
                if hit:
                    line = text.count(b"\n", 0, hit.start()) + 1
                    bad.append(f"{name}: {path}:{line}: {hit.group().decode(errors='replace')!r}")
    if bad:
        die("these must not go out; nothing was written:\n  " + "\n  ".join(bad))
    for name, (version, files, repo, commit) in made.items():
        if part:
            top = f"{part}-{part_version(part, name, version)}-source"
        else:
            top = f"foyer-source-{name}-{version}"
            for old in out.glob(f"foyer-source-{name}-[0-9]*.tar.gz"):
                old.unlink()
        stamp = int(git(repo, "show", "-s", "--format=%ct", commit))
        pack(files, top, stamp, out / f"{top}.tar.gz")
        print(f"{top}.tar.gz  {len(files)} files, commit {commit[:8]}, {time.strftime('%Y-%m-%d', time.gmtime(stamp))}")


if __name__ == "__main__":
    main()
