"""Tests for calibrated Python drills."""

import unittest

from dicho_data.drills import calibrate, conversation_drills, vocabulary_drills
from dicho_data.paths import repo_root


class DrillsTest(unittest.TestCase):
    def test_corpus_drills_are_calibrated_and_deterministic(self):
        result = calibrate(
            repo_root() / "data" / "curated" / "entries.jsonl",
            repo_root() / "data" / "scenarios" / "conversations.jsonl",
            limit=5,
        )
        self.assertEqual(result["counts"]["vocabulary"], 5)
        self.assertEqual(result["counts"]["conversations"], 5)
        self.assertEqual(result, calibrate(
            repo_root() / "data" / "curated" / "entries.jsonl",
            repo_root() / "data" / "scenarios" / "conversations.jsonl",
            limit=5,
        ))
        for drill in result["vocabulary"]:
            words = {
                word
                for word in "".join(
                    char if char.isalnum() else " " for char in drill["es"].lower()
                ).split()
            }
            self.assertTrue(drill["terms"])
            self.assertTrue(
                any(term.lower() in words for term in drill["terms"]), drill
            )

    def test_only_terms_in_the_text_become_drills(self):
        entries = [
            {
                "id": "a",
                "es": "Más vale tarde que nunca.",
                "difficulty": 0.2,
                "vocabulary": [
                    {"term": "tarde"},
                    {"term": "nunca"},
                    {"term": "ausente"},
                ],
            },
            {"id": "b", "es": "Hola.", "difficulty": 0.1, "vocabulary": []},
        ]
        drills = vocabulary_drills(entries)
        self.assertEqual(len(drills), 1)
        self.assertEqual(drills[0]["terms"], ["nunca", "tarde"])

    def test_conversation_drills_follow_scenario_order(self):
        scenarios = [
            {"id": "b", "title": "B", "turns": [{"prompt": "Say hello."}]},
            {"id": "a", "title": "A", "turns": [{"prompt": "Ask the price."}, {"prompt": "Pay."}]},
        ]
        drills = conversation_drills(scenarios)
        self.assertEqual([drill["id"] for drill in drills], ["a", "b"])
        self.assertEqual(drills[0]["prompts"], ["Ask the price.", "Pay."])


if __name__ == "__main__":
    unittest.main()
