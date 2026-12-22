//! The line-based interactive entry explorer.

use std::path::Path;

use anyhow::Result;

use crate::cli::Sort;
use crate::content::Entry;
use crate::display;
use crate::filter;
use crate::filter::Filters;
use crate::io;
use crate::search;

use super::entries::{restrict_saved, sort_entries};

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
pub(super) fn run(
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
