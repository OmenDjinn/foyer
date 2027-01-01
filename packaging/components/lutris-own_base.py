"""The Python, GTK and WebKit that came with this Lutris (packaging/components/lutris-base.sh) find their own files.

They were made on Ubuntu and look for their parts at Ubuntu's places. Variables tell them where the parts are. A game that is started from
here must not get these variables: its own GTK would load our files. So each is set for the moment it is read, in the environment
of the C library only (os.environ never has them), and is gone again before anything can be started. SPDX-License-Identifier: GPL-3.0-only
"""

import atexit
import ctypes
import os
import shutil
import sys
import tempfile
from contextlib import contextmanager

LIB = os.path.join(sys.prefix, "lib")
SHARE = os.path.join(sys.prefix, "share")
with open(os.path.join(sys.prefix, "VERSION"), encoding="utf-8") as _f:
    VERSION = _f.read().strip()

# what tells the type of a file, for lutris.util.magic
MAGIC_LIB = os.path.join(LIB, "libmagic.so.1")
MAGIC_FILE = os.path.join(SHARE, "magic.mgc")

# the system's certificates: Debian and Arch, Fedora, openSUSE, others
_CERTIFICATES = (
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/ssl/cert.pem",
)


def certificates() -> str:
    """The file with the certificates of the system, or ours where it has none we know."""
    for path in _CERTIFICATES:
        if os.path.isfile(path):
            return path
    return os.path.join(SHARE, "certs", "ca-certificates.crt")


def _set(values: dict) -> None:
    for name, value in values.items():
        os.putenv(name, value)


def _reset(values: dict) -> None:
    for name in values:
        before = os.environ.get(name)
        if before is None:
            os.unsetenv(name)
        else:
            os.putenv(name, before)


@contextmanager
def told(**values):
    """These variables are there for the C libraries, for as long as it takes."""
    _set(values)
    try:
        yield
    finally:
        _reset(values)


def typelibs():
    return told(GI_TYPELIB_PATH=os.path.join(LIB, "girepository-1.0"))


def gio(module) -> None:
    """Gio reads its modules and the descriptions of the settings once: now."""
    with told(GIO_MODULE_DIR=os.path.join(LIB, "gio-modules"), GSETTINGS_SCHEMA_DIR=os.path.join(SHARE, "glib-2.0", "schemas")):
        module.Vfs.get_default()
        module.SettingsSchemaSource.get_default()
    # GTK knows a picture by the list of file types of the desktop; without one not even its own signs
    from gi.repository import GLib

    dirs = [GLib.get_user_data_dir(), *GLib.get_system_data_dirs()]
    if not any(os.path.isfile(os.path.join(d, "mime", "mime.cache")) for d in dirs):
        module.content_type_set_mime_dirs([os.path.join(SHARE, "mime")])


def pixbuf(module) -> None:
    with told(GDK_PIXBUF_MODULE_FILE=os.path.join(LIB, "loaders.cache")):
        module.Pixbuf.get_formats()


def icons(gtk, screen) -> None:
    """The signs GTK's own windows use, where the theme of the desktop has none."""
    if screen:
        gtk.IconTheme.get_default().append_search_path(os.path.join(SHARE, "icons"))


class Web:
    """While a page of the web is shown. WebKit starts programs of its own then, also later on, and these look for the rest of WebKit and for the
    certificates from the folder they stand in: one with a link to each."""

    _VALUES = {
        "GIO_MODULE_DIR": os.path.join(LIB, "gio-modules"),
        "GSETTINGS_SCHEMA_DIR": os.path.join(SHARE, "glib-2.0", "schemas"),
        # the system's plugins for films are made for another GStreamer, and its list of them is not ours to write
        "GST_PLUGIN_SYSTEM_PATH_1_0": "",
        "GST_REGISTRY_DISABLE": "yes",
    }
    _folder = ""

    @classmethod
    def prepare(cls) -> None:
        """Before WebKit is loaded. The graphics of a desktop bring some libraries that WebKit wants: where this one has not, ours stand in."""
        spare = os.path.join(LIB, "spare")
        for name in os.listdir(spare):
            try:
                ctypes.CDLL(name)
            except OSError:
                ctypes.CDLL(os.path.join(spare, name), ctypes.RTLD_GLOBAL)
                cls._VALUES["LD_LIBRARY_PATH"] = spare

    def __init__(self):
        self._before = ""

    @classmethod
    def _stand(cls) -> str:
        if not cls._folder:
            cls._folder = tempfile.mkdtemp(prefix="foyer-lutris-web-")
            atexit.register(shutil.rmtree, cls._folder, ignore_errors=True)
            os.symlink(os.path.join(LIB, "webkit2gtk-4.1"), os.path.join(cls._folder, "webkit2gtk-4.1"))
            os.symlink(certificates(), os.path.join(cls._folder, "ca-certificates.crt"))
        return cls._folder

    def begin(self) -> None:
        if not self._before:
            self._before = os.getcwd()
            os.chdir(self._stand())
            _set(self._VALUES)

    def end(self) -> None:
        if self._before:
            _reset(self._VALUES)
            try:
                os.chdir(self._before)
            except OSError:
                os.chdir("/")
            self._before = ""


def web() -> None:
    """WebKit is about to be loaded."""
    Web.prepare()
