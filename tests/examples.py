"""Run the shell examples from the documentation against the built CLI."""

import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest


DOCUMENTS = ["README.md", "docs/USER_GUIDE.md", "docs/ARCHITECTURE.md"]
# Interactive commands read from stdin and stop at the first quit.
STDIN = "q\nq\nq\nq\nq\n"
SKIP = (
    "dicho tui",          # needs a real terminal
    "dicho --source",     # refers to a personal collection
)


def examples() -> list[str]:
    found = []
    for name in DOCUMENTS:
        fenced = False
        for line in Path(name).read_text(encoding="utf-8").splitlines():
            if line.strip().startswith("```"):
                fenced = not fenced
                continue
            if not fenced:
                continue
            line = re.sub(r"\s+#.*$", "", line).strip()
            if not line.startswith("dicho") or line.startswith(SKIP):
                continue
            if any(marker in line for marker in ("<", "|", "...", "~")):
                continue
            found.append(line)
    return found


class ExampleTest(unittest.TestCase):
    def test_documented_examples_run(self):
        commands = examples()
        self.assertGreater(len(commands), 30)
        binary = str(Path("target/debug/dicho").resolve())
        for command in commands:
            with self.subTest(command=command):
                # Each example runs alone against a realistic starting state:
                # one saved entry and one personal term.
                with tempfile.TemporaryDirectory() as directory:
                    env = dict(os.environ, DICHO_DATA_DIR=directory,
                               DICHO_CONFIG_DIR=directory, NO_COLOR="1",
                               DICHO_CHAT_COMMAND="cat")
                    for seed in (["save", "refran-001"],
                                 ["vocab", "add", "hola", "--meaning", "hello"]):
                        subprocess.run([binary, *seed], env=env,
                                       stdout=subprocess.DEVNULL,
                                       stderr=subprocess.DEVNULL, timeout=30)
                    result = subprocess.run(
                        [binary, *command.split()[1:]], env=env,
                        input=STDIN.encode(), stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE, timeout=30,
                    )
                    self.assertEqual(
                        result.returncode, 0,
                        f"{command}\n{result.stderr.decode()[-800:]}",
                    )


if __name__ == "__main__":
    unittest.main()
