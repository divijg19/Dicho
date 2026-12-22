# `dicho`

A Spanish language companion for your terminal.

`dicho` is a local-first, offline-capable command-line tool whose purpose is to make Spanish a recurring part of everyday computing. It combines curated expressions and literature, a personal vocabulary collection, learning history, linguistic analysis, and personalised content discovery.

> Status: v0.12.7. Daily lessons support eight modes, a configurable direction, and personal decks. Run `dicho --help` to get started. Translations are drafts awaiting review.

## Principles

- The daily Spanish experience comes first. It is the reason the project exists.
- Core functionality is local and offline, with no network and no account required.
- Rust is the application language. The CLI must work with Python and Mojo absent.
- Python prepares data and analysis offline, never as a runtime dependency.
- Mojo work stays isolated from the core application.
- The project remains small enough to maintain as a personal learning tool.

## Quick start

```sh
cargo run                                                            # today's lesson, then rotating encounters
cargo run -- daily                                                   # today's entry without a prompt
cargo run -- random                                                  # a random entry
cargo test                                                           # Rust tests
uv run --project python python -m unittest discover -s python/tests  # Python tests
uv run --project python python -m dicho_data validate                 # corpus validation
uv run --project python python -m dicho_data regenerate               # regenerate derived data
uv run --project python python -m dicho_data stats                    # corpus statistics
```

The default command adapts to the terminal: an interactive lesson when stdin and stdout are terminals, or one entry when output is redirected. See [Lessons](#lessons) for the workflow.

## Lessons

A daily lesson is a short session tied to one curated entry. Completion is tracked in `lessons.json` under the data directory, per UTC date and content source.

### Modes

| Mode | Activity |
| --- | --- |
| `read` | Show the entry, its translation, and featured vocabulary. |
| `recall` | Prompt in one language and write the other. |
| `vocabulary` | Ask for the English meaning of the featured term. |
| `choice` | Pick the matching translation from up to three options. |
| `cloze` | Fill in the missing word in a sentence, with hints. |
| `matching` | Pair Spanish entries with shuffled English translations. |
| `order` | Rebuild a sentence from shuffled, numbered words. |
| `guess` | Reveal a hidden word letter by letter. |

### Themes

| Theme | Activity mix |
| --- | --- |
| `daily` | Read, a recognition game, and a production game. Harder entries add one more production activity. |
| `words` | Vocabulary, matching, and guess. |
| `writing` | Cloze, recall, and order. |
| `reading` | Read, choice, and order. |

### Starting and steering

- `dicho` in a terminal starts or resumes today's lesson. `dicho lesson` also accepts piped input.
- `--mode <mode>` focuses one activity. `--theme <theme>` changes the mix for a new session.
- `--entry <id>` practises one entry; `--from saved|vocab` draws a new lesson from personal material. Empty decks explain how to fill them.
- `--direction es-en|en-es|mixed` sets the prompt language for recall and cloze. The default is English to Spanish; `mixed` alternates by date and entry.
- `--status` reports the saved state without changing it. `--restart` starts over, optionally with another mode or theme. `--practice` runs without touching daily progress.
- `lesson_mode` in the config file sets the default mode for new lessons. An explicit `--mode` or `--theme` overrides it; choose only one. An unfinished lesson keeps its saved mode and theme until `--restart`. Use `--status` on its own to inspect progress.

### While a lesson runs

Lessons wrap long lines to the terminal width and print a page normally when it is taller than the screen. They replace the screen only when both input and output are terminals. Set `"display": "scroll"` to keep earlier prompts visible. Redirecting either stream or using `TERM=dumb` also disables screen replacement.

- Enter finishes a read activity and `q` quits. In recall, vocabulary and cloze, `?` gives a hint. The question stays visible when you ask for help or retry.
- In Adivina, type `/q` to guess the letter `q`. Repeated guesses and invalid input cost no attempts.
- Vocabulary and English cloze answers accept the listed meaning and its curated alternatives. Notes about word origins are shown after answering.
- Answers ignore case, incidental punctuation, spacing and missing vowel accents. Lessons distinguish `ñ` from `n` even though search accepts either. Accent-only differences, near misses and hinted answers are called out.
- An interrupted lesson resumes at the next activity. Missed activities are replayed once under `Repaso` with a different game where one fits; answers that were recovered or hinted count as finished instead. `dicho review` is the spaced follow-up across days.
- `dicho lesson --status` also shows the consecutive-day streak and, when any are scheduled, reviews including how many are due. After completion, bare `dicho` shows rotating encounters that avoid the last ten seen items.
- Encounters print the entry id. In a terminal they also show the save and practice commands for it, so you never have to search for the id.
- `dicho review` revisits activities you missed (incorrect, hinted or recovered) in the last `--days` (default 7), newest first and at most `--limit` (default 5). `--mode` restricts the activity and `--list` shows the queue without starting; when nothing is due, the next review date is shown. Reviewed activities are scheduled again after 1, 2, 4, 7, then 14 days, and a mistake resets the interval. It never changes lesson progress, and finished reviews are recorded in history. `review --cards` lists every scheduled card, and `review --forget <entry>` drops them (with `--mode`, only that activity). `review --from saved|vocab` reviews a personal deck instead of missed lesson work.
- With redirected input or output, bare `dicho` never prompts: the first encounter on a UTC date shows the deterministic daily entry, and later encounters rotate.

## Configuration and state

The config file at `~/.config/dicho/config.json` can set `color` (`auto`, `always`, or `never`), `display` (`pages` or `scroll`), a default `source` path, and lesson preferences: `lesson_mode` or `lesson_theme` (not both), and `direction`. Unknown keys are rejected. For each lesson setting, an explicit flag wins, then a saved lesson, then the config value. `DICHO_CONFIG_DIR` and `XDG_CONFIG_HOME` override its location. In `auto`, redirected output is plain; `NO_COLOR` and `TERM=dumb` always disable styling.

Saved entries, personal vocabulary, daily rotation, lesson progress and review cards live in versioned local files under the XDG data directory; history is append-only and records daily encounters, lesson completions, and saved-entry changes. Daily rotation and lessons are tracked separately for each content source, and saved entries, vocabulary links and history events record their source too, so `vocab clean` only checks links from the active collection. | File | Contents |
| --- | --- |
| `saved.json` | Saved entry ids, per content source |
| `vocabulary.json` | Personal terms, meanings and entry links |
| `lessons.json` | Daily lesson progress, outcomes and Repaso state |
| `review.json` | Spaced review cards, per content source |
| `history.jsonl` | Append-only daily, lesson, save, unsave and review events |
| `daily-state.json` | Encounter rotation and recently seen entries |

Set `DICHO_DATA_DIR` to choose a different data location. `dicho doctor` checks each of these files and reports every problem at once. Daily encounters are recorded once per UTC date and source.

## Terminal support

Styling and screen replacement are independent: colour follows `color`, `NO_COLOR` and `TERM`, while lessons only replace the screen when both streams are terminals, `TERM` is not dumb, and `display` is `pages`.

| Environment | Styling | Lesson output |
| --- | --- | --- |
| Interactive terminal | per `color` | in-place pages |
| `NO_COLOR` set | plain | in-place pages |
| `TERM=dumb` | plain | append-only |
| `display: scroll` | per `color` | append-only |
| Redirected output | plain in `auto` | append-only, no prompt |
| Narrow or short terminal | per `color` | wrapped text; tall pages append |

Everything meaningful is written as text, not colour, so plain output loses nothing. The experimental full-screen browser (`dicho tui`) needs a Unix terminal: it switches to raw mode and the alternate screen, restores both on exit, and moves with `j`/`k`. Custom collections must not contain control characters; they are rejected when loaded.

## Commands

Use `dicho --help` for examples and `dicho <command> --help` for command options.

### Daily use

| Command | Description |
| --- | --- |
| `dicho` | Start today's lesson in a terminal, then show rotating encounters after completion |
| `dicho lesson [--mode read\|recall\|vocabulary\|choice\|cloze\|matching\|order\|guess]` | Start a lesson in the chosen mode or restart it in the saved mode |
| `dicho review` | Revisit activities you missed in recent lessons (`--days`, `--limit`) |
| `dicho next` | One suggestion for what to do next, with the reason |
| `dicho lesson --status` | Show today's lesson state without changing it |
| `dicho lesson --restart [--mode <mode>]` | Discard today's lesson and start again |
| `dicho lesson --practice [--mode <mode>]` | Try a lesson without affecting today's progress |
| `dicho daily` | Show today's entry without a prompt |
| `dicho random` | Show a random entry other than today's when another is available |

`dicho repeat` remains as a compatibility alias for `dicho daily`, and `dicho saved` for `dicho browse --saved`; both are hidden from help.

### Discovery

| Command | Description |
| --- | --- |
| `dicho browse [--saved]` | List entries with category and heuristic difficulty, optionally only saved ones; `--interactive` reads them page by page and accepts `s` for saved entries and `/text` to search |
| `dicho show <id>` | Show one entry in full |
| `dicho categories` | List categories with counts |
| `dicho tags` | List tags with counts |
| `dicho search <terms>` | Search text, translation, tags, source, and vocabulary |
| `dicho related <id>` | Entries sharing vocabulary, tags or category, strongest first (`--limit`) |
| `dicho analyze <text\|id>` | Split words into syllables and explain their stress and written accents |
| `dicho accent` | Practise restoring accents in curated sentences (`--entry`, `--limit`) |

### Saved entries and history

| Command | Description |
| --- | --- |
| `dicho save <id>` | Save an entry for later |
| `dicho unsave <id>` | Remove an entry from saved items |
| `dicho history` | Show recent learning events |
| `dicho config` | Show resolved config and data paths and current settings |
| `dicho doctor` | Check every state file and the configuration, reporting each problem |
| `dicho completions <shell>` | Print shell completions (bash, zsh, fish, …) |
| `dicho tui` | Full-screen browser (experimental, Unix terminals) |

### Personal vocabulary

| Command | Description |
| --- | --- |
| `dicho vocab add <term> --meaning <text>` | Add a personal vocabulary item |
| `dicho vocab practice` | Practise personal vocabulary (`--saved`, `--limit`) |
| `dicho vocab list` | List personal vocabulary |
| `dicho vocab search <query>` | Search personal vocabulary (shorthand for `vocab list --search`) |
| `dicho vocab show <id>` | Show one vocabulary item |
| `dicho vocab edit <id>` | Edit a vocabulary item |
| `dicho vocab clean` | Remove stale curated entry references |
| `dicho vocab remove <id>` | Remove a vocabulary item |
| `dicho vocab save <id>` | Mark a vocabulary item as saved |
| `dicho vocab unsave <id>` | Remove the saved flag |

The `--source` flag is global and can be used with any content command. It expects a JSONL file following the curated schema. `browse` and `search` accept `--category`, `--tag`, `--min-difficulty`, `--max-difficulty`, `--class` (a part of speech present in the entry's vocabulary), `--gender`, and `--sort id|difficulty|length`. `history` accepts `--limit`, `--kind daily|lesson|save|unsave|review`, `--entry <id>`, `--since <YYYY-MM-DD>`, and `--stats` for counts by kind. Passing `--source <path>` restricts history to events from that collection. `vocab add` accepts `--example`, `--notes`, and repeated `--entry` flags to associate an item with curated entries, or `--from-entry <id>` (optionally with `--term`) to capture a curated term, meaning and sentence. `vocab practice` quizzes personal terms without touching lesson progress. `vocab edit` accepts `--meaning`, `--example`, `--notes`, `--clear-example`, `--clear-notes`, `--add-entry`, and `--remove-entry`. `vocab list` accepts `--search`, `--saved`, `--entry`, `--limit`, and `--offset`, and prints items in term order.

Search is case insensitive and ignores Spanish accents, so `abarca` finds `abarca` in either form. Punctuation is ignored too. Matching is by whole word by default. Add `--substring` to match inside words. Vocabulary search matches inside words instead.

If a configured collection is unavailable, `history`, `unsave`, and personal vocabulary commands that don't need to look up curated entries still work. `vocab clean` and adding entry links still require the collection.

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

## Documentation

- [User guide](docs/USER_GUIDE.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Content provenance policy](docs/CONTENT_PROVENANCE.md)
- [Content audit](docs/CONTENT_AUDIT.md)
- [Roadmap](docs/ROADMAP.md)
- [Development workflow](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

## Licence

Code is licensed under the [MIT licence](LICENSE). Content licensing and attribution are governed separately by the [content provenance policy](docs/CONTENT_PROVENANCE.md).
