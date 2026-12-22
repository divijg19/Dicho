"""Tests for the canonical entry schema."""

import json
import unittest

from dicho_data.paths import repo_root
from dicho_data.schema import validate_file, validate_text

SAMPLE = {
    "id": "test-001",
    "es": "Hola.",
    "en": "Hello.",
    "category": "proverb",
    "source": "Sbarbi y Osuna, Diccionario de refranes (1922)",
    "license": "Public domain",
    "translation_status": "reviewed",
    "difficulty": 0.25,
    "tags": ["greeting"],
    "vocabulary": [{"term": "hola", "meaning": "hello"}],
}


def line(**changes):
    entry = SAMPLE | changes
    return json.dumps(entry, ensure_ascii=False)


class SchemaTest(unittest.TestCase):
    def test_grammar_fields(self):
        item = {"term": "vale", "meaning": "it is worth", "lemma": "valer", "part_of_speech": "verb"}
        self.assertTrue(validate_text(line(vocabulary=[item])).ok)
        self.assertTrue(
            validate_text(
                line(vocabulary=[item | {"part_of_speech": "noun", "gender": "feminine"}])
            ).ok
        )
        for bad in [
            {"gender": "feminine"},
            {"part_of_speech": "case"},
            {"gender": "neutral"},
            {"lemma": " "},
        ]:
            with self.subTest(bad=bad):
                self.assertFalse(validate_text(line(vocabulary=[item | bad])).ok)

    def test_conjugation_fields(self):
        verb = {"term": "habla", "meaning": "speaks", "part_of_speech": "verb",
                "tense": "present", "person": "third", "number": "singular"}
        self.assertTrue(validate_text(line(vocabulary=[verb])).ok)
        for bad in [
            {"person": None},
            {"number": None},
            {"tense": "infinitive"},
            {"tense": "mood"},
            {"person": "fourth"},
            {"part_of_speech": "noun"},
        ]:
            with self.subTest(bad=bad):
                self.assertFalse(validate_text(line(vocabulary=[verb | bad])).ok)
        self.assertTrue(
            validate_text(line(vocabulary=[verb | {"tense": "infinitive", "person": None, "number": None}])).ok
        )

    def test_vocabulary_and_translation_quality(self):
        report = validate_text(line(vocabulary=[{"term": "adiós", "meaning": "goodbye"}]))
        self.assertEqual([finding.kind for finding in report.findings], ["vocabulary_term_missing"])
        report = validate_text(line(en="Hola."))
        self.assertEqual([finding.kind for finding in report.findings], ["translation_matches_source"])
        report = validate_text(
            line(
                es="¿Qué tal?",
                en="How are you?",
                vocabulary=[{"term": "QUE", "meaning": "what"}],
            )
        )
        self.assertEqual(report.findings, [])

    def test_control_characters_are_rejected(self):
        report = validate_text(line(es="Hola\x1b[31m."))
        self.assertFalse(report.ok)
        self.assertEqual([error.kind for error in report.errors], ["control_character"])

    def test_vocabulary_alternatives(self):
        word = {"term": "hola", "meaning": "hello", "note": "Greeting."}
        for alternatives in ([""], ["hello"], ["hi", " HI "], [None], "hi"):
            with self.subTest(alternatives=alternatives):
                self.assertFalse(validate_text(line(vocabulary=[word | {"alternatives": alternatives}])).ok)
        self.assertTrue(validate_text(line(vocabulary=[word | {"alternatives": ["hi"]}])).ok)

    def test_embedded_collection_is_valid(self):
        path = repo_root() / "data" / "curated" / "entries.jsonl"
        report = validate_file(path)
        self.assertTrue(report.ok)
        self.assertEqual(len(report.entries), 100)
        self.assertEqual(len(report.errors), 0)

    def test_embedded_collection_reports_known_debt(self):
        path = repo_root() / "data" / "curated" / "entries.jsonl"
        report = validate_file(path)
        kinds = [finding.kind for finding in report.findings]
        self.assertEqual(kinds.count("draft_translation"), 100)
        self.assertEqual(kinds.count("source_citation_missing"), 20)

    def test_sample_is_valid(self):
        report = validate_text(line())
        self.assertTrue(report.ok)
        self.assertEqual(len(report.findings), 0)

    def test_duplicate_ids_are_errors(self):
        report = validate_text(f"{line()}\n{line()}")
        self.assertFalse(report.ok)
        self.assertTrue(any(error.kind == "duplicate_id" for error in report.errors))

    def test_invalid_values_are_errors(self):
        report = validate_text(line(category="unknown") + "\n" + line(difficulty=1.5))
        kinds = [error.kind for error in report.errors]
        self.assertIn("invalid_category", kinds)
        self.assertIn("invalid_difficulty", kinds)

    def test_report_serialises(self):
        report = validate_text(line(translation_status="draft"))
        payload = report.to_dict()
        self.assertEqual(payload["entry_count"], 1)
        self.assertEqual(payload["findings"][0]["kind"], "draft_translation")


if __name__ == "__main__":
    unittest.main()
