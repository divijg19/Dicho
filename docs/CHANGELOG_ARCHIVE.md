# Changelog archive

Releases before v0.5.0, kept for reference. The current changelog is [CHANGELOG.md](../CHANGELOG.md).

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

Version milestones are tracked here until tagging begins at v0.3.x.
