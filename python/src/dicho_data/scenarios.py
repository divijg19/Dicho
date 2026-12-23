"""Validation for conversational scenario files."""

from __future__ import annotations

import json
from pathlib import Path

REQUIRED = ("id", "title", "setting", "turns")
TURN_FIELDS = ("speaker", "line", "prompt", "accept", "reply")


def validate_text(text: str, source: str = "<text>") -> list[str]:
    """Return every problem found in a JSONL scenario file."""
    problems: list[str] = []
    seen: set[str] = set()
    for number, line in enumerate(text.splitlines(), start=1):
        if not line.strip():
            continue
        where = f"{source}:{number}"
        try:
            scenario = json.loads(line)
        except json.JSONDecodeError as error:
            problems.append(f"{where}: {error}")
            continue
        if not isinstance(scenario, dict):
            problems.append(f"{where}: scenario must be an object")
            continue
        for field_name in REQUIRED:
            value = scenario.get(field_name)
            if field_name == "turns":
                if not isinstance(value, list) or not value:
                    problems.append(f"{where}: turns must be a nonempty list")
            elif not isinstance(value, str) or not value.strip():
                problems.append(f"{where}: {field_name} must be nonempty text")
        identifier = scenario.get("id")
        if isinstance(identifier, str) and identifier:
            if identifier in seen:
                problems.append(f"{where}: duplicate id {identifier!r}")
            seen.add(identifier)
        turns = scenario.get("turns")
        if not isinstance(turns, list):
            continue
        for index, turn in enumerate(turns, start=1):
            if not isinstance(turn, dict):
                problems.append(f"{where}: turn {index} must be an object")
                continue
            for field_name in TURN_FIELDS:
                value = turn.get(field_name)
                if field_name == "accept":
                    if (
                        not isinstance(value, list)
                        or not value
                        or any(not isinstance(a, str) or not a.strip() for a in value)
                    ):
                        problems.append(f"{where}: turn {index} needs nonempty accepted replies")
                elif not isinstance(value, str) or not value.strip():
                    problems.append(f"{where}: turn {index} {field_name} must be nonempty text")
    return problems


def validate_file(path: Path) -> list[str]:
    return validate_text(path.read_text(encoding="utf-8"), str(path))
