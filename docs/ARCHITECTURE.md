# Architecture

`dicho` is one offline Rust CLI plus a separate Python data package. The CLI never needs Python at runtime.

```text
data/curated/entries.jsonl ──► content.rs ──► commands/ ──► io::Terminal
        ▲                          │              │
python/src/dicho_data/       lesson_state/,       display.rs
 validate, regenerate        review, saved,       spanish.rs
                             vocab, history
                                 │
                                 ▼
                    $XDG_DATA_HOME/dicho/*.json
```

## Rust CLI

| Module | Responsibility |
| --- | --- |
| `main.rs` | Loads configuration, builds the terminal and dispatches. |
| `cli.rs` | Clap definitions: commands, options, value enums and parser tests. |
| `commands/mod.rs` | Command dispatch, review and lesson entry points, shared printing. |
| `commands/entries.rs` | Discovery, encounters, `show`, save, history and the interactive explorer. |
| `commands/lesson/` | Session orchestration (`session.rs`), coaching (`coach.rs`), presentation labels and the eight activity modules. |
| `commands/vocabulary.rs` | Personal vocabulary commands and `vocab practice`. |
| `commands/analyze.rs` | Word and entry analysis output. |
| `commands/accent.rs` | Accent practice over curated sentences. |
| `commands/next.rs` | One recommendation from lesson, review and personal state. |
| `commands/doctor.rs` | Best-effort checks of every state file and the configuration. |
| `commands/tui.rs` | Experimental full-screen browser (Unix terminals). |
| `content.rs` | Curated entry model, parsing, validation and embedded collection. |
| `lesson_state/` | Lesson model (`model.rs`: modes, themes, outcomes, saved record) and persistence (`store.rs`). |
| `review.rs` | Spaced review cards and scheduling. |
| `saved.rs`, `vocab.rs` | Saved entries and personal vocabulary stores. |
| `history.rs` | Append-only event log and its filters. |
| `daily.rs`, `daily_state.rs` | Deterministic daily selection, date helpers and encounter rotation. |
| `display.rs` | Entry, detail and vocabulary rendering. |
| `io.rs` | Injectable terminal IO: prompts, styling, paging, wrapping. |
| `search.rs`, `filter.rs` | Text search index and browse filters. |
| `spanish.rs` | Rule-based syllables, stress and accent explanation. |
| `storage.rs` | XDG paths, source keys, locks and atomic state files. |
| `id.rs` | Stable hashing, identifiers and index folding. |

### Output rules

- `io::Terminal` owns all interaction. Piped or scripted output is append-only and never prompts.
- Interactive lessons and reviews buffer a page and replace the screen only when both streams are terminals, `TERM` is not dumb and `display` is `pages`.
- Long lines wrap to the terminal width; a page taller than the screen is printed normally instead of being cleared.
- Styling never carries meaning alone, and `NO_COLOR` always wins.

### State

Every store writes through `storage::save_state`, which serialises plain JSON to a temporary file and renames it atomically. State types deny unknown fields, so a file from an older shape fails loudly instead of being read partially. Mutations that read-modify-write hold `storage::lock_state` for the whole cycle. Files are keyed by content source where the data belongs to a collection.

| File | Store |
| --- | --- |
| `saved.json` | `saved::Store` |
| `vocabulary.json` | `vocab::VocabStore` |
| `lessons.json` | `lesson_state::LessonStore` |
| `review.json` | `review::ReviewStore` |
| `events.jsonl` | `history` |
| `daily-state.json` | `daily_state::Rotation` |

## Python data package

`python/src/dicho_data` validates the curated corpus, imports raw material, regenerates derived data and artifacts, and computes statistics. It is only needed for content work:

```sh
uv run --project python python -m dicho_data validate
uv run --project python python -m dicho_data scenarios
uv run --project python python -m dicho_data drills
uv run --project python python -m dicho_data regenerate
uv run --project python python -m dicho_data stats
```

The Rust and Python validators intentionally mirror each other's rules; when changing the schema, update both.

## Testing

1. **Unit tests** inside each Rust module: pure logic, stores with temporary directories, parser and renderer fixtures.
2. **CLI integration tests** in `tests/cli/`: spawn the built binary with isolated `DICHO_DATA_DIR` and `DICHO_CONFIG_DIR`.
3. **Terminal tests** in `tests/terminal.py`: drive the real binary through a PTY to check paging, wrapping, raw mode and key handling.
4. **Python tests** in `python/tests/` for the data pipeline.

The CI workflow runs formatting, Clippy with pedantic lints, all Rust tests, the terminal tests, the Python tests, corpus validation and a byte-identical regeneration check.

## Repository layout

| Path | Purpose |
| --- | --- |
| `src/` | Rust CLI and application logic |
| `data/raw/` | Immutable source material with provenance and licence records |
| `data/imported/` | Normalised material derived from `raw/` |
| `data/curated/` | Canonical entries, currently draft pending review |
| `data/processed/` | Derived linguistic features |
| `data/artifacts/` | Generated files consumed by the Rust application |
| `python/` | Standalone data-preparation package (`dicho-data`) |
| `experiments/mojo/` | Optional numerical experiments |
| `docs/` | Provenance policy and roadmap |
| `tests/` | Rust integration tests |
