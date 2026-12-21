# Development workflow

## Branches

Development happens on version side branches off `main`, named by minor version: `v0.0.x`, `v0.1.x`, and so on. The `v0.0.x` branch holds the foundation.

## Releases

- One commit is one release. A release branch receives one commit, which is pushed individually and proposed through its own pull request into `main`.
- Keep each commit small enough to build, pass tests, and be describable in one sentence. Use `version: title` for the commit subject.
- No Git tags are created before `v0.3.x`. Version milestones are tracked in `CHANGELOG.md` until then.
- From `v0.3.x` on, each merged release commit is tagged after its pull request merges, using a lightweight tag such as `v0.6.19` that points at the verified release commit.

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
| `clap` | Command parsing and help |
| `serde`, `serde_json` | Configuration and versioned local state |
| `terminal_size` | Terminal width and height |
| `unicode-normalization` | Composed and decomposed Spanish letters |

`assert_cmd` and `predicates` are test-only. `terminal_size` has the largest transitive tree (it uses `rustix` on Unix) because the standard library cannot report a terminal size. Add a dependency only when the standard library cannot do the job, and record why here. GitHub Actions are referenced by release tag rather than commit, and `Cargo.lock` is committed so CI installs exactly what was tested.

## Rules that should not be relaxed

- The CLI must remain usable offline and without Python installed.
- Experimental components (Mojo, and later the optional TUI) must not become mandatory runtime dependencies.
- Attribution must never be invented; see [docs/CONTENT_PROVENANCE.md](docs/CONTENT_PROVENANCE.md).
