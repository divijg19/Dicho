# `dicho`

A Spanish language companion for your terminal.

`dicho` is a local-first, offline-capable command-line tool whose purpose is to make Spanish a recurring part of everyday computing. It combines curated expressions and literature, a personal vocabulary collection, learning history, linguistic analysis, and personalised content discovery.

> Status: v0.15.11. Daily lessons support eight modes, a configurable direction, and personal decks. Run `dicho --help` to get started. Translations are drafts awaiting review.

## Quick start

```sh
cargo build --release
./target/release/dicho          # today's lesson, then rotating encounters
./target/release/dicho --help   # every command
```

Redirecting input or output turns the bare command into a single entry, so it is safe in scripts.

## Documentation

- [User guide](docs/USER_GUIDE.md): lessons, review, vocabulary, discovery, analysis, configuration and data
- [Architecture](docs/ARCHITECTURE.md): modules, state files, the Python pipeline and tests
- [Content provenance policy](docs/CONTENT_PROVENANCE.md) and [content audit](docs/CONTENT_AUDIT.md)
- [Roadmap](docs/ROADMAP.md)
- [Development workflow](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

## Licence

Code is licensed under the [MIT licence](LICENSE). Content licensing and attribution are governed separately by the [content provenance policy](docs/CONTENT_PROVENANCE.md).
