use std::path::Path;

use anyhow::{Result, anyhow};

use crate::cli::{Command, Filters, Paging, Sort};
use crate::content::Entry;
use crate::{
    browse, daily, daily_state, display, filter, history, io, saved, search, storage, vocab,
};

use super::{find_entry, print_lines};

pub(super) fn encounter(
    entries: &[Entry],
    source: Option<&Path>,
    terminal: &mut io::Terminal,
    after_lesson: bool,
) -> Result<()> {
    let date = daily::today()?;
    let daily_entry = daily::daily(entries, &date);
    let (chosen, is_daily) = {
        let mut rotation = daily_state::Rotation::load(source)?;
        let count = rotation.advance(&date);
        let is_daily = count == 1 && !after_lesson;
        let chosen = if is_daily {
            daily_entry
        } else {
            daily::rotating_excluding(entries, &date, count, rotation.recent(), &daily_entry.id)
        };
        rotation.remember(&chosen.id);
        rotation.save()?;
        (chosen, is_daily)
    };
    let heading = if is_daily {
        "Daily Spanish"
    } else {
        "Spanish encounter"
    };
    display::print_entry(terminal, chosen, heading)?;
    show_next_steps(chosen, source, &date, terminal)?;
    if is_daily {
        history::record_daily_if_new(&date, &chosen.id, source)?;
    }
    Ok(())
}

/// Identify an encountered entry and, in a terminal, how to act on it.
fn show_next_steps(
    entry: &Entry,
    source: Option<&Path>,
    date: &str,
    terminal: &mut io::Terminal,
) -> Result<()> {
    terminal.line(&format!("  Entry: {}", entry.id))?;
    if !io::Terminal::is_interactive() {
        return Ok(());
    }
    let saved = saved::Store::new(saved::Store::default_path()?).load_for(source)?;
    if saved.contains(&entry.id) {
        terminal.line(&format!("Next: 'dicho lesson --entry {}'.", entry.id))?;
    } else {
        terminal.line(&format!(
            "Next: 'dicho save {}' or 'dicho lesson --entry {}'.",
            entry.id, entry.id
        ))?;
    }
    let (_, due, _) =
        crate::review::ReviewStore::new(&storage::data_dir()?, source)?.summary(date)?;
    if due > 0 {
        terminal.line(&format!("  {due} reviews are due: 'dicho review'."))?;
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
pub(super) fn run(
    command: Command,
    entries: &[Entry],
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<()> {
    match command {
        Command::Daily => {
            let date = daily::today()?;
            let entry = daily::daily(entries, &date);
            display::print_entry(terminal, entry, "Daily Spanish")?;
            show_next_steps(entry, source, &date, terminal)?;
            history::record_daily_if_new(&date, &entry.id, source)?;
        }
        Command::Random => {
            let date = daily::today()?;
            let entry = daily::random(entries, &date);
            display::print_entry(terminal, entry, "Random Spanish")?;
            show_next_steps(entry, source, &date, terminal)?;
        }
        Command::Browse {
            saved,
            interactive,
            sort,
            paging,
            filters,
        } => {
            if interactive {
                explore(entries, &filters, saved, sort, source, terminal)?;
            } else {
                list_entries(entries, &filters, saved, sort, &paging, source, terminal)?;
            }
        }
        Command::Show { id } => {
            show_entry(entries, find_entry(entries, &id)?, source, terminal)?;
        }
        Command::Related { id, limit } => {
            let entry = find_entry(entries, &id)?;
            let found = browse::related(entries, entry, limit.max(1));
            if found.is_empty() {
                terminal.line(&format!("No entries related to {}.", entry.id))?;
            } else {
                terminal.line(&format!("Related to {}:", entry.id))?;
                let found: Vec<Entry> = found.into_iter().cloned().collect();
                print_lines(terminal, browse::browse_lines(&found))?;
            }
        }
        Command::Categories => {
            print_lines(terminal, browse::category_lines(entries))?;
        }
        Command::Tags => {
            print_lines(terminal, browse::tag_lines(entries))?;
        }
        Command::Search {
            query,
            substring,
            saved,
            sort,
            paging,
            filters,
        } => {
            let query = search::Query::parse(&query.join(" "), substring);
            if query.is_empty() {
                return Err(anyhow!("search query must not be empty"));
            }
            let index = search::SearchIndex::new(entries);
            let found: Vec<Entry> = entries
                .iter()
                .enumerate()
                .filter(|(position, _)| index.matches(*position, &query))
                .map(|(_, entry)| entry.clone())
                .collect();
            let found = filter::apply(&found, &filters)?;
            print_entries(found, saved, sort, &paging, source, terminal)?;
        }
        Command::Save { id } => {
            find_entry(entries, &id)?;
            let store = saved::Store::new(saved::Store::default_path()?);
            if store.add(source, &id)? {
                terminal.line(&format!("Saved {id}."))?;
                if let Err(error) = history::append(history::EventKind::Save, &id, source, None) {
                    terminal.line(&format!("History was not updated: {error}"))?;
                }
            } else {
                terminal.line(&format!("Already saved {id}."))?;
            }
        }
        // `dicho saved` is the old spelling of `dicho browse --saved`.
        Command::Saved => list_entries(
            entries,
            &Filters::default(),
            true,
            Sort::Id,
            &Paging::default(),
            source,
            terminal,
        )?,
        Command::History { .. }
        | Command::Unsave { .. }
        | Command::Lesson { .. }
        | Command::Review { .. }
        | Command::Next
        | Command::Completions { .. }
        | Command::Doctor
        | Command::Tui
        | Command::Analyze { .. }
        | Command::Accent { .. }
        | Command::Vocab { .. }
        | Command::Config => {
            unreachable!("command is handled separately by the dispatcher")
        }
    }
    Ok(())
}

pub(super) fn unsave(id: &str, source: Option<&Path>, terminal: &mut io::Terminal) -> Result<()> {
    let store = saved::Store::new(saved::Store::default_path()?);
    if store.remove(source, id)? {
        terminal.line(&format!("Removed {id}."))?;
        if let Err(error) = history::append(history::EventKind::Unsave, id, source, None) {
            terminal.line(&format!("History was not updated: {error}"))?;
        }
    } else {
        terminal.line(&format!("No saved entry with id '{id}'."))?;
    }
    Ok(())
}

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

/// Full entry detail with its personal vocabulary and saved state.
fn show_entry(
    entries: &[Entry],
    entry: &Entry,
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<()> {
    display::print_detail(terminal, entry)?;
    let store = vocab::VocabStore::new(vocab::VocabStore::default_path()?);
    let linked: Vec<vocab::VocabItem> = store
        .load()?
        .into_iter()
        .filter(|item| item.linked_to(&entry.id))
        .collect();
    if !linked.is_empty() {
        terminal.blank()?;
        terminal.line("Personal vocabulary:")?;
        let mut sorted: Vec<&vocab::VocabItem> = linked.iter().collect();
        sorted.sort_by_key(|item| vocab::sort_key(item));
        print_lines(terminal, sorted.into_iter().map(vocab::line))?;
    }
    let saved = saved::Store::new(saved::Store::default_path()?).load_for(source)?;
    if saved.contains(&entry.id) {
        terminal.line("  Saved: yes")?;
    } else {
        terminal.line("  Saved: no")?;
        terminal.line(&format!("  Next: 'dicho save {}'.", entry.id))?;
    }
    let related = browse::related(entries, entry, 3);
    if !related.is_empty() {
        let ids: Vec<&str> = related.iter().map(|entry| entry.id.as_str()).collect();
        terminal.line(&format!("  Related: {}", ids.join(", ")))?;
    }
    Ok(())
}

/// Order listed entries.
fn sort_entries(found: &mut [Entry], sort: Sort) {
    match sort {
        Sort::Id => found.sort_by(|left, right| left.id.cmp(&right.id)),
        Sort::Difficulty => found.sort_by(|left, right| {
            left.difficulty
                .unwrap_or(f32::MAX)
                .total_cmp(&right.difficulty.unwrap_or(f32::MAX))
                .then(left.id.cmp(&right.id))
        }),
        Sort::Length => found.sort_by(|left, right| {
            left.es
                .chars()
                .count()
                .cmp(&right.es.chars().count())
                .then(left.id.cmp(&right.id))
        }),
    }
}

/// Keep only saved entries. Reports and returns nothing when none are saved.
fn restrict_saved(
    found: Vec<Entry>,
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<Option<Vec<Entry>>> {
    let ids = saved::Store::new(saved::Store::default_path()?).load_for(source)?;
    if ids.is_empty() {
        terminal.line("No saved entries.")?;
        return Ok(None);
    }
    Ok(Some(
        found
            .into_iter()
            .filter(|entry| ids.contains(&entry.id))
            .collect(),
    ))
}

/// Build the list shown by the interactive explorer.
fn explore_list(
    entries: &[Entry],
    filters: &Filters,
    only_saved: bool,
    query: Option<&search::Query>,
    sort: Sort,
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<Option<Vec<Entry>>> {
    let mut found = filter::apply(entries, filters)?;
    if only_saved {
        let Some(restricted) = restrict_saved(found, source, terminal)? else {
            return Ok(None);
        };
        found = restricted;
    }
    if let Some(query) = query {
        let index = search::SearchIndex::new(entries);
        found.retain(|entry| {
            entries
                .iter()
                .position(|other| other.id == entry.id)
                .is_some_and(|position| index.matches(position, query))
        });
    }
    sort_entries(&mut found, sort);
    Ok(Some(found))
}

/// Read entries one page at a time, replacing the screen in a terminal.
fn explore(
    entries: &[Entry],
    filters: &Filters,
    only_saved: bool,
    sort: Sort,
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<()> {
    const PAGE: usize = 10;
    let mut only_saved = only_saved;
    let mut query: Option<search::Query> = None;
    let Some(mut found) = explore_list(entries, filters, only_saved, None, sort, source, terminal)?
    else {
        return Ok(());
    };
    if found.is_empty() {
        return terminal.line("No entries match. Try fewer filters or 'dicho browse'.");
    }

    let paged = terminal.can_redraw();
    if paged {
        terminal.begin_page();
    }
    let mut start = 0;
    let result = loop {
        if found.is_empty() {
            terminal.line("No entries match.")?;
            terminal.blank()?;
        } else {
            let end = (start + PAGE).min(found.len());
            terminal.heading(&format!("Browse {}-{} of {}", start + 1, end, found.len()))?;
            terminal.blank()?;
            for (offset, entry) in found[start..end].iter().enumerate() {
                terminal.line(&format!(
                    "  {:>2}. {}  {}",
                    start + offset + 1,
                    entry.id,
                    entry.es
                ))?;
            }
            terminal.blank()?;
        }
        let Some(answer) = terminal.prompt("Number to read, n/p page, s saved, /text, q quit:")?
        else {
            break Ok(());
        };
        terminal.blank()?;
        let mut refresh = false;
        match answer.as_str() {
            "" | "n" | "p" if found.is_empty() => {}
            "n" if start + PAGE < found.len() => start += PAGE,
            "p" if start > 0 => start -= PAGE,
            "s" => {
                only_saved = !only_saved;
                refresh = true;
            }
            other if other.starts_with('/') => {
                let text = other[1..].trim();
                query = (!text.is_empty()).then(|| search::Query::parse(text, false));
                refresh = true;
            }
            other => match other.parse::<usize>() {
                Ok(number) if (1..=found.len()).contains(&number) => {
                    display::print_entry(terminal, &found[number - 1], "Spanish entry")?;
                    terminal.blank()?;
                    terminal.prompt("Press Enter to return:")?;
                }
                _ => terminal.line("Enter a listed number, n, p, s, /text or q.")?,
            },
        }
        if refresh
            && let Some(rebuilt) = explore_list(
                entries,
                filters,
                only_saved,
                query.as_ref(),
                sort,
                source,
                terminal,
            )?
        {
            found = rebuilt;
            start = 0;
        }
    };
    let ended = if paged { terminal.end_page() } else { Ok(()) };
    result.and(ended)
}

/// List entries, optionally only saved ones, after applying content filters.
fn list_entries(
    entries: &[Entry],
    filters: &Filters,
    only_saved: bool,
    sort: Sort,
    paging: &Paging,
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<()> {
    let found = filter::apply(entries, filters)?;
    print_entries(found, only_saved, sort, paging, source, terminal)
}

/// Apply the saved filter, then print one page of results.
fn print_entries(
    mut found: Vec<Entry>,
    only_saved: bool,
    sort: Sort,
    paging: &Paging,
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<()> {
    sort_entries(&mut found, sort);
    if only_saved {
        let Some(restricted) = restrict_saved(found, source, terminal)? else {
            return Ok(());
        };
        found = restricted;
    }
    let total = found.len();
    if total == 0 {
        return terminal.line("No entries match. Try fewer filters or 'dicho browse'.");
    }
    let shown: Vec<Entry> = found
        .into_iter()
        .skip(paging.offset)
        .take(paging.limit.unwrap_or(usize::MAX))
        .collect();
    if shown.is_empty() {
        return terminal.line(&format!(
            "No entries at offset {} ({total} available).",
            paging.offset
        ));
    }
    print_lines(terminal, browse::browse_lines(&shown))?;
    if paging.limit.is_some() || paging.offset > 0 {
        terminal.line(&format!(
            "Showing {}-{} of {total} entries.",
            paging.offset + 1,
            paging.offset + shown.len()
        ))?;
    }
    Ok(())
}
