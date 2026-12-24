"""Dependency-free smoke test for the Python package skeleton."""

import tomllib
import unittest
from importlib.metadata import version

from dicho_data import __version__
from dicho_data.paths import repo_root


class SkeletonTest(unittest.TestCase):
    def test_version_matches_cargo_manifest(self):
        manifest = tomllib.loads((repo_root() / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertEqual(__version__, manifest["package"]["version"])

    def test_installed_version_matches_package(self):
        self.assertEqual(version("dicho-data"), __version__)


if __name__ == "__main__":
    unittest.main()
