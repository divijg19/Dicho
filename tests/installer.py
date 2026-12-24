"""Check the curl installer against the real release archive layout."""

import hashlib
import os
from pathlib import Path
import platform
import subprocess
import tarfile
import tempfile
import tomllib
import unittest

ROOT = Path(__file__).resolve().parent.parent
RELEASE = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
VERSION = f"v{RELEASE}"
ARCH = {
    "x86_64": "amd64",
    "amd64": "amd64",
    "aarch64": "arm64",
    "arm64": "arm64",
}[platform.machine()]
ARCHIVE = f"dicho_{VERSION}_linux_{ARCH}.tar.gz"
BINARY = f"dicho_{VERSION}_linux_{ARCH}"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class InstallerTest(unittest.TestCase):
    def test_installs_a_verified_archive(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            dist = base / "dist"
            target = base / "bin"
            dist.mkdir()

            payload = dist / BINARY
            payload.write_text(f'#!/bin/sh\necho "dicho {RELEASE}"\n', encoding="utf-8")
            payload.chmod(0o755)
            archive = dist / ARCHIVE
            with tarfile.open(archive, "w:gz") as tar:
                tar.add(payload, arcname=BINARY)
            (dist / "checksums.txt").write_text(
                f"{sha256(archive)}  ./{ARCHIVE}\n", encoding="utf-8"
            )

            script = base / "install.sh"
            text = ROOT.joinpath("install.sh").read_text(encoding="utf-8")
            script.write_text(
                text.replace(
                    'BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"',
                    f'BASE_URL="file://{dist}"',
                ),
                encoding="utf-8",
            )
            env = dict(os.environ, VERSION=VERSION, INSTALL_DIR=str(target))
            result = subprocess.run(
                ["sh", str(script)], env=env, capture_output=True, text=True, check=True
            )
            self.assertIn("Verifying checksum", result.stderr)
            self.assertEqual(
                subprocess.check_output([str(target / "dicho"), "--version"], text=True).strip(),
                f"dicho {RELEASE}",
            )

    def test_rejects_a_wrong_checksum(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            dist = base / "dist"
            target = base / "bin"
            dist.mkdir()

            payload = dist / BINARY
            payload.write_text(f'#!/bin/sh\necho "dicho {RELEASE}"\n', encoding="utf-8")
            archive = dist / ARCHIVE
            with tarfile.open(archive, "w:gz") as tar:
                tar.add(payload, arcname=BINARY)
            (dist / "checksums.txt").write_text(
                f'{"0" * 64}  ./{ARCHIVE}\n', encoding="utf-8"
            )

            script = base / "install.sh"
            text = ROOT.joinpath("install.sh").read_text(encoding="utf-8")
            script.write_text(
                text.replace(
                    'BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"',
                    f'BASE_URL="file://{dist}"',
                ),
                encoding="utf-8",
            )
            env = dict(os.environ, VERSION=VERSION, INSTALL_DIR=str(target))
            result = subprocess.run(["sh", str(script)], env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn("checksum mismatch", result.stderr)
            self.assertFalse((target / "dicho").exists())


if __name__ == "__main__":
    unittest.main()
