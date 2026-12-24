"""Deterministic drills calibrated from the curated corpus and scenarios."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from .text import fold_spanish


def _words(text: str) -> set[str]:
    separated = "".join(char if char.isalnum() else " " for char in fold_spanish(text))
    return set(separated.split())


def vocabulary_drills(entries: list[dict[str, Any]], limit: int = 10) -> list[dict[str, Any]]:
    """Build vocabulary recall drills for terms that occur in the entry text."""
    drills: list[dict[str, Any]] = []
    for entry in entries:
        text_words = _words(str(entry.get("es", "")))
        terms = [
            str(item["term"])
            for item in entry.get("vocabulary", [])
            if isinstance(item, dict)
            and isinstance(item.get("term"), str)
            and any(word in text_words for word in _words(item["term"]))
        ]
        if not terms:
            continue
        drills.append(
            {
                "id": entry["id"],
                "es": entry["es"],
                "terms": sorted(set(terms)),
                "difficulty": entry.get("difficulty"),
            }
        )
    drills.sort(key=lambda drill: (drill["difficulty"] is None, drill["difficulty"] or 0, drill["id"]))
    return drills[: max(0, limit)]


def conversation_drills(
    scenarios: list[dict[str, Any]], limit: int = 10
) -> list[dict[str, Any]]:
    """Build conversation prompts from scenario turns."""
    drills = [
        {
            "id": scenario["id"],
            "title": scenario["title"],
            "prompts": [str(turn["prompt"]) for turn in scenario.get("turns", [])],
        }
        for scenario in scenarios
        if isinstance(scenario, dict) and scenario.get("turns")
    ]
    drills.sort(key=lambda drill: drill["id"])
    return drills[: max(0, limit)]


def read_jsonl(path: Path) -> list[dict[str, Any]]:
    return [
        json.loads(line)
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def calibrate(
    entries_path: Path,
    scenarios_path: Path,
    limit: int = 10,
) -> dict[str, Any]:
    """Combine calibrated vocabulary and conversation drills."""
    vocabulary = vocabulary_drills(read_jsonl(entries_path), limit)
    conversations = conversation_drills(read_jsonl(scenarios_path), limit)
    return {
        "vocabulary": vocabulary,
        "conversations": conversations,
        "counts": {
            "vocabulary": len(vocabulary),
            "conversations": len(conversations),
        },
    }
