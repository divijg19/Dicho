# Development workflow

## Quick start

```sh
cargo build --release
./target/release/dicho          # today's lesson, then rotating encounters
./target/release/dicho --help   # every command
```

Redirecting input or output turns the bare command into a single entry, so it is safe in scripts.

## Branches

`main` is the release branch: every merged release lands there. Development happens on `dev`, which receives one release commit at a time and is fast-forwarded to `main` after each merge. Older version side branches (`v0.0.x` through `v0.6.x`) are retired; the release tags preserve their history.

## Releases

- One commit is one release. Work happens on `dev`; each release is one signed commit, pushed individually and proposed through its own pull request into `main`.
- Keep each commit small enough to build, pass tests, and be describable in one sentence. Use `version: title` for the commit subject.
- Each release has exactly one GitHub issue, linked from its pull request, and a title-only review recorded as the repository owner.
- No Git tags are created before `v0.3.x`. Version milestones are tracked in `CHANGELOG.md` until then.
- After the pull request merges, the release is tagged with a lightweight tag such as `v0.7.0` that points at the merge commit on `main`. Tags up to `v0.6.23` point at their release commits instead; they are historical and are never moved.

## Before proposing a release

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
uv run --project python python -m unittest discover -s python/tests
```

## Dependencies

Keep the runtime small and offline. The direct Rust dependencies are:

| Crate | Purpose |
| --- | --- |
| `anyhow` | Error context |
| `clap`, `clap_complete` | Command parsing, help and shell completions |
| `rustix` | Unix terminal raw mode |
| `serde`, `serde_json` | Configuration and local state |
| `terminal_size` | Terminal width and height |
| `unicode-normalization` | Composed and decomposed Spanish letters |

`assert_cmd` and `predicates` are test-only. Add a dependency only when the standard library cannot do the job, and record why here. GitHub Actions use floating major tags where published; `astral-sh/setup-uv` stays on its latest release tag because it does not publish a floating major tag. `Cargo.lock` is committed so CI installs exactly what was tested.

## Principles

- The daily Spanish experience comes first. It is the reason the project exists.
- Core functionality is local and offline, with no network and no account required.
- Rust is the application language. The CLI must work with Python and Mojo absent.
- Python prepares data and analysis offline, never as a runtime dependency.
- Mojo work stays isolated from the core application.
- The project remains small enough to maintain as a personal learning tool.

## Rules that should not be relaxed

- The CLI must remain usable offline and without Python installed.
- Experimental components (Mojo, and later the optional TUI) must not become mandatory runtime dependencies.
- Attribution must never be invented; see [docs/CONTENT_PROVENANCE.md](docs/CONTENT_PROVENANCE.md).
