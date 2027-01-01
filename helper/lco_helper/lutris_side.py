# SPDX-License-Identifier: GPL-3.0-only
"""Everything that touches Lutris's own code (Lutris 0.5.x, `L/` = the installed `lutris` package).

* The import: `gi.require_version("Gtk", "3.0")` and `("Gdk", "3.0")` first (`lutris.md` section 3); never
  `init_lutris()` (it creates folders and writes `lutris.conf`).
* The option lists are the ones Lutris's own Configure dialog shows at game level (`L/gui/config/boxes.py`):
  game `runner.game_options`, runner `runner.get_runner_options()`, system
  `sysoptions.with_runner_overrides(runner)`, without the options whose `scope` leaves out "game".
* Callable option fields (`default`, `choices`, `available`, `visible`, `condition`) are called the way
  `WidgetGenerator.evaluate_option_value` does (`L/gui/config/widget_generator.py`), with the game's
  `LutrisConfig` as the one callback argument, as `ConfigWidgetGenerator` passes it.
* Reading and writing a game file goes through `LutrisConfig(runner_slug=..., game_config_id=...)`
  (`L/config.py`); `runner_slug` is always passed (danger 2 of `lutris.md`)."""

import copy
import os
import sys
from collections.abc import Mapping
from inspect import Parameter, signature

from .wire import Refusal

KNOWN_TYPES = (
    "bool",
    "range",
    "choice",
    "choice_with_entry",
    "choice_with_search",
    "string",
    "file",
    "directory",
    "command_line",
    "multiple_file",
    "mapping",
)
TEXT_TYPES = ("choice_with_entry", "choice_with_search", "string", "file", "directory", "command_line")

# The foyer-lutris package keeps Lutris here, so that it outlives a new Python (packaging/arch/foyer-lutris).
SYSTEM_DIR = "/usr/lib/lutris"
# In a version of the part "lutris" (docs/components.md) this helper lies beside the Lutris it belongs to.
BESIDE = os.path.normpath(os.path.join(os.path.dirname(os.path.realpath(__file__)), "..", "..", "lib", "lutris"))


def import_lutris(extra_path=None, system_dir=SYSTEM_DIR, beside=BESIDE):
    """Import Lutris the way the research found to work. Returns (lutris module, lutris.settings).
    `extra_path` (tests only, see places.hooks_allowed) goes on sys.path before site-packages, but after
    sys.path[0], which Lutris reads to find its data folder (`L/util/datapath.py`)."""
    if os.path.isdir(os.path.join(beside, "lutris")):
        # first, not second: from there Lutris finds its data folder, `../../share/lutris`
        sys.path.insert(0, beside)
    elif os.path.isdir(os.path.join(system_dir, "lutris")):
        sys.path.insert(1, system_dir)
    if extra_path:
        sys.path.insert(1, extra_path)
    import gi

    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    import lutris
    from lutris import settings

    return lutris, settings


def lutris_version(lutris):
    return str(getattr(lutris, "__version__", "") or "")


# ---- option fields


def evaluate(value, option, cfg):
    """`WidgetGenerator.evaluate_option_value` with the callback argument `cfg`."""
    if not callable(value):
        return value
    sig = signature(value)
    argcount = len(sig.parameters)
    key = option["option"]
    if argcount >= 2 or any(p.kind == Parameter.VAR_POSITIONAL for p in sig.parameters.values()):
        return value(key, cfg)
    if argcount == 0:
        return value()
    return value(key)


def flag(option, name, cfg):
    """A flag field: missing or None is True, a callable is called (an error counts as False)."""
    if name not in option:
        return True
    try:
        result = evaluate(option[name], option, cfg)
    except Exception:  # Lutris logs and hides an option whose check fails; so do we
        return False
    return True if result is None else bool(result)


def choices_of(option, cfg):
    if "choices" not in option:
        return None
    try:
        raw = evaluate(option["choices"], option, cfg) or []
    except Exception:
        return []
    if isinstance(raw, Mapping):  # {label: value}, e.g. the platforms of dolphin, mednafen and vice
        raw = raw.items()
    out = []
    for choice in raw:
        if isinstance(choice, (list, tuple)):
            out.append({"label": str(choice[0]), "value": choice[1] if len(choice) > 1 else choice[0]})
        else:
            out.append({"label": str(choice), "value": choice})
    return out


def default_of(option, cfg):
    if "default" not in option:
        return None
    try:
        return evaluate(option["default"], option, cfg)
    except Exception:
        return None


def _in_game_scope(option):
    return "scope" not in option or "game" in option["scope"]


def option_lists(runner_slug):
    """{section: [option dict]} for a game of `runner_slug`, as Lutris's Configure dialog lists them."""
    from lutris import sysoptions
    from lutris.runners import InvalidRunnerError, import_runner

    system = list(sysoptions.with_runner_overrides(runner_slug))
    try:
        runner = import_runner(runner_slug)()
    except InvalidRunnerError:
        runner = None
    game = list(runner.game_options) if runner is not None else []
    rnr = list(runner.get_runner_options()) if runner is not None else []
    return {
        "game": [o for o in game if _in_game_scope(o)],
        "runner": [o for o in rnr if _in_game_scope(o)],
        "system": [o for o in system if _in_game_scope(o)],
    }


def options_by_key(lists):
    return {section: {o["option"]: o for o in opts} for section, opts in lists.items()}


# ---- the strict type check (spec 4.4 step 5)


def same(a, b):
    """Equality that keeps bool, int, float and text apart (True is not 1, "60" is not 60)."""
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    return a == b


def check_value(section, option, value, cfg, raw_section):
    """Refuses (bad-value) a value that is not exactly of the option's type; None always passes (it removes
    the key). No coercion: "false" for a bool, "60" or True for a range, a number for a string are refused."""
    if value is None:
        return
    kind = option.get("type")
    key = "%s.%s" % (section, option["option"])
    if kind == "bool":
        ok, expected = isinstance(value, bool), "true or false"
    elif kind == "range":
        low, high = option.get("min"), option.get("max")
        ok = isinstance(value, int) and not isinstance(value, bool)
        ok = ok and (low is None or value >= low) and (high is None or value <= high)
        expected = "a whole number from %s to %s" % (low, high)
    elif kind == "choice":
        offered = [c["value"] for c in (choices_of(option, cfg) or [])]
        held = option["option"] in raw_section and same(raw_section[option["option"]], value)
        ok = held or any(same(value, c) for c in offered)
        expected = "one of the offered choices"
    elif kind in TEXT_TYPES:
        ok, expected = isinstance(value, str), "text"
    elif kind == "multiple_file":
        ok = isinstance(value, list) and all(isinstance(v, str) for v in value)
        expected = "a list of texts"
    elif kind == "mapping":
        # an entry the file already holds stays as it is: Lutris takes a number, true or nothing there as well
        held = raw_section.get(option["option"])
        held = held if isinstance(held, dict) else {}
        ok = isinstance(value, dict) and all(
            isinstance(k, str) and k and (isinstance(v, str) or (k in held and same(v, held[k])))
            for k, v in value.items())
        expected = "names with text values"
    else:
        raise Refusal("bad-value", "%s: the option type %r is not known to this helper" % (key, kind), key=key,
                      expected="an option type this helper knows")
    if not ok:
        raise Refusal("bad-value", "%s: %r is not %s" % (key, value, expected), key=key, expected=expected)


# ---- reading the levels for `inherited`


def levels(cfg):
    """Fresh reads of system.yml and runners/<runner>.yml (LutrisConfig merges the env of the lower levels
    into the system level's dict in place, so its own copies cannot say where a value came from)."""
    from lutris.util.yaml import read_yaml_from_file

    system = read_yaml_from_file(cfg.system_config_path) or {}
    runner = read_yaml_from_file(cfg.runner_config_path) if cfg.runner_config_path else {}
    runner = runner or {}
    return {
        "system": system.get("system") or {},
        "runner_system": runner.get("system") or {},
        "runner": runner.get(cfg.runner_slug) or {},
    }


def inherited_mapping(section, option, lv, default):
    """For a mapping option: what the game inherits, {name: {value, source}} (env is merged per variable
    across the levels, `L/config.py` merge_to_system_config; any other mapping is replaced as a whole)."""
    key = option["option"]
    out = {}
    if isinstance(default, dict):
        out = {k: {"value": v, "source": "default"} for k, v in default.items()}
    if section == "system" and key == "env":
        for source, level in (("system", lv["system"]), ("runner", lv["runner_system"])):
            value = level.get("env")
            if isinstance(value, dict):
                for name, v in value.items():
                    if name:
                        out[name] = {"value": v, "source": source}
        return out
    chain = (("system", lv["system"]), ("runner", lv["runner_system"])) if section == "system" else (("runner", lv["runner"]),)
    for source, level in chain:
        value = level.get(key)
        if isinstance(value, dict):
            out = {k: {"value": v, "source": source} for k, v in value.items()}
    return out


def inherited_from(section, key, option, lv, raw_section):
    if key in raw_section:
        return None
    if section == "system":
        if key in lv["runner_system"]:
            return "runner"
        if key in lv["system"]:
            return "system"
    if section == "runner" and key in lv["runner"]:
        return "runner"
    return "default" if "default" in option else None


def schema_options(cfg, lists, raw_sections):
    """The option rows of the `schema` reply (spec 4.4)."""
    lv = levels(cfg)
    effective = {"game": cfg.game_config, "runner": cfg.runner_config, "system": cfg.system_config}
    rows = []
    for section in ("game", "runner", "system"):
        raw_section = raw_sections[section]
        for option in lists[section]:
            key = option["option"]
            default = default_of(option, cfg)
            row = {
                "key": key,
                "section": section,
                "type": option.get("type"),
                "label": str(option.get("label") or key),
                "help": str(option.get("help") or ""),
                "group": str(option.get("section") or ""),
                "default": copy.deepcopy(default),
                "choices": choices_of(option, cfg),
                "available": flag(option, "available", cfg),
                "visible": flag(option, "visible", cfg),
                "enabled": flag(option, "condition", cfg),
                "advanced": bool(option.get("advanced", False)),
                "value": copy.deepcopy(effective[section].get(key)),
                "inherited_from": inherited_from(section, key, option, lv, raw_section),
            }
            if option.get("conditional_on"):
                row["conditional_on"] = option["conditional_on"]
            for limit in ("min", "max"):
                if limit in option:
                    row[limit] = option[limit]
            if key in raw_section:
                row["raw"] = copy.deepcopy(raw_section[key])
            if option.get("type") == "mapping":
                row["inherited"] = inherited_mapping(section, option, lv, default)
            rows.append(row)
    return rows


def env_inherited(cfg):
    """{name: value} of the env the game inherits from the system and runner levels."""
    lv = levels(cfg)
    option = {"option": "env", "type": "mapping"}
    return {k: v["value"] for k, v in inherited_mapping("system", option, lv, None).items()}


# ---- the levels above the games (Lutris' Preferences > Global options, and a runner's own options)


def _in_scope(option, level):
    return "scope" not in option or level in option["scope"]


def global_lists(runner_slug):
    """{"system": the system options of Lutris's global options, "runner": the options of the runner's own
    settings}, as the Configure dialogs at system and runner level list them (`L/gui/config/boxes.py`)."""
    from lutris import sysoptions
    from lutris.runners import InvalidRunnerError, import_runner

    try:
        runner = import_runner(runner_slug)()
    except InvalidRunnerError:
        raise Refusal("bad-value", "unknown runner %r" % runner_slug, key="runner", expected="a runner")
    return {
        "system": [o for o in sysoptions.system_options if _in_scope(o, "system")],
        "runner": [o for o in runner.get_runner_options() if _in_scope(o, "runner")],
    }


def global_configs(runner_slug):
    """LutrisConfig at system level (system.yml) and at the runner's level (runners/<runner>.yml)."""
    from lutris.config import LutrisConfig

    return LutrisConfig(level="system"), LutrisConfig(runner_slug=runner_slug, level="runner")


def global_options(sys_cfg, run_cfg, lists, raw_sections):
    """The rows of the `global-schema` reply: what each level's own file holds over Lutris's defaults."""
    rows = []
    for section, cfg, effective in (
        ("system", sys_cfg, sys_cfg.system_config),
        ("runner", run_cfg, run_cfg.runner_config),
    ):
        raw_section = raw_sections[section]
        for option in lists[section]:
            key = option["option"]
            default = default_of(option, cfg)
            here = key in raw_section
            row = {
                "key": key,
                "section": section,
                "type": option.get("type"),
                "label": str(option.get("label") or key),
                "help": str(option.get("help") or ""),
                "group": str(option.get("section") or ""),
                "default": copy.deepcopy(default),
                "choices": choices_of(option, cfg),
                "available": flag(option, "available", cfg),
                "visible": flag(option, "visible", cfg),
                "enabled": flag(option, "condition", cfg),
                "advanced": bool(option.get("advanced", False)),
                "value": copy.deepcopy(effective.get(key)),
                "inherited_from": None if here else ("default" if "default" in option else None),
            }
            if option.get("conditional_on"):
                row["conditional_on"] = option["conditional_on"]
            for limit in ("min", "max"):
                if limit in option:
                    row[limit] = option[limit]
            if here:
                row["raw"] = copy.deepcopy(raw_section[key])
            if option.get("type") == "mapping":
                row["inherited"] = (
                    {k: {"value": v, "source": "default"} for k, v in default.items()} if isinstance(default, dict) else {}
                )
            rows.append(row)
    return rows


def make_config(runner_slug, configpath):
    from lutris.config import LutrisConfig

    return LutrisConfig(runner_slug=runner_slug, game_config_id=configpath)


def loaded_sections(cfg):
    """The game file's three sections as LutrisConfig loaded them (None reads as {})."""
    level = cfg.game_level
    return {
        "game": level.get("game") or {},
        "runner": level.get(cfg.runner_slug) or {},
        "system": level.get("system") or {},
    }


def walk_option_table():
    """Every runner Lutris knows, each with its game, runner and system options at game level: key, type
    and whether it has choices (spec 10.8 `helper_schema_walk_gate`). Static fields only, so the table does
    not depend on the session."""
    from lutris.runners import get_runner_names

    table = {}
    for name in sorted(get_runner_names()):
        lists = option_lists(name)
        table[name] = {
            section: [
                {"key": o["option"], "type": o.get("type"), "choices": "choices" in o}
                for o in lists[section]
            ]
            for section in ("game", "runner", "system")
        }
    return table


def data_dir_matches(settings, root):
    try:
        return os.path.realpath(root) == os.path.realpath(settings.DATA_DIR)
    except (TypeError, ValueError):
        return False

