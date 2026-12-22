//! Best-effort checks of local state and configuration.

use anyhow::Result;

use crate::content::Entry;
use crate::io::Terminal;
use crate::lesson_state::LessonStore;
use crate::review::ReviewStore;
use crate::{config, daily, daily_state, history, saved, storage, vocab};

/// Check every local state file and report what is wrong, without stopping at
/// the first problem.
pub(super) fn run(
    source: Option<&std::path::Path>,
    load: impl Fn() -> Result<Vec<Entry>>,
    terminal: &mut Terminal,
) -> Result<()> {
    let date = daily::today()?;
    let data_dir = storage::data_dir()?;
    let mut failed = 0;

    let config_path = config::Config::path()?;
    if !report(
        terminal,
        "Config",
        config::Config::from_path(&config_path).map(|_| config_path.display().to_string()),
    )? {
        failed += 1;
    }
    if !report(terminal, "Data", Ok(data_dir.display().to_string()))? {
        failed += 1;
    }
    if !report(
        terminal,
        "Content",
        load().map(|entries| format!("{} entries", entries.len())),
    )? {
        failed += 1;
    }
    let saved = saved::Store::new(saved::Store::default_path()?).load();
    if !report(
        terminal,
        "Saved",
        saved.map(|ids| format!("{} saved", ids.len())),
    )? {
        failed += 1;
    }
    let items = vocab::VocabStore::new(vocab::VocabStore::default_path()?).load();
    if !report(
        terminal,
        "Vocabulary",
        items.map(|items| format!("{} items", items.len())),
    )? {
        failed += 1;
    }
    let lessons = LessonStore::new(&data_dir, date.clone(), source).and_then(|store| {
        let lesson = store.status()?;
        let streak = store.streak()?;
        let state = match lesson {
            None => "not started".to_owned(),
            Some(lesson) if lesson.completed => "complete".to_owned(),
            Some(lesson) => format!("{}/{}", lesson.position(), lesson.plan().len()),
        };
        Ok::<String, anyhow::Error>(format!("{state}, {streak}-day streak"))
    });
    if !report(terminal, "Lessons", lessons)? {
        failed += 1;
    }
    let cards = ReviewStore::new(&data_dir, source).and_then(|store| store.cards());
    if !report(
        terminal,
        "Review",
        cards.map(|cards| format!("{} cards", cards.len())),
    )? {
        failed += 1;
    }
    let rotation = daily_state::Rotation::load(source).map(|rotation| rotation.summary());
    if !report(terminal, "Daily", rotation)? {
        failed += 1;
    }
    let events = history::recent(usize::MAX, None, None, None, None);
    if !report(
        terminal,
        "History",
        events.map(|events| format!("{} events", events.len())),
    )? {
        failed += 1;
    }

    if failed > 0 {
        anyhow::bail!("{failed} check(s) need attention");
    }
    terminal.line("Everything looks fine.")
}

/// Print one line per check and report whether it passed.
fn report(terminal: &mut Terminal, label: &str, result: Result<String>) -> Result<bool> {
    match result {
        Ok(detail) => {
            terminal.line(&format!("{label:<12} ok  {detail}"))?;
            Ok(true)
        }
        Err(error) => {
            terminal.line(&format!("{label:<12} error: {error:#}"))?;
            Ok(false)
        }
    }
}
