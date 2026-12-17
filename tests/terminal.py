"""Exercise the built CLI with real terminal descriptors on Linux."""

import errno
import json
import os
from pathlib import Path
import pty
import subprocess
import tempfile
import unittest


CLEAR = "\x1b[H\x1b[2J"


def lesson(mode, answers, *, stdin=True, stdout=True, display="pages", term="xterm"):
    with tempfile.TemporaryDirectory() as directory:
        Path(directory, "config.json").write_text(json.dumps({"display": display}))
        env = dict(os.environ, DICHO_CONFIG_DIR=directory, DICHO_DATA_DIR=directory,
                   TERM=term, NO_COLOR="1")
        master, slave = pty.openpty()
        try:
            if stdin:
                os.write(master, answers.encode())
            result = subprocess.run(
                ["target/debug/dicho", "lesson", "--practice", "--mode", mode],
                env=env, stdin=slave if stdin else None,
                input=None if stdin else answers.encode(),
                stdout=slave if stdout else subprocess.PIPE,
                check=True, timeout=5,
            )
            if not stdout:
                return result.stdout.decode()
            os.close(slave)
            slave = None
            output = bytearray()
            try:
                while chunk := os.read(master, 4096):
                    output.extend(chunk)
            except OSError as error:
                if error.errno != errno.EIO:
                    raise
            return output.decode().replace("\r\n", "\n")
        finally:
            if slave is not None:
                os.close(slave)
            os.close(master)


class LessonScreens(unittest.TestCase):
    def test_redraw_requires_interactive_streams_and_pages(self):
        self.assertIn(CLEAR, lesson("read", "q\n"))
        for options in (dict(stdin=False), dict(stdout=False),
                        dict(display="scroll"), dict(term="dumb")):
            with self.subTest(options=options):
                text = lesson("read", "q\n", **options)
                self.assertIn("Practice ended.", text)
                self.assertNotIn(CLEAR, text)


if __name__ == "__main__":
    unittest.main()
