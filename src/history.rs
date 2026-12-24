//! Append-only learning events and their filters.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::daily;
use crate::storage::{data_dir, lock_state, source_display, source_key};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Daily,
    Lesson,
    Save,
    Unsave,
    Review,
    Converse,
}

impl EventKind {
    pub const ALL: [Self; 6] = [
        Self::Daily,
        Self::Lesson,
        Self::Save,
        Self::Unsave,
        Self::Review,
        Self::Converse,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Lesson => "lesson",
            Self::Save => "save",
            Self::Unsave => "unsave",
            Self::Review => "review",
            Self::Converse => "converse",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub time: String,
    pub kind: EventKind,
    pub id: String,
    /// Content source key.
    pub source: String,
    /// Extra context such as the reviewed activity and outcome.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

fn path() -> Result<PathBuf> {
    Ok(data_dir()?.join("events.jsonl"))
}

fn for_each_event(path: &Path, mut visit: impl FnMut(Event)) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let file = File::open(path).with_context(|| format!("cannot read {}", path.display()))?;
    for (index, line) in BufReader::new(file).lines().enumerate() {
        let line = line.with_context(|| format!("cannot read {}", path.display()))?;
        if line.trim().is_empty() {
            continue;
        }
        let event: Event = serde_json::from_str(&line)
            .with_context(|| format!("invalid history event on line {}", index + 1))?;
        visit(event);
    }
    Ok(())
}

fn read_events(path: &Path) -> Result<Vec<Event>> {
    let mut events = Vec::new();
    for_each_event(path, |event| events.push(event))?;
    Ok(events)
}

/// Validate and count history events without retaining them.
pub fn count() -> Result<usize> {
    let path = path()?;
    if !path.exists() {
        return Ok(0);
    }
    let _lock = lock_state(&path)?;
    let mut count = 0;
    for_each_event(&path, |_| count += 1)?;
    Ok(count)
}

fn append_event(
    path: &Path,
    kind: EventKind,
    id: &str,
    source: &str,
    detail: Option<&str>,
) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let event = Event {
        time: daily::timestamp()?,
        kind,
        id: id.to_owned(),
        source: source.to_owned(),
        detail: detail.map(str::to_owned),
    };
    let line = serde_json::to_string(&event)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    writeln!(file, "{line}")?;
    Ok(())
}

pub fn append(
    kind: EventKind,
    id: &str,
    source: Option<&Path>,
    detail: Option<&str>,
) -> Result<()> {
    let path = path()?;
    let _lock = lock_state(&path)?;
    append_event(&path, kind, id, &source_key(source)?, detail)
}

/// Record a daily encounter once per UTC date and content source.
pub fn record_daily_if_new(date: &str, id: &str, source: Option<&Path>) -> Result<bool> {
    let path = path()?;
    let _lock = lock_state(&path)?;
    let key = source_key(source)?;
    let events = read_events(&path)?;
    if events.iter().any(|event| {
        event.kind == EventKind::Daily && event.time.starts_with(date) && event.source == key
    }) {
        return Ok(false);
    }
    append_event(&path, EventKind::Daily, id, &key, None)?;
    Ok(true)
}

/// Events matching the optional kind, entry, start date and source key.
fn selected(
    kind: Option<EventKind>,
    entry: Option<&str>,
    since: Option<&str>,
    source: Option<&str>,
) -> Result<Vec<Event>> {
    let path = path()?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let _lock = lock_state(&path)?;
    Ok(read_events(&path)?
        .into_iter()
        .filter(|event| {
            kind.is_none_or(|kind| event.kind == kind)
                && entry.is_none_or(|entry| event.id == entry)
                && since.is_none_or(|since| event.time.get(0..10).is_some_and(|date| date >= since))
                && source.is_none_or(|key| event.source == key)
        })
        .collect())
}

pub fn recent(
    limit: usize,
    kind: Option<EventKind>,
    entry: Option<&str>,
    since: Option<&str>,
    source: Option<&str>,
) -> Result<Vec<Event>> {
    let events = selected(kind, entry, since, source)?;
    let start = events.len().saturating_sub(limit);
    Ok(events[start..].to_vec())
}

/// Nonzero event counts per kind, in a fixed order.
pub fn stats(
    kind: Option<EventKind>,
    entry: Option<&str>,
    since: Option<&str>,
    source: Option<&str>,
) -> Result<Vec<(EventKind, usize)>> {
    let events = selected(kind, entry, since, source)?;
    Ok(EventKind::ALL
        .into_iter()
        .map(|kind| {
            (
                kind,
                events.iter().filter(|event| event.kind == kind).count(),
            )
        })
        .filter(|(_, count)| *count > 0)
        .collect())
}

pub fn lines(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .map(|event| {
            let source = if event.source == "embedded" {
                String::new()
            } else {
                format!("  [{}]", source_display(&event.source))
            };
            let detail = event
                .detail
                .as_ref()
                .map_or_default(|detail| format!("  ({detail})"));
            format!(
                "{}  {}  {}{source}{detail}",
                friendly_time(&event.time),
                event.kind.as_str(),
                event.id
            )
        })
        .collect()
}

/// `2026-11-26T09:30:00Z` becomes `2026-11-26 09:30`, keeping the reader's
/// local clock out of it since events are stored in UTC.
fn friendly_time(time: &str) -> String {
    match (time.get(0..10), time.get(11..16), time.as_bytes().get(10)) {
        (Some(date), Some(clock), Some(b'T')) => format!("{date} {clock}"),
        _ => time.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_kind_names_are_stable() {
        assert_eq!(EventKind::Daily.as_str(), "daily");
        assert_eq!(EventKind::Lesson.as_str(), "lesson");
        assert_eq!(EventKind::Save.as_str(), "save");
        assert_eq!(EventKind::Unsave.as_str(), "unsave");
        assert_eq!(EventKind::Review.as_str(), "review");
    }

    #[test]
    fn friendly_time_keeps_unknown_formats() {
        assert_eq!(friendly_time("2026-11-26T09:30:00Z"), "2026-11-26 09:30");
        assert_eq!(friendly_time("unknown"), "unknown");
    }

    #[test]
    fn lines_render_events_compactly() {
        let events = vec![
            Event {
                time: "2026-11-26T09:30:00Z".to_owned(),
                kind: EventKind::Daily,
                id: "refran-001".to_owned(),
                source: "embedded".to_owned(),
                detail: None,
            },
            Event {
                time: "2026-11-27T10:00:00Z".to_owned(),
                kind: EventKind::Save,
                id: "refran-002".to_owned(),
                // Hex-encoded "/tmp/collection.jsonl".
                source: "2f746d702f636f6c6c656374696f6e2e6a736f6e6c".to_owned(),
                detail: Some("recall correct".to_owned()),
            },
        ];
        assert_eq!(
            lines(&events),
            vec![
                "2026-11-26 09:30  daily  refran-001",
                "2026-11-27 10:00  save  refran-002  [/tmp/collection.jsonl]  (recall correct)",
            ]
        );
    }
}
