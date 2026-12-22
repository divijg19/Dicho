"""Exercise the built CLI with real terminal descriptors on Linux."""

import errno
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import struct
import subprocess
import tempfile
import termios
import unittest


CLEAR = "\x1b[H\x1b[2J"


def run(args, answers="", *, directory=None, stdin=True, stdout=True,
        display="pages", term="xterm", size=None):
    with tempfile.TemporaryDirectory() as temporary:
        directory = directory or temporary
        Path(directory, "config.json").write_text(json.dumps({"display": display}))
        env = dict(os.environ, DICHO_CONFIG_DIR=directory, DICHO_DATA_DIR=directory,
                   TERM=term, NO_COLOR="1")
        master, slave = pty.openpty()
        if size:
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", *size, 0, 0))
        try:
            if stdin:
                os.write(master, answers.encode())
            result = subprocess.run(
                ["target/debug/dicho", *args],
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


def lesson(mode, answers, args=(), **options):
    return run(["lesson", "--practice", "--mode", mode, *args], answers, **options)


class LessonScreens(unittest.TestCase):
    def test_encounters_offer_next_steps(self):
        with tempfile.TemporaryDirectory() as directory:
            text = run(["daily"], directory=directory)
            entry = re.search(r"Entry: (\S+)", text).group(1)
            self.assertIn(f"Next: 'dicho save {entry}' or 'dicho lesson --entry {entry}'.", text)
            run(["save", entry], directory=directory)
            text = run(["daily"], directory=directory)
            self.assertIn(f"Next: 'dicho lesson --entry {entry}'.", text)
            self.assertNotIn("dicho save", text)
        text = run(["daily"], stdout=False)
        self.assertIn("Entry: ", text)
        self.assertNotIn("Next:", text)

    def test_review_pages_and_scrolls(self):
        for display in ("pages", "scroll"):
            with self.subTest(display=display):
                with tempfile.TemporaryDirectory() as directory:
                    run(["lesson", "--mode", "recall"], "wrong\nq\n",
                        directory=directory)
                    text = run(["review"], "x\nq\n", directory=directory,
                               display=display)
                    self.assertIn("Activity 1/1", text)
                    self.assertIn("Review complete.", text)
                    self.assertEqual(CLEAR in text, display == "pages")

    def test_browse_wraps_in_a_terminal(self):
        text = run(["browse", "--limit", "5"], size=(24, 40))
        for line in text.splitlines():
            self.assertLessEqual(len(line), 40, line)

    def test_tui_navigates_and_restores_the_screen(self):
        text = run(["tui"], "j\rbq", size=(24, 80))
        self.assertIn("\x1b[?1049h", text)
        self.assertIn("\x1b[?1049l", text)
        self.assertIn("dicho · 100 entries", text)
        self.assertIn("j/k move · / search · Enter read · ? keys · q quit", text)
        self.assertIn("1/100", text)
        self.assertIn("b back", text)
        self.assertIn("expr-001", text)

    def test_tui_help_and_arrows(self):
        text = run(["tui"], "?\x1b[B\r\x1b[B\x1b[A\x1b[A\x1b[A\x1b[Aq", size=(24, 80))
        self.assertIn("dicho · keys", text)
        self.assertIn("any key to close", text)

    def test_tui_filters_entries(self):
        text = run(["tui"], "/nunca\rbq", size=(24, 80))
        self.assertIn("filter: /nunca", text)
        self.assertIn("filter: nunca", text)
        self.assertIn("1/2", text)

    def test_tui_can_save_an_entry(self):
        with tempfile.TemporaryDirectory() as directory:
            text = run(["tui"], "\rsbq", directory=directory, size=(24, 80))
            self.assertIn("j/k scroll · s save · b back · q quit", text)
            self.assertIn("Saved expr-001.", text)
            listed = run(["browse", "--saved"], directory=directory, stdout=False)
            self.assertIn("expr-001", listed)

    def test_narrow_terminal_wraps_content(self):
        text = lesson("read", "q\n", size=(40, 40)).replace(CLEAR, "")
        for line in text.splitlines():
            # A prompt has no trailing newline, so later output can share its line.
            for part in re.split(r"\(q to quit[^)]*\): ", line):
                self.assertLessEqual(len(part), 40, part)

    def test_short_terminal_appends_instead_of_clearing(self):
        # The tall page is printed as-is; only the final one-line page clears.
        short = lesson("read", "q\n", size=(8, 80))
        self.assertLess(short.index("Activity 1/1"), short.index(CLEAR))
        self.assertIn("Press Enter to finish", short)
        tall = lesson("read", "q\n", size=(40, 80))
        self.assertLess(tall.index(CLEAR), tall.index("Activity 1/1"))

    def test_word_games_keep_the_board(self):
        # A fixed entry keeps the games short whatever the daily entry is.
        fixed = ["--entry", "refran-001"]
        order = lesson("order", "0\nq\n", args=fixed).split(CLEAR)
        for token in order[1].splitlines():
            if token.startswith("  1. "):
                self.assertIn(token, order[2])
        self.assertIn("  1. ", order[2])
        guess = lesson("guess", "z\nz\nq\n", args=fixed).split(CLEAR)
        for page in guess[2:4]:
            self.assertIn("Clue:", page)
            self.assertIn("Guessed: z", page)
        self.assertIn("Already guessed.", guess[3])

    def test_numbered_options_survive_invalid_input(self):
        for mode in ("choice", "matching"):
            with self.subTest(mode=mode):
                pages = lesson(mode, "x\n99\nq\n").split(CLEAR)[1:-1]
                self.assertEqual(len(pages), 3)
                options = [line for line in pages[0].splitlines() if line.startswith("  ") and ". " in line]
                self.assertGreaterEqual(len(options), 3)
                for retry in pages[1:]:
                    self.assertIn("Enter a number", retry)
                    for option in options:
                        self.assertIn(option, retry)

    def test_matching_marks_completed_numbers(self):
        pages = lesson("matching", "1\n2\n3\n4\nq\n").split(CLEAR)
        second = next(page for page in pages if "Spanish 2:" in page)
        self.assertIn(". Matched", second)
        self.assertIn("Match with English number", second)

    def test_retries_keep_the_question(self):
        for mode in ("read", "recall", "vocabulary", "cloze"):
            with self.subTest(mode=mode):
                answers = "x\nq\n" if mode == "read" else "?\n\nq\n"
                pages = lesson(mode, answers).split(CLEAR)[1:-1]
                self.assertEqual(len(pages), len(answers.splitlines()))
                question = pages[0].splitlines()[2].strip()
                self.assertTrue(question)
                for page in pages[1:]:
                    self.assertIn(question, page)
                    self.assertIn("Activity 1/1", page)
                    if mode != "read":
                        self.assertIn("Hint:", page)
                self.assertEqual(lesson(mode, answers, display="scroll").count("Activity 1/1"), 1)

    def test_redraw_requires_interactive_streams_and_pages(self):
        self.assertIn(CLEAR, lesson("read", "q\n"))
        for options in (dict(stdin=False), dict(stdout=False),
                        dict(display="scroll"), dict(term="dumb")):
            with self.subTest(options=options):
                text = lesson("read", "q\n", **options)
                self.assertIn("Practice ended after", text)
                self.assertNotIn(CLEAR, text)


if __name__ == "__main__":
    unittest.main()
