use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::daily;
use crate::storage::{Store, lock_state};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Daily,
    Lesson,
    Save,
    Unsave,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Lesson => "lesson",
            Self::Save => "save",
            Self::Unsave => "unsave",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub time: String,
    pub kind: EventKind,
    pub id: String,
}

fn path() -> Result<PathBuf> {
    Ok(Store::data_dir()?.join("history.jsonl"))
}

fn read_events(path: &Path) -> Result<Vec<Event>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut events = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let event: Event = serde_json::from_str(line)
            .with_context(|| format!("invalid history event on line {}", index + 1))?;
        events.push(event);
    }
    Ok(events)
}

fn append_event(path: &Path, kind: EventKind, id: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let event = Event {
        time: daily::timestamp()?,
        kind,
        id: id.to_owned(),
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

pub fn append(kind: EventKind, id: &str) -> Result<()> {
    let path = path()?;
    let _lock = lock_state(&path)?;
    append_event(&path, kind, id)
}

/// Record a daily encounter once per UTC date.
pub fn record_daily_if_new(date: &str, id: &str) -> Result<bool> {
    let path = path()?;
    let _lock = lock_state(&path)?;
    let events = read_events(&path)?;
    if events
        .iter()
        .any(|event| event.kind == EventKind::Daily && event.time.starts_with(date))
    {
        return Ok(false);
    }
    append_event(&path, EventKind::Daily, id)?;
    Ok(true)
}

pub fn recent(limit: usize, kind: Option<EventKind>) -> Result<Vec<Event>> {
    let path = path()?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let _lock = lock_state(&path)?;
    let events: Vec<Event> = read_events(&path)?
        .into_iter()
        .filter(|event| kind.is_none_or(|kind| event.kind == kind))
        .collect();
    let start = events.len().saturating_sub(limit);
    Ok(events[start..].to_vec())
}

pub fn lines(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .map(|event| {
            format!(
                "{}  {}  {}",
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
    }

    #[test]
    fn friendly_time_keeps_unknown_formats() {
        assert_eq!(friendly_time("2026-11-26T09:30:00Z"), "2026-11-26 09:30");
        assert_eq!(friendly_time("unknown"), "unknown");
    }

    #[test]
    fn lines_render_events_compactly() {
        let events = vec![Event {
            time: "2026-11-26T09:30:00Z".to_owned(),
            kind: EventKind::Daily,
            id: "refran-001".to_owned(),
        }];
        assert_eq!(lines(&events), vec!["2026-11-26 09:30  daily  refran-001"]);
    }
}
