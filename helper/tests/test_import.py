#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Where the helper finds Lutris: the foyer-lutris package's own folder, when it is there."""

import _guard  # noqa: F401  (first: refuses to run on a real home, spec 4.9)

import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HELPER = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))

# Run apart: import_lutris changes sys.path and sys.modules.
PROBE = """
import sys
helper, system_dir, extra = sys.argv[1:]
sys.path.insert(0, helper)
from lco_helper import lutris_side
lutris, settings = lutris_side.import_lutris(extra or None, system_dir)
print(lutris.WHERE)
"""


def put(folder, name, text):
    path = os.path.join(folder, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as handle:
        handle.write(text)


def fake(folder, where):
    put(folder, "gi/__init__.py", "def require_version(name, version):\n    pass\n")
    put(folder, "lutris/__init__.py", "WHERE = %r\n" % where)
    put(folder, "lutris/settings.py", "")


class ImportTest(unittest.TestCase):
    def found(self, system_dir, extra="", helper=HELPER):
        out = subprocess.run(
            [sys.executable, "-I", "-c", PROBE, helper, system_dir, extra],
            capture_output=True, text=True, timeout=30,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        return out.stdout.strip()

    def test_the_package_folder_is_searched(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake(tmp, "package")
            self.assertEqual(self.found(tmp), "package")

    def test_the_lutris_beside_it_comes_first(self):
        # as in a version of the part: helper/ and lib/lutris/ in one folder
        with tempfile.TemporaryDirectory() as tmp:
            system, tree = os.path.join(tmp, "system"), os.path.join(tmp, "tree")
            fake(system, "package")
            fake(os.path.join(tree, "lib", "lutris"), "beside")
            shutil.copytree(os.path.join(HELPER, "lco_helper"), os.path.join(tree, "helper", "lco_helper"))
            self.assertEqual(self.found(system, helper=os.path.join(tree, "helper")), "beside")

    def test_the_tests_own_path_comes_first(self):
        with tempfile.TemporaryDirectory() as tmp:
            system, extra = os.path.join(tmp, "system"), os.path.join(tmp, "extra")
            fake(system, "package")
            fake(extra, "extra")
            self.assertEqual(self.found(system, extra), "extra")


if __name__ == "__main__":
    unittest.main()
