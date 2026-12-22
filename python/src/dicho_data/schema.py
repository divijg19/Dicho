"""Canonical schema and validation for the curated entry collection."""

from __future__ import annotations

import json
import re
import unicodedata
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

SCHEMA_VERSION = 1

VALID_CATEGORIES = frozenset(
    {
        "proverb",
        "saying",
        "expression",
        "literary_quote",
        "literary_excerpt",
        "useful_sentence",
        "graded_material",
    }
)
VALID_TRANSLATION_STATUSES = frozenset({"draft", "reviewed"})
VALID_PARTS_OF_SPEECH = frozenset(
    {
        "noun",
        "verb",
        "adjective",
        "adverb",
        "pronoun",
        "determiner",
        "preposition",
        "conjunction",
        "interjection",
        "phrase",
    }
)
VALID_GENDERS = frozenset({"masculine", "feminine", "common"})
VALID_TENSES = frozenset(
    {
        "infinitive",
        "gerund",
        "participle",
        "present",
        "preterite",
        "imperfect",
        "future",
        "conditional",
        "present_subjunctive",
        "imperfect_subjunctive",
        "future_subjunctive",
        "imperative",
    }
)
NON_PERSONAL_TENSES = frozenset({"infinitive", "gerund", "participle"})
VALID_PERSONS = frozenset({"first", "second", "third"})
VALID_NUMBERS = frozenset({"singular", "plural"})
REQUIRED_FIELDS = (
    "id",
    "es",
    "en",
    "category",
    "source",
    "license",
    "translation_status",
    "vocabulary",
)
REQUIRED_STRINGS = ("id", "es", "en", "source", "license")
DATED_SOURCE = re.compile(r"\b(?:1[5-9]\d{2}|20\d{2})\b")


@dataclass(frozen=True)
class Finding:
    line: int
    entry_id: str
    kind: str
    message: str


@dataclass
class Report:
    source: str
    entries: list[dict[str, Any]] = field(default_factory=list)
    errors: list[Finding] = field(default_factory=list)
    findings: list[Finding] = field(default_factory=list)

    @property
    def ok(self) -> bool:
        return not self.errors

    def to_dict(self) -> dict[str, Any]:
        return {
            "source": self.source,
            "schema_version": SCHEMA_VERSION,
            "entry_count": len(self.entries),
            "errors": [finding.__dict__ for finding in self.errors],
            "findings": [finding.__dict__ for finding in self.findings],
        }


def _has_control(value: str) -> bool:
    """Whether text contains bytes that terminals would interpret."""
    return any(ord(character) < 32 or ord(character) == 127 for character in value)


def _words(text: str) -> list[str]:
    """Lowercase words without accents or punctuation, for loose comparison."""
    decomposed = unicodedata.normalize("NFD", text.lower())
    plain = "".join(character for character in decomposed if not unicodedata.combining(character))
    return re.findall(r"[a-z0-9ñ]+", plain)


def _error(report: Report, line: int, entry_id: str, kind: str, message: str) -> None:
    report.errors.append(Finding(line, entry_id, kind, message))


def validate_text(text: str, source: str = "<text>") -> Report:
    """Validate JSONL text and collect structural errors and quality findings."""
    report = Report(source=source)
    seen: set[str] = set()

    for line_number, line in enumerate(text.splitlines(), start=1):
        if not line.strip():
            continue

        try:
            entry = json.loads(line)
        except json.JSONDecodeError as exc:
            _error(report, line_number, "", "invalid_json", str(exc))
            continue

        if not isinstance(entry, dict):
            _error(report, line_number, "", "invalid_entry", "entry must be an object")
            continue

        entry_id = str(entry.get("id", ""))

        missing = [name for name in REQUIRED_FIELDS if name not in entry]
        for name in missing:
            _error(report, line_number, entry_id, "missing_field", f"missing {name}")

        for name in REQUIRED_STRINGS:
            value = entry.get(name)
            if value is not None and (not isinstance(value, str) or not value.strip()):
                _error(report, line_number, entry_id, "empty_field", f"{name} must not be empty")
            if isinstance(value, str) and _has_control(value):
                _error(report, line_number, entry_id, "control_character", f"{name} contains control characters")

        if entry_id and entry_id in seen:
            _error(report, line_number, entry_id, "duplicate_id", "duplicate identifier")
        seen.add(entry_id)

        category = entry.get("category")
        if category is not None and category not in VALID_CATEGORIES:
            _error(report, line_number, entry_id, "invalid_category", f"unknown category {category!r}")

        status = entry.get("translation_status")
        if status is not None and status not in VALID_TRANSLATION_STATUSES:
            _error(
                report,
                line_number,
                entry_id,
                "invalid_translation_status",
                f"unknown translation status {status!r}",
            )

        difficulty = entry.get("difficulty")
        if difficulty is not None and (
            isinstance(difficulty, bool)
            or not isinstance(difficulty, (int, float))
            or not 0.0 <= difficulty <= 1.0
        ):
            _error(
                report,
                line_number,
                entry_id,
                "invalid_difficulty",
                "difficulty must be between 0.0 and 1.0",
            )

        vocabulary = entry.get("vocabulary")
        if vocabulary is not None and (not isinstance(vocabulary, list) or not vocabulary):
            _error(report, line_number, entry_id, "empty_vocabulary", "vocabulary must not be empty")
        elif isinstance(vocabulary, list):
            for item in vocabulary:
                if not isinstance(item, dict) or not isinstance(item.get("term"), str) or not item["term"].strip():
                    _error(report, line_number, entry_id, "invalid_vocabulary", "vocabulary term must not be empty")
                    continue
                if not isinstance(item.get("meaning"), str) or not item["meaning"].strip():
                    _error(report, line_number, entry_id, "invalid_vocabulary", "vocabulary meaning must not be empty")
                    continue
                note = item.get("note")
                if note is not None and (not isinstance(note, str) or not note.strip()):
                    _error(report, line_number, entry_id, "invalid_vocabulary", "vocabulary note must not be empty")
                alternatives = item.get("alternatives", [])
                if not isinstance(alternatives, list) or any(not isinstance(a, str) or not a.strip() for a in alternatives):
                    _error(report, line_number, entry_id, "invalid_vocabulary", "expected a list of nonempty alternatives")
                    continue
                if any(_has_control(text) for text in [item["term"], item["meaning"], note or "", *alternatives]):
                    _error(report, line_number, entry_id, "control_character", "vocabulary contains control characters")
                answers = [unicodedata.normalize("NFC", a.strip()).lower() for a in [item["meaning"], *alternatives]]
                if len(set(answers)) != len(answers):
                    _error(report, line_number, entry_id, "invalid_vocabulary", "duplicate vocabulary answer")
                lemma = item.get("lemma")
                if lemma is not None and (
                    not isinstance(lemma, str) or not lemma.strip() or _has_control(lemma)
                ):
                    _error(report, line_number, entry_id, "invalid_vocabulary", "lemma must be nonempty text")
                part_of_speech = item.get("part_of_speech")
                if part_of_speech is not None and part_of_speech not in VALID_PARTS_OF_SPEECH:
                    _error(
                        report,
                        line_number,
                        entry_id,
                        "invalid_vocabulary",
                        f"unknown part of speech {part_of_speech!r}",
                    )
                gender = item.get("gender")
                if gender is not None and gender not in VALID_GENDERS:
                    _error(report, line_number, entry_id, "invalid_vocabulary", f"unknown gender {gender!r}")
                if gender is not None and part_of_speech != "noun":
                    _error(report, line_number, entry_id, "invalid_vocabulary", "gender is only valid for nouns")
                tense = item.get("tense")
                person = item.get("person")
                number = item.get("number")
                if tense is not None and tense not in VALID_TENSES:
                    _error(report, line_number, entry_id, "invalid_vocabulary", f"unknown tense {tense!r}")
                if person is not None and person not in VALID_PERSONS:
                    _error(report, line_number, entry_id, "invalid_vocabulary", f"unknown person {person!r}")
                if number is not None and number not in VALID_NUMBERS:
                    _error(report, line_number, entry_id, "invalid_vocabulary", f"unknown number {number!r}")
                if (tense or person or number) and part_of_speech != "verb":
                    _error(report, line_number, entry_id, "invalid_vocabulary", "conjugation is only valid for verbs")
                if person or number:
                    if tense is None:
                        _error(report, line_number, entry_id, "invalid_vocabulary", "person and number need a tense")
                    elif tense in NON_PERSONAL_TENSES:
                        _error(report, line_number, entry_id, "invalid_vocabulary", f"{tense} has no person or number")
                    elif person is None or number is None:
                        _error(report, line_number, entry_id, "invalid_vocabulary", "personal tenses need both person and number")

        tags = entry.get("tags", [])
        if not isinstance(tags, list):
            _error(report, line_number, entry_id, "invalid_tags", "tags must be a list")
        elif any(not isinstance(tag, str) or not tag.strip() for tag in tags):
            _error(report, line_number, entry_id, "invalid_tags", "tags must not be empty")
        elif any(_has_control(tag) for tag in tags):
            _error(report, line_number, entry_id, "control_character", "tags contain control characters")

        spanish = _words(entry["es"]) if isinstance(entry.get("es"), str) else []
        for item in vocabulary if isinstance(vocabulary, list) else []:
            term = item.get("term") if isinstance(item, dict) else None
            if not isinstance(term, str) or not term.strip():
                continue
            wanted = _words(term)
            if wanted and not any(spanish[i : i + len(wanted)] == wanted for i in range(len(spanish))):
                report.findings.append(
                    Finding(line_number, entry_id, "vocabulary_term_missing", f"term {term!r} does not appear in the Spanish text")
                )
        if (
            isinstance(entry.get("es"), str)
            and isinstance(entry.get("en"), str)
            and _words(entry["es"]) == _words(entry["en"])
        ):
            report.findings.append(
                Finding(line_number, entry_id, "translation_matches_source", "translation repeats the Spanish text")
            )

        report.entries.append(entry)

        if status == "draft":
            report.findings.append(
                Finding(line_number, entry_id, "draft_translation", "translation awaiting human review")
            )
        source_text = entry.get("source")
        if (
            isinstance(source_text, str)
            and not source_text.lower().startswith("original")
            and not DATED_SOURCE.search(source_text)
        ):
            report.findings.append(
                Finding(line_number, entry_id, "source_citation_missing", "source has no dated collection citation")
            )

    if not report.entries:
        _error(report, 0, "", "empty_collection", "collection is empty")

    return report


def validate_file(path: Path) -> Report:
    """Read and validate a JSONL collection."""
    text = path.read_text(encoding="utf-8")
    return validate_text(text, str(path))
