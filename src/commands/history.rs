//! The history command and its filters.

use std::path::Path;

use anyhow::{Result, anyhow};

use crate::io;
use crate::{daily, history, storage};

use super::print_lines;

pub(super) fn show_history(
    limit: usize,
    kind: Option<history::EventKind>,
    entry: Option<&str>,
    since: Option<&str>,
    source: Option<&Path>,
    stats: bool,
    terminal: &mut io::Terminal,
) -> Result<()> {
    if limit == 0 {
        return Err(anyhow!("history limit must be at least 1"));
    }
    if let Some(since) = since
        && !daily::is_date(since)
    {
        return Err(anyhow!("since must be a UTC date like 2026-12-01"));
    }
    let filtered = kind.is_some() || entry.is_some() || since.is_some();
    let source_key = match source {
        Some(path) => Some(storage::source_key(Some(path))?),
        None => None,
    };
    let empty = if filtered {
        "No matching history events."
    } else {
        "No history yet."
    };
    if stats {
        let counts = history::stats(kind, entry, since, source_key.as_deref())?;
        if counts.is_empty() {
            return terminal.line(empty);
        }
        let total: usize = counts.iter().map(|(_, count)| count).sum();
        for (kind, count) in counts {
            terminal.line(&format!("{}: {count}", kind.as_str()))?;
        }
        terminal.line(&format!("total: {total}"))?;
        return Ok(());
    }
    let events = history::recent(limit, kind, entry, since, source_key.as_deref())?;
    if events.is_empty() {
        terminal.line(empty)
    } else {
        print_lines(terminal, history::lines(&events))
    }
}
