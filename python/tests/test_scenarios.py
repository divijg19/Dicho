"""Tests for conversation scenario validation."""

import unittest

from dicho_data.paths import repo_root
from dicho_data.scenarios import validate_file, validate_text


class ScenarioTest(unittest.TestCase):
    def test_embedded_scenarios_are_valid(self):
        path = repo_root() / "data" / "scenarios" / "conversations.jsonl"
        self.assertEqual(validate_file(path), [])

    def test_invalid_scenarios_are_reported(self):
        problems = validate_text(
            '{"id":"x","title":"X","setting":"s","turns":[]}\n'
            'not json\n'
            '{"id":"x","title":"X","setting":"s","turns":[{"speaker":"A","line":"l","prompt":"p","accept":[],"reply":"r"}]}\n'
        )
        self.assertTrue(any("turns must be a nonempty list" in problem for problem in problems))
        self.assertTrue(any("not json" in problem or "Expecting" in problem for problem in problems))
        self.assertTrue(any("accepted replies" in problem for problem in problems))
        self.assertTrue(any("duplicate id" in problem for problem in problems))


if __name__ == "__main__":
    unittest.main()
