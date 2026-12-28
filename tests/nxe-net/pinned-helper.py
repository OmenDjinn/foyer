#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-only
"""The console's real helper on the real Lutris, for the picture walk (run.sh names it in LCO_HELPER_CMD). Only the
options are pinned: what Lutris offers differs from PC to PC (Wine versions, graphics cards, screens), and a picture
must not. So the launch options are tested from the yml file to the screen and back into the file."""

import os
import sys

sys.path.append(os.path.realpath(os.path.join(os.path.dirname(os.path.realpath(__file__)), "../../helper")))

from lco_helper import lutris_side  # noqa: E402

SYSTEM = [
    {"option": "gpu", "section": "Display", "type": "choice", "label": "GPU", "default": "",
     "choices": lambda: [("Auto", ""), ("First card", "card0"), ("Second card", "card1")],
     "help": "The graphics card games use."},
    {"option": "mangohud", "section": "Display", "type": "bool", "label": "Show the FPS counter", "default": False,
     "help": "MangoHud over the game."},
    {"option": "env", "section": "Game execution", "type": "mapping", "label": "Environment variables", "help": ""},
    {"option": "locale", "section": "Game execution", "type": "choice_with_entry", "label": "Locale", "default": "",
     "choices": [("System", ""), ("English (US)", "en_US.utf8"), ("Deutsch", "de_DE.utf8")],
     "help": "The language a game starts in."},
    {"option": "prefix_command", "section": "Game execution", "type": "string", "label": "Command prefix",
     "help": "Put in front of the command that starts the game."},
]
WINE = [
    {"option": "version", "type": "choice", "label": "Wine version", "default": "ge-proton",
     "choices": lambda: [("GE-Proton (Latest)", "ge-proton"), ("Proton Nine", "proton-nine-x86_64"),
                         ("System (9.0)", "system")],
     "help": "The version of Wine that starts the game."},
    {"option": "esync", "type": "bool", "label": "Enable Esync", "default": True, "help": "Faster on many cores."},
    {"option": "dxvk", "section": "Graphics", "type": "bool", "label": "Enable DXVK", "default": True, "help": ""},
    {"option": "dxvk_version", "section": "Graphics", "type": "choice_with_entry", "label": "DXVK version", "default": "",
     "choices": [("Latest", ""), "v2.4", "v2.3.1"], "help": ""},
    {"option": "show_debug", "type": "choice", "label": "Output debugging info", "default": "-all",
     "choices": [("Disabled", "-all"), ("Enabled", ""), ("Show FPS", "+fps")], "help": ""},
]
GAME = [
    {"option": "exe", "type": "file", "label": "Executable", "help": "The game's main file."},
    {"option": "args", "type": "string", "label": "Arguments", "help": "Given to the game when it starts."},
    {"option": "working_dir", "type": "directory", "label": "Working folder", "help": ""},
    {"option": "arch", "type": "choice", "label": "Prefix architecture", "default": "auto",
     "choices": [("Auto", "auto"), ("32-bit", "win32"), ("64-bit", "win64")], "help": ""},
]


def runner_of(name):
    """A runner's class with the pinned options, as `lutris.runners.import_runner` gives it."""

    class Pinned:
        game_options = GAME if name == "wine" else GAME[:3]
        runner_options = WINE if name == "wine" else []

        def get_runner_options(self):
            return self.runner_options

    return Pinned


def import_pinned(*args, **kwargs):
    lutris, settings = load(*args, **kwargs)
    from lutris import config, runners, sysoptions

    lutris.__version__ = "0.5.23"
    sysoptions.system_options = SYSTEM
    sysoptions.with_runner_overrides = lambda _runner: SYSTEM
    runners.import_runner = config.import_runner = runner_of
    return lutris, settings


load, lutris_side.import_lutris = lutris_side.import_lutris, import_pinned

from lco_helper.main import run  # noqa: E402

if __name__ == "__main__":
    sys.exit(run())
