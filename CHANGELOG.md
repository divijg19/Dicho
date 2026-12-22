# Changelog

## v0.0.1: Foundation

- Establish project identity and documentation.
- Add Rust CLI scaffolding with a runnable root command and tests.
- Add the Python data package skeleton and a smoke test with no dependencies.
- Define the raw / imported / curated / processed / artifacts data layout.
- Record the content provenance policy and development workflow.

## v0.0.2: Python tooling

- Pin the Python interpreter for the data package.
- Commit the uv lockfile and ignore setuptools build artifacts.
- Document the uv setup and test workflow.

## v0.1.0: Daily Spanish foundation

- Show a daily Spanish entry with translation, category, source, and featured vocabulary.
- Add `random` and `repeat` commands alongside the default daily command.
- Select daily content by a stable date hash over identifier sorted entries.
- Embed an initial collection of 20 traditional refranes and sayings.
- Mark all initial translations as drafts pending human review.

## v0.1.1: Collection validation

- Validate embedded entries when loading, with line numbers in error messages.
- Reject empty collections, duplicate identifiers, blank fields, and empty vocabulary.
- Correct the daily date documentation to state UTC.
- Add negative tests for malformed collections.

## v0.1.2: Selection and documentation polish

- Skip today's entry when serving a random entry.
- Test that a range of dates maps to more than one entry.
- Add a command reference to the README and document the UTC rollover.

## v0.2.0: Browsing and inspection

- Add browse, show, categories, and tags commands.
- Add a numeric heuristic difficulty estimate to every entry.
- Grow the curated collection from 20 to 40 entries using Sbarbi 1922 as the primary public domain source.
- Record the source citation in data/raw/SOURCES.md.

## v0.2.1: Search

- Add search across Spanish text, English translation, tags, source, author, and vocabulary.
- Fold Spanish diacritics and case so unaccented queries match accented text.
- Add unit and integration tests for search behaviour.

## v0.2.2: Filters and saved entries

- Add category, tag, and difficulty range filters to browse and search.
- Add save, unsave, and saved commands backed by a local JSON file.
- Resolve the data path from DICHO_DATA_DIR, XDG_DATA_HOME, or the home directory.
- Add unit and integration tests for filters and saved entry round trips.

## v0.2.3: Recent content history

- Add an append only JSONL event log under the local data directory.
- Record daily encounters once per UTC date, plus save and unsave events.
- Add a history command with a limit option.
- Add unit and integration tests for event rendering and deduplication.

## v0.2.4: Search and filter polish

- Fold searchable fields once when building an index instead of on every query.
- Match whole words by default, with a substring option.
- Fold category filter values for consistent case handling.
- Consolidate repeated entry lookup, line printing, and daily selection logic.

## v0.2.5: Storage robustness and tooling consistency

- Write saved state through a temporary file and rename so writes are atomic.
- Validate the saved state version and deduplicate identifiers on load.
- Align the Python package version with the CLI release.
- Add a clippy gate to the documented verification commands.

## v0.3.0: Canonical corpus and validation

- Make Python the canonical owner of the entry schema and validation rules.
- Add a validate command with text, strict, and JSON report modes.
- Report draft translations and missing dated source citations as quality findings.
- Locate repository data independently of the current directory, with a DICHO_ROOT override.

## v0.3.1: Reproducible data pipeline

- Add import, normalise, report, export, and regenerate stages using only the standard library.
- Record verified Sbarbi excerpts as raw source material with provenance.
- Deduplicate imported excerpts against curated entries using folded Spanish text.
- Write deterministic quality report and corpus artifacts with input digests.
- Add CI verification that regenerates derived data and fails on stale artifacts.

## v0.3.2: Corpus statistics and tabular transformation

- Add pandas corpus statistics with distributions, completeness, lengths, and surface level word frequency.
- Add Polars transforms that write deterministic entries, vocabulary, and tag tables.
- Generate JSON and Markdown statistics reports.
- Fold analysis and transformation into regenerate and CI artifact checks.
- Extend byte deterministic regeneration tests to every generated artifact.
- Isolate storage unit tests so parallel runs cannot share a temporary directory.

## v0.3.3: Search and unsave correctness

- Tokenize queries with the same rule as the search index so punctuation and combining marks no longer break whole word matching.
- Make unsave a silent no-op with no history event when the entry is not saved.
- Add regression tests for punctuated queries and idempotent unsave.

## v0.4.0: Personal vocabulary collection

- Add personal vocabulary with meanings, examples, notes, creation dates, and saved flags.
- Associate vocabulary items with curated entries through stable identifiers.
- Add vocab add, list, search, show, remove, save, and unsave commands.
- Persist vocabulary locally in a versioned JSON file under the XDG data directory.

## v0.4.1: Vocabulary completeness and correctness

- Add vocab edit for meanings, examples, notes, and entry associations while keeping ids stable.
- Sort vocabulary listing and search output by term and meaning.
- Show personal vocabulary attached to an entry in the entry detail view.
- Add vocab clean to remove stale curated entry references.

## v0.4.2: Fortune like default and content sources

- Add a rotating secondary entry on repeated default invocations for the same UTC date.
- Add a global source flag for loading alternative curated JSONL collections.
- Extend the collection with expressions, useful sentences, graded material, and public domain literary content from Cervantes.
- Keep language tests and analysis opt in and off the default path.

## v0.4.3: Focused default and content breadth

- Show exactly one entry per default invocation and switch from daily to rotating mode on later calls
- Avoid the last ten seen entries when choosing a rotating entry
- Remove source, licence, and tags from the default rendering while keeping them in detail views
- Add four verified public domain literary entries from Góngora, Calderón, Sor Juana, and Bécquer

## v0.4.4: Terminal IO foundation

- Add an injectable terminal layer with scripted input and captured output for tests.
- Style headings and prompts only on a real terminal, honouring NO_COLOR and dumb terminals.
- Keep output plain when redirected and ignore broken pipes quietly.
- Route all rendering through the terminal layer without changing command output.

## v0.4.5: Configuration and state consolidation

- Add a minimal config file for colour policy and a default content source.
- Add a shared versioned JSON state helper with atomic writes.
- Move saved entries, personal vocabulary, and daily rotation onto the shared helper.
- Test config parsing, missing optional fields, and version rejection.

## v0.4.6: Command and test architecture

- Keep CLI parsing, configuration, content loading, and terminal setup in the entry point.
- Separate entry and vocabulary command handlers without changing command output or local state.
- Split CLI integration tests into focused suites with shared test helpers.

## v0.5.0: Daily read lesson

- Start a daily read lesson from an interactive bare invocation or `dicho lesson`.
- Complete the lesson with Enter or quit and restart from the beginning later.
- Track completion locally per UTC date and content source. Keep bare invocations noninteractive when input or output is redirected.

## v0.5.1: Translation recall lessons

- Add `dicho lesson --mode recall` to prompt in English and reveal the Spanish reference after an answer.
- Restart unfinished lessons in their saved mode and preserve existing read lesson records.

## v0.5.2: Featured vocabulary lessons

- Add `dicho lesson --mode vocabulary` to show the featured term in its Spanish entry and reveal the curated gloss after an answer.
- Restart unfinished vocabulary lessons in their saved mode without recording answers or changing personal vocabulary.

## v0.5.3: Multiple-choice lessons

- Add `dicho lesson --mode choice` with distinct translations from the active collection and stable option order across restarts.
- Reveal the reference after a valid choice. Fall back to the read activity when there is no distinct alternative.

## v0.5.4: Daily commands and CLI help

- Explain the daily workflow in `dicho --help` and make `repeat` an alias for `daily`.
- Keep history, unsave, and personal vocabulary operations that do not use curated entries available when the configured source is unavailable.

## v0.5.5: Lesson status and deliberate restart

- Add `dicho lesson --status` to report today's lesson state without changing it.
- Add `dicho lesson --restart [--mode <mode>]` to discard an unfinished lesson and start over.
- Name the next step when a lesson is cancelled or choice input is invalid.

## v0.5.6: Practice lessons and a default mode

- Add `dicho lesson --practice [--mode <mode>]` without changing daily completion, rotation, or history.
- Add a `lesson_mode` config option for new lessons, with explicit `--mode` taking precedence.
- Update Rust and Python dependencies.

## v0.5.7: Consistent daily encounters across sources

- Scope daily rotation to the active content source while keeping existing embedded rotation files valid.
- Save the counter and recent list together under a file lock so overlapping invocations do not lose counts.

## v0.5.8: CLI ergonomics and v0.5 wrap-up

- Compare recall answers ignoring case, accents, punctuation, and spacing.
- List valid categories when a category filter is rejected, and require nonblank vocabulary terms, meanings, and search queries.
- Reject a zero history limit and edits with no options. Keep embedded rotation files free of an empty `sources` field.
- Update the roadmap, workflow documentation, and release metadata.

## v0.5.9: Daily lesson sessions

- Compose a new lesson from a read activity, a recognition game, and a recall activity, with progress and a closing summary.
- Keep `--mode` as a single focused activity and preserve older single-activity lesson records.

## v0.5.10: Resumable sessions and missed-item replay

- Save activity progress and outcomes so an interrupted lesson resumes at the next activity.
- Replay missed activities once after the main pass, and show activity states in `dicho lesson --status`.

## v0.5.11: Completa cloze lessons

- Add `dicho lesson --mode cloze` with the featured word hidden from its Spanish sentence and the translation as context.
- Accept case, accent, and spacing variants, offer a progressive hint ladder, and fall back to read or recall when the entry lacks a usable term.

## v0.5.12: Empareja matching lessons

- Add `dicho lesson --mode matching` with up to four distinct Spanish and English pairs and a deterministic shuffle.
- Count mistakes and keep prompting until every pair is matched. Fall back to read when the collection is too small.

## v0.5.13: Ordena sentence lessons

- Add `dicho lesson --mode order` to rebuild a sentence from shuffled words by entering their numbers.
- Reprompt on incomplete sequences, compare ignoring punctuation, and reveal the reference at the end.

## v0.5.14: Adivina word lessons

- Add `dicho lesson --mode guess` to reveal a hidden featured word letter by letter, with its meaning as the clue.
- Accept single letters, accent-free guesses, or the whole word, with six wrong guesses allowed.

## v0.5.15: Lesson decks, direction, and CI

- Add `--entry <id>` and `--from saved|vocab` to draw a new lesson from chosen material, with guidance for empty decks.
- Add `--direction es-en|en-es|mixed` for recall and cloze prompts.
- Run CI once per pull request instead of on both branch pushes and PRs, with least-privilege permissions, cancellation of superseded runs, locked dependencies, and a full generated-data check.

## v0.5.16: Themed lesson profiles

- Add `--theme daily|words|writing|reading`, each with its own activity mix.
- Keep `--mode` as a focused override and show the theme in lesson status.

## v0.5.17: Hardened lesson and state loops

- Require a finished plan and resolved replay before a lesson is marked complete.
- Report theme conflicts with the saved theme, and keep matching pairs within the lesson pool.
- Vary choice alternatives by date and reveal at least one letter in short-word hints.
- Lock history writes and release the rotation lock before rendering.

## v0.5.18: CLI feedback and command edges

- Show one compact progress line per session activity instead of a duplicated activity heading.
- Report no-op and unknown-identifier outcomes for saved entries and vocabulary instead of staying silent.
- Add `dicho config` to show resolved paths and current settings.
- Group lesson modes by theme in `--mode` help and README examples.

## v0.5.19: Lesson module cleanup

- Split lesson orchestration and each activity into focused modules.
- Share activity framing and one locked lesson-state update helper.

## v0.5.20: Answer coaching

- Add `?` hints to recall and keep them in cloze.
- Note accent-only differences and near misses when comparing answers.
- Count hinted answers in the lesson summary without replaying them.

## v0.5.21: Adaptive repaso and streaks

- Give harder entries an extra production activity and review misses with a different game.
- Show the consecutive-day lesson streak in `dicho lesson --status`.

## v0.5.22: v0.5 lessons guide

- Group the lesson workflow in the README: modes, themes, steering, running, and configuration.
- Use consistent punctuation in command confirmations and clarify an incomplete Repaso.
- Add a one-line message when practice ends early, and close the v0.5 roadmap entry.

## v0.5.23: Learner feedback polish

- Report vocabulary answers as matching or differing, and count a miss for replay like other activities.
- Record a `lesson` event in the learning history on completion.
- Say when a search or filtered browse has no matches, and show the content source in `dicho lesson --status`.
- Use consistent conflict wording and hint letter counts.

## v0.5.24: In-place lesson rendering

- Buffer lesson output into pages and replace the screen at each prompt in a terminal.
- Keep piped and scripted output appended exactly as before.

## v0.5.25: Unified lesson feedback

- Show one heading per activity, with progress in it, and one draft notice per session.
- Accept a gloss answer that matches whole words of the reference.
- Report replay results accurately in the closing summary.

## v0.5.26: Streamlined command surface

- Hide the `repeat` alias while keeping it working, and share one implementation for vocabulary search and listing.
- Group lesson flags under Start and Today's lesson in help.
- Filter learning history with `history --kind`.

## v0.5.27: Compact output polish

- Label the difficulty in browse and saved listings instead of the cryptic `d=` prefix.
- Align category and tag counts with an entry-count suffix, and show history times as date and clock.
- Complete the v0.5 lessons milestone.

## v0.5.28: Collapse saved into browse

- Add `browse --saved` and hide `saved` as a compatibility alias.
- Mention the `saved`, `repeat`, and `vocab search` shorthands in their command help.
- Move the saved-entry store into its own module and keep the data-directory helper in storage.

## v0.5.29: Presentation and lesson module cleanup

- Group paging, activity progress, and the draft notice in one page state.
- Split lesson orchestration from coaching helpers into focused modules.

## v0.5.30: Lesson visual polish

- Space hidden letters in Adivina and add a hint ladder to the vocabulary activity.
- Recap the entry and activity outcomes in the closing summary, and dim secondary text.
- Add a `display` setting to choose between in-place pages and scrolling output.

## v0.5.31: Correct terminal redraw eligibility

- Require terminal input and output before replacing a lesson screen.
- Check interactive and redirected streams, scrolling, and dumb terminals in CI.

## v0.5.32: Preserve prompt context across redraws

- Keep reading, recall, vocabulary and cloze questions visible after retries.
- Retain the latest hint on a blank answer and avoid repeating questions in scrolling output.

## v0.5.33: Keep choices and matching boards visible

- Show the numbered options again after a retry and mark matched translations without renumbering them.
- Show the draft notice when any translation on the board is a draft.

## v0.5.34: Preserve word-game state on screen

- Keep the numbered words in Ordena and the clue and previous guesses in Adivina visible on retries.
- Accept `/q` for the letter q and ignore repeated words and invalid guesses when counting mistakes.

## v0.5.35: Validate lesson option combinations

- Reject simultaneous mode and theme requests and session options passed with `--status`.
- Let an explicit theme override the configured mode and explain how to change an unfinished lesson.

## v0.5.36: Separate spanish answer matching from search

- Distinguish ñ from n in lesson answers while keeping collection search forgiving.
- Normalize composed and decomposed Spanish letters and keep missing vowel accents eligible for coaching.

## v0.5.37: Support explicit vocabulary answer alternatives

- Add optional alternatives and notes to curated vocabulary and validate them in Rust and Python.
- Separate the meaning of vale from its infinitive and export the new fields in vocabulary tables.

## v0.5.38: Unify vocabulary and cloze evaluation

- Accept complete meanings and explicit alternatives in vocabulary and English cloze answers.
- Separate notes and alternative meanings in 40 glosses and keep them searchable.

## v0.5.39: Improve answer feedback and hint progression

- Skip leading punctuation in hints, handle one-letter answers, and pluralize the letter count.
- Name the matching option by number in choice feedback and label the Spanish word in cloze prompts.

## v0.5.40: Refine activity outcomes and repaso eligibility

- Record games solved after retries as recovered rather than incorrect, and keep them out of Repaso.
- Count recovered activities separately in the lesson summary and keep existing outcome values readable.

## v0.5.41: Preserve lesson context when resuming

- Store the prompt language and entry pool with the lesson so a resume matches the original session.
- Let an explicit direction flag override the saved one and keep older lesson files readable.

## v0.5.42: Checkpoint repaso progress

- Save each Repaso outcome so an interrupted review resumes at the next activity.
- Show review progress in status and incomplete-session messages, and require every review before completing.

## v0.5.43: Protect saved and vocabulary mutations

- Hold the existing state lock across saved-entry and vocabulary read-modify-write operations.
- Keep read-only vocabulary commands lock-free and record a lesson completion event only once.

## v0.5.44: Qualify saved entries and vocabulary links by source

- Record saved entries, vocabulary links and history events with their content source.
- Keep legacy unqualified references visible and safe, and restrict `vocab clean` to the active collection.

## v0.5.45: Improve recovery from invalid and stale state

- Validate lesson progress against its activities and point to the state file and restart.
- Distinguish empty decks from saved or linked entries missing in the loaded collection.
- Keep history failures from hiding a completed save, unsave or lesson.

## v0.5.46: Give every activity one presentation

- Name activities in Spanish with a short English cue and drop the repeated Daily Spanish prefix.
- Keep all activity labels in one place.

## v0.5.47: Guide the learner at lesson boundaries

- Suggest the next command when a lesson is complete or not yet started.
- Report how far an interrupted practice got and how to retry it.

## v0.5.48: Improve choice and matching quality

- Fill matching boards from the lesson pool and then the collection, so one-entry practice still works.
- Prefer clearly different translations in multiple choice and keep the reference anchored.

## v0.5.49: Refine sentence and word games

- Explain whether order input is non-numeric, out of range, incomplete or repeated, and accept commas.
- Switch very long sentences to recall instead of numbering every word.

## v0.5.50: Redesign the lesson recap and status

- End lessons with the entry, its translation, each activity outcome and any review result.
- Show the streak and next commands, and align status wording with the recap.
- Report practice progress, and make the codebase pass Clippy with pedantic lints.

## v0.5.51: Make encountered entries actionable

- Show the entry id in daily, random and rotating encounters.
- In a terminal, offer the save and practice commands, omitting save when the entry is already saved.

## v0.5.52: Improve browse and search ergonomics

- Page results with `--limit` and `--offset` on browse, search and vocab list, with a shown-range footer.
- Let search filter saved entries, document saved ordering, and suggest how to recover from empty results.

## v0.5.53: Capture vocabulary from curated entries

- Add `vocab add --from-entry` to reuse a curated term, meaning and sentence.
- Choose a specific featured term with `--term`, reject unknown terms with the available list, and keep repeats idempotent.

## v0.5.54: Practise personal vocabulary

- Add `vocab practice` with `--saved` and `--limit` for standalone personal terms.
- Share the vocabulary question, hints and feedback with lessons, and suggest practice when no entries are linked.

## v0.5.55: Complete configuration and discoverability

- Add `direction` and `lesson_theme` preferences, rejecting conflicting or unknown keys.
- Document the flag, saved-lesson, config, default precedence and show every setting in `dicho config`.

## v0.5.56: Fit lessons to narrow and short terminals

- Wrap long lesson text to the terminal width, including styled and dimmed lines.
- Print a page normally instead of clearing when it is taller than the screen, with PTY coverage at several sizes.

## v0.5.57: Complete accessibility and terminal compatibility

- Reject control characters in curated text so content cannot inject terminal escapes.
- Document the terminal support matrix and cover broken-pipe output with a unit test.

## v0.5.58: Audit the existing learning corpus

- Report featured terms missing from the Spanish text and translations that merely repeat it.
- Write the vocabulary and translation audit rules into the provenance policy; the corpus has no new findings.

## v0.5.59: Expand practical everyday spanish

- Grow the curated collection from 52 to 100 entries with greetings, travel, food, shopping, health and routine sentences.
- Give every new entry provenance, tags, honest difficulty and featured vocabulary with alternatives and notes.

## v0.5.60: Consolidate the learning milestone

- Finish the v0.5.x learner-experience roadmap with a full activity, theme and deck audit.
- Record the completed v0.5 scope in the roadmap; review sessions and learning history begin in v0.6.

## v0.6.0: Start review sessions

- Add `dicho review` to revisit missed, hinted or recovered activities from recent lessons.
- Collect weak activities per content source, newest first and deduplicated, and run them with their saved prompt language.

## v0.6.1: Filter and summarise learning history

- Add `--entry`, `--since` and `--stats` to `history` alongside `--limit` and `--kind`.
- Report no matching events separately from an empty history and validate UTC dates.

## v0.6.2: Extend review sessions

- Add `review --mode` to focus one activity and `--list` to preview the queue.
- Record finished reviews in history so they can be filtered with `history --kind review`.

## v0.6.3: Schedule reviews by confidence

- Keep spaced review cards per source in `review.json` and include due cards in the review queue.
- Move correct answers forward, repeat hinted or recovered ones, and reset after a mistake.

## v0.6.4: Surface scheduled reviews

- Show scheduled review cards and due counts in `lesson --status` and after completing a lesson.
- Consolidate the remaining v0.6.x scope into this release and record the completed milestone in the roadmap.

## v0.6.5: Keep review state from breaking commands

- Show an unavailable-review warning in status and recaps instead of failing.
- Hide the review line when no cards are scheduled.

## v0.6.6: Clarify review messages and totals

- Distinguish nothing yet, nothing due with the next date, and a mode filter that matched nothing.
- Report the full queue size when listing and the remaining work after a limited session.

## v0.6.7: Keep each card prompt direction

- Store the prompt language in every review card and reuse it when the card comes due.
- Keep older cards readable with a default direction.

## v0.6.8: Count review results honestly

- Report hinted, recovered and missed answers separately in the review summary.
- Record the reviewed activity and outcome in history events and show them alongside the entry.

## v0.6.9: Tighten learning history

- Validate real UTC dates for `--since` and let `--source` restrict history to one collection.
- Add a total to `--stats` counts.

## v0.6.10: Manage review cards

- List every scheduled card with `review --cards` and drop them with `review --forget <entry>`, optionally per activity.
- Use the current setup-uv action in CI instead of the v6 pin.

## v0.6.11: Review personal material

- Add `review --from saved|vocab` with one production activity per deck entry.
- Keep deck reviews independent of the schedule and record cards for them like any other review.

## v0.6.12: Close the learning milestone

- Page review sessions like lessons so each activity replaces the screen in a terminal.
- Document Repaso versus review and the review state, and cover review paging and scrolling in terminal tests.

## v0.6.13: Tell the truth in help

- Describe review as weak material or a personal deck, and group its options under Queue, Cards and Decks.
- Explain that history --source filters events, advertise the vocab search shorthand on vocab, and drop read from review --mode.

## v0.6.14: Share one preference model

- Apply the configured direction to deck reviews and let `--mode` force one activity for a deck.
- Rotate personal practice and deck review order by date, and accept the CLI spelling of direction values in configuration.

## v0.6.15: Make next steps consistent

- Quote suggested commands the same way everywhere and mention due reviews on encounters.
- Report saved state and the save action in `show`, and wrap listings only when output is a terminal.

## v0.6.16: Align config and review recovery

- Line up every `dicho config` setting and name the padded columns in tests.
- Skip review cards whose entry left the collection with an explicit forget hint, without a misleading nothing-due message.

## v0.6.17: Analyze spanish words

- Add `dicho analyze` for syllables, stress and written accents of any Spanish text or curated entry.
- Fold the word analyzer into the v0.6 line and keep its rules and edge cases covered by tests.

## v0.6.18: Split the lesson state module

- Separate the lesson model from its persistence in a `lesson_state` module directory.
- Keep every public path and test unchanged across the split.

## v0.6.19: Review dependencies and releases

- Document every direct dependency and its purpose in the contributor guide.
- Print the dependency overview and duplicate check in CI, and describe lightweight release tags.

## v0.6.20: Audit the corpus against a machine translation

- Compare all 100 curated translations with Google Translate and record the result per entry in `docs/CONTENT_AUDIT.md`.
- Keep every entry as draft: the 15 low matches were hand-checked and are idiomatic, not errors.

## v0.6.21: Close the review milestone

- Record the completed v0.6 scope in the roadmap after a full command journey audit.
- Keep the docs, help text and terminal checks in step with the released commands.

## v0.6.22: Explain spanish accent rules

- Add a rule column to `analyze`: required accent, diphthong split, distinguishing accent or none needed.
- Show the syllable split and stress of a featured term in entry details.

## v0.6.23: Analyse entries in context

- Add per-word averages to the analysis summary and list an entry vocabulary with in-text status.
- Split known lexical hiatuses such as huir, instruir and cruel correctly.

## v0.7.0: Add grammar metadata

- Add optional `lemma`, `part_of_speech` and `gender` to vocabulary records, validated in Rust and Python.
- Display grammar in `show` and `analyze`, export it in vocabulary tables, and document the fields.
- Move development to `dev` and tag merge commits on `main`.

## v0.7.1: Structure the vocabulary lemmas

- Move the infinitive from free-text notes into `lemma` for 58 inflected verb records and label them as verbs.
- Keep notes that add more than the infinitive and regenerate the vocabulary tables.

## v0.7.2: Classify the vocabulary

- Assign a part of speech to all 195 vocabulary records and a gender to every noun.
- Keep the grammar optional so older and custom collections still load.

## v0.7.3: Practise written accents

- Add `dicho accent` with `--entry` and `--limit`: restore the accent of a word shown in its sentence.
- Offer progressive hints (syllables, stress, accent position), score hinted answers separately, and skip words on Enter.

## v0.7.4: Conjugate the vocabulary

- Add optional `tense`, `person` and `number` to vocabulary, validated for verbs only.
- Annotate all 69 verb records with their form and export the fields in vocabulary tables.

## v0.7.5: Summarise vocabulary by class

- Count an entry vocabulary by part of speech in `analyze`, next to the per-word grammar.

## v0.7.6: Close the linguistic milestone

- Record the completed v0.7 scope in the roadmap after the full journey audit.
- Keep the analyzer, grammar metadata and accent practice covered by the suite.

## v0.8.0: Discover entries by grammar

- Add `--class` and `--gender` filters to browse and search, matching any vocabulary item.
- Report unknown classes and genders with the accepted values.

## v0.8.1: Relate entries to each other

- Add `dicho related <id>` ranking entries by shared vocabulary, tags and category, with `--limit`.
- Document the command in help and the README.

## v0.8.2: Show every vocabulary item

- List all vocabulary records with meaning, syllables, stress and grammar in `show` instead of only the first.
- Keep encounters and lessons on the compact featured line.

## v0.8.3: Sort discovered entries

- Add `--sort id|difficulty|length` to browse and search, applied before paging.
- Keep identifier order as the default and cover each order in tests.

## v0.8.4: Suggest related entries in show

- List up to three related entries at the end of `dicho show` and align the next-step line.

## v0.8.5: Close the discovery milestone

- Record the completed v0.8 scope in the roadmap.
- Keep discovery, sorting and related-entry tests with the commands they cover.

## v0.9.0: Recommend the next step

- Add `dicho next`: one suggested command with its reason, from lesson state, due reviews and personal material.
- Keep the recommendation logic pure and unit tested, with the lesson first.

## v0.9.1: Point next at weak work

- Suggest a ready-to-run practice command for the newest weak activity, with its mode.
- Keep the order: lesson, due reviews, weak activity, personal material, then an encounter.

## v0.9.2: Close the recommendation milestone

- Record the completed v0.9 scope in the roadmap.
- Keep the recommendation order and reasons covered by unit tests.

## v0.10.0: Explore entries interactively

- Add `browse --interactive`: a page of entries, read one in full, move with n and p, quit with q.
- Replace the screen between prompts in a terminal and keep append-only output when redirected.

## v0.10.1: Search inside the explorer

- Toggle saved entries with `s` and narrow the list with `/text` while browsing interactively.
- Keep the current list when a toggle cannot apply, such as saved mode with no saved entries.

## v0.10.2: Complete commands in the shell

- Add `dicho completions <shell>` for bash, zsh, fish and the other clap shells.
- Buffer the output so a closed pipe ends quietly instead of panicking.

## v0.10.3: Close the terminal milestone

- Record the delivered v0.10 terminal experience; the optional TUI and Mojo experiments stay open.
- Keep the interactive explorer, completions and broken-pipe behaviour covered by tests.

## v0.11.0: Check the analyzer against the corpus

- Assert for every curated word that syllables rejoin to it, none are empty, and exactly one is stressed.
- Keep the analysis rules covered as the corpus grows.

## v0.11.1: Read the whole vocabulary

- List every vocabulary item with syllables, stress and grammar in the lesson reading step.
- Share the vocabulary listing between `show` and reading.
- Wrap long vocabulary lines on narrow terminals.

## v0.11.2: Fuzz the analyzer and parser

- Analyse 2000 generated strings and assert they never panic and always rejoin from their syllables.
- Mutate a curated line at every position and require a value or an error, never a panic.

## v0.11.3: Diagnose local state

- Add `dicho doctor`, checking configuration, content, saved entries, vocabulary, lessons, review cards and history.
- Keep checking after a failure, then exit non-zero when anything needs attention.

## v0.11.4: Cover daily rotation in doctor

- Check the encounter rotation alongside every other state file.
- Document each state file and what it holds in the README.

## v0.11.5: Close the hardening milestone

- Record the delivered v0.11 hardening and diagnostics scope in the roadmap.
- Keep the analyzer, parser, reading and doctor checks covered by the suite.

## v0.12.0: Browse full screen

- Add the experimental `dicho tui`: a full-screen entry list and detail view with raw-mode keys and the alternate screen.
- Restore the terminal on exit and require an interactive Unix terminal.

## v0.12.1: Polish the full-screen browser

- Re-read the terminal size every frame so resizing works, and keep the selection in view.
- Show the selected position and jump to either end with g and G.

## v0.12.2: Search inside the full-screen browser

- Type / to filter entries, Enter to apply and Esc or b to clear, with the match count in the header.
- Decode typed UTF-8 and keep the selection in view.

## v0.12.3: Save from the full-screen browser

- Toggle saved state on the open entry with s and show the result in the footer.
- Record the save or unsave in history like the command line does.

## v0.12.4: Write the user guide

- Add `docs/USER_GUIDE.md` covering lessons, review, vocabulary, discovery, analysis, configuration, terminal behaviour, state and troubleshooting.
- Link it from the README documentation list.

## v0.12.5: Document the architecture

- Add `docs/ARCHITECTURE.md`: module map, output rules, state stores, the Python pipeline and the four test layers.
- Link it from the README.

## v0.12.6: Test the documented examples

- Run every shell example from the README and docs against a seeded temporary state in CI.
- Skip only interactive, placeholder or personal-collection commands.

Version milestones are tracked here until tagging begins at v0.3.x.
