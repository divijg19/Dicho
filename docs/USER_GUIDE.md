# User guide

`dicho` is a local-first Spanish companion for the terminal. Everything works offline, and your progress lives in files you own.

## Getting started

```sh
dicho
```

In a terminal this starts or resumes today's lesson: a short session built around one curated entry. After the lesson it shows rotating encounters. Type `q` at any prompt to leave; progress is saved and the lesson resumes where you stopped.

When input or output is redirected, `dicho` never prompts. It prints an entry instead, which makes it safe in scripts:

```sh
dicho | head -3
```

## Daily lessons

```sh
dicho lesson                 # start or resume
dicho lesson --status        # what is saved, without changing it
dicho lesson --restart       # start today's lesson over
dicho lesson --practice      # try a lesson without touching progress
dicho lesson --mode recall   # focus one activity
dicho lesson --theme words   # change the activity mix
dicho lesson --entry refran-001
dicho lesson --from saved    # draw from saved entries or vocabulary
dicho lesson --direction es-en
```

Eight activities: read, recall, vocabulary, choice, cloze, matching, order and guess. Four themes mix them: daily, words, writing and reading. The daily theme adds an extra production activity for harder entries.

### While a lesson runs

- Enter finishes a reading step.
- `?` gives a hint in recall, vocabulary and cloze.
- Answers ignore case, punctuation, spacing and missing vowel accents; `ñ` is never treated as `n`.
- A missed activity is replayed once under **Repaso** with a different activity where one fits.
- Hinted or recovered answers are counted as finished, not missed.

## Activity reference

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

## Review and spacing

**Repaso** is the in-lesson replay. **`dicho review`** is the spaced follow-up across days.

```sh
dicho review            # due cards, then new weak activities
dicho review --list     # what would run
dicho review --cards    # every scheduled card
dicho review --forget refran-001
dicho review --from saved
```

Each finished review updates a card: correct answers move it up (reviewed after 1, 2, 4, 7, then 14 days), a mistake resets it, and hinted or recovered answers repeat the same interval. Cards are tracked per content source, remember their prompt language, and are recorded in history.

`dicho lesson --status` shows how many cards exist and how many are due.

## Conversations

```sh
dicho converse                          # today's scenario
dicho converse --list
dicho converse --scenario restaurante
```

Eight everyday scenarios are included: restaurant, introductions, directions, market shopping, pharmacy, hotel, small talk and train station. The app plays one side of a short everyday conversation and asks you to reply in Spanish. Answers ignore case and accents and count when they contain the words of an accepted reply. `?` gives a hint, `q` ends the session, and finished conversations are recorded in history.

For free conversation, point chat at a model command you already have:

```sh
export DICHO_CHAT_COMMAND="llm -m gpt-4o"
dicho chat
dicho chat --entry refran-001
```

Nothing is trained or shipped: the command receives the prompt on stdin and its output is shown. Keep your own model and keys.

## Personal vocabulary

```sh
dicho vocab add hola --meaning hello
dicho vocab add --from-entry refran-001          # capture a curated term
dicho vocab add --from-entry refran-001 --term vale
dicho vocab practice                            # quiz your own terms
dicho vocab list --search vale
dicho vocab show <id>
dicho vocab edit <id> --add-entry refran-002
dicho vocab clean
```

Items are keyed by term and meaning, so adding the same pair twice updates one record. Entry links are source-aware: cleaning one collection never removes links from another.

## Discovery

```sh
dicho browse                          # compact listing
dicho browse --category proverb --tag time
dicho browse --class verb --gender feminine
dicho browse --sort difficulty --limit 10 --offset 10
dicho browse --interactive            # read page by page, /text search, s saved
dicho search buenos días
dicho search canción --substring --saved
dicho related refran-001
dicho show refran-001
dicho categories
dicho tags
```

`--class` matches any vocabulary item of that part of speech, and `--gender` any noun of that gender. Sorting accepts `id`, `difficulty` and `length`.

## Analysis and accents

```sh
dicho analyze refran-001
dicho analyze "canción árbol"
dicho accent              # restore accents in context
dicho accent --entry refran-001 --limit 3
```

`analyze` splits each word into syllables, marks the stressed syllable, names the stress class and explains the written accent (required, diphthong split, distinguishing, or none needed). For an entry it also lists its vocabulary with grammar and counts by class.

## Saved entries and history

```sh
dicho save refran-001
dicho unsave refran-001
dicho browse --saved
dicho history
dicho history --kind lesson --limit 5
dicho history --entry refran-001 --since 2026-12-01
dicho history --stats
```

History is append-only and records daily encounters, lesson completions, saves, unsaves and reviews, each with its content source.

## Custom collections and configuration

```sh
dicho --source ~/my-collection.jsonl browse
dicho --source ~/my-collection.jsonl lesson
```

A custom collection is a JSONL file following the curated schema: `id`, `es`, `en`, `category`, `source`, `license`, `translation_status` and `vocabulary` are required. Progress, review cards and history are tracked per source.

The configuration file at `~/.config/dicho/config.json` accepts:

```json
{
  "color": "auto",
  "display": "pages",
  "direction": "en-es",
  "lesson_mode": "recall",
  "lesson_theme": "words",
  "source": "~/my-collection.jsonl"
}
```

`lesson_mode` and `lesson_theme` cannot both be set. Unknown keys are rejected. For each lesson setting, an explicit flag wins, then a saved lesson, then the config value. `DICHO_CONFIG_DIR`, `XDG_CONFIG_HOME`, `DICHO_DATA_DIR` and `XDG_DATA_HOME` relocate config and state.

## Terminal behaviour

Styling and screen replacement are independent. Lessons and reviews replace the screen only when both streams are terminals, `TERM` is not dumb, and `display` is `pages`. Set `"display": "scroll"` to keep everything on screen, or use `NO_COLOR=1` for plain text. Long lines wrap to the terminal width, and a page taller than the screen is printed normally instead of being cleared.

`dicho tui` is an experimental full-screen browser for Unix terminals (`j`/`k` move, `/` filters, `s` saves, Enter reads, `b` backs out, `q` quits). `dicho completions bash|zsh|fish` prints shell completions.

## Your data

Everything lives under the XDG data directory (`DICHO_DATA_DIR` overrides it):

| File | Contents |
| --- | --- |
| `saved.json` | Saved entry ids, per content source |
| `vocabulary.json` | Personal terms, meanings and entry links |
| `lessons.json` | Lesson progress, outcomes and Repaso state |
| `review.json` | Spaced review cards, per content source |
| `events.jsonl` | Append-only events |
| `daily-state.json` | Encounter rotation and recently seen entries |

`dicho doctor` checks every file and the configuration, reports all problems at once, and exits non-zero when something needs attention. To back up or move to another machine, copy that directory.

## Troubleshooting

- **A state file is unreadable**: `dicho doctor` names the file and the problem. A parse error usually means the file came from an older or newer `dicho`; there is no migration, so remove it to start that part fresh.
- **A lesson looks wrong or stuck**: `dicho lesson --restart` starts today's lesson fresh; `dicho lesson --status` shows the saved state first.
- **Nothing to review**: either no lesson has been finished yet, or every card is scheduled ahead; the command prints the next due date.
- **A saved or linked entry no longer exists**: `dicho review --forget <entry>` drops its review cards, and `dicho vocab edit <id> --remove-entry <entry>` drops a vocabulary link.
- **Output has no colours**: check `NO_COLOR`, `TERM=dumb`, and `"color": "auto"` with redirected output.
- **A configured collection is missing**: `history`, `unsave` and most vocabulary commands still work; commands that read entries report the path.

## Command reference

### Daily use

| Command | Description |
| --- | --- |
| `dicho` | Start today's lesson in a terminal, then show rotating encounters after completion |
| `dicho lesson [--mode read\|recall\|vocabulary\|choice\|cloze\|matching\|order\|guess]` | Start a lesson in the chosen mode or restart it in the saved mode |
| `dicho review` | Revisit activities you missed in recent lessons (`--days`, `--limit`) |
| `dicho next` | One suggestion for what to do next, with the reason |
| `dicho converse` | Practise a short conversation in Spanish |
| `dicho chat [--entry <id>]` | Chat freely through your configured model command |
| `dicho lesson --status` | Show today's lesson state without changing it |
| `dicho lesson --restart [--mode <mode>]` | Discard today's lesson and start again |
| `dicho lesson --practice [--mode <mode>]` | Try a lesson without affecting today's progress |
| `dicho daily` | Show today's entry without a prompt |
| `dicho random` | Show a random entry other than today's when another is available |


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
