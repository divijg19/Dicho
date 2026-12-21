use std::path::Path;

use anyhow::{Result, anyhow, bail};

use crate::cli::VocabCommand;
use crate::content::Entry;
use crate::lesson_state::Outcome;
use crate::{daily, io, search, storage, vocab};

use super::{find_entry, print_lines};

#[allow(clippy::too_many_lines)]
pub fn run(
    command: VocabCommand,
    entries: &[Entry],
    source: Option<&Path>,
    terminal: &mut io::Terminal,
) -> Result<()> {
    let store = vocab::VocabStore::new(vocab::VocabStore::default_path()?);
    // Reads run without the lock; every mutation holds it across load and save.
    let _lock = match &command {
        VocabCommand::List { .. }
        | VocabCommand::Search { .. }
        | VocabCommand::Show { .. }
        | VocabCommand::Practice { .. } => None,
        _ => Some(store.lock()?),
    };
    let mut items = store.load()?;
    let key = storage::source_key(source)?;
    match command {
        VocabCommand::Add {
            term,
            meaning,
            example,
            notes,
            entry_ids,
            from_entry,
            term_filter,
        } => {
            let mut captured = None;
            let (term, meaning, example) = if let Some(entry_id) = from_entry {
                let entry = find_entry(entries, &entry_id)?;
                let featured = match &term_filter {
                    Some(wanted) => entry
                        .vocabulary
                        .iter()
                        .find(|item| search::fold(&item.term) == search::fold(wanted))
                        .ok_or_else(|| {
                            anyhow!(
                                "no featured term '{wanted}'; available: {}",
                                entry
                                    .vocabulary
                                    .iter()
                                    .map(|item| item.term.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            )
                        })?,
                    None => &entry.vocabulary[0],
                };
                captured = Some(entry_id);
                (
                    featured.term.clone(),
                    featured.meaning.clone(),
                    example.or_else(|| Some(entry.es.clone())),
                )
            } else {
                (
                    term.unwrap_or_default(),
                    meaning.unwrap_or_default(),
                    example,
                )
            };
            let term = term.trim().to_owned();
            let meaning = meaning.trim().to_owned();
            if term.is_empty() {
                bail!("term must not be empty");
            }
            if meaning.is_empty() {
                bail!("meaning must not be empty");
            }
            for id in &entry_ids {
                find_entry(entries, id)?;
            }
            let links: Vec<vocab::EntryLink> = entry_ids
                .into_iter()
                .chain(captured)
                .map(|id| vocab::EntryLink {
                    source: key.clone(),
                    id,
                })
                .collect();
            let item = vocab::VocabItem::new(
                term,
                meaning,
                example,
                notes,
                Vec::new(),
                daily::timestamp()?,
            );
            if let Some(position) = items.iter().position(|existing| existing.id == item.id) {
                let mut changed = false;
                for link in links {
                    if !items[position].linked_to(&link.id) {
                        items[position].entry_links.push(link);
                        changed = true;
                    }
                }
                if items[position].example.is_none() && item.example.is_some() {
                    items[position].example.clone_from(&item.example);
                    changed = true;
                }
                if items[position].notes.is_none() && item.notes.is_some() {
                    items[position].notes.clone_from(&item.notes);
                    changed = true;
                }
                if changed {
                    let id = item.id.clone();
                    store.save(&items)?;
                    terminal.line(&format!("Updated {id}."))?;
                } else {
                    terminal.line(&format!("Already have {}.", item.id))?;
                }
            } else {
                let id = item.id.clone();
                let mut item = item;
                item.entry_links = links;
                items.push(item);
                store.save(&items)?;
                terminal.line(&format!("Added {id}."))?;
            }
        }
        VocabCommand::Practice { saved, limit } => {
            let mut chosen: Vec<&vocab::VocabItem> =
                items.iter().filter(|item| !saved || item.saved).collect();
            chosen.sort_by_key(|item| vocab::sort_key(item));
            // Rotate by date so the same terms do not always lead.
            let start = crate::id::index(crate::id::fnv1a(&daily::today()?), chosen.len());
            chosen.rotate_left(start);
            if chosen.is_empty() {
                bail!(
                    "No personal vocabulary. Add one with 'dicho vocab add <term> --meaning <text>'."
                );
            }
            let planned = chosen.len().min(limit.unwrap_or(usize::MAX));
            let (mut done, mut correct) = (0, 0);
            for item in chosen.into_iter().take(planned) {
                let outcome = super::lesson::hinted_gloss(
                    terminal,
                    &item.term,
                    &item.meaning,
                    &[],
                    item.notes.as_deref(),
                    |terminal| {
                        terminal.heading("Vocabulario · Recall the meaning")?;
                        terminal.blank()?;
                        if let Some(example) = &item.example {
                            terminal.line(&format!("  {example}"))?;
                        }
                        terminal.line(&format!("  Featured term: {}", item.term))?;
                        terminal.blank()
                    },
                )?;
                let Some(outcome) = outcome else {
                    break;
                };
                done += 1;
                if matches!(outcome, Outcome::Correct | Outcome::Assisted) {
                    correct += 1;
                }
                terminal.blank()?;
            }
            let closing = if done == planned {
                "Practice complete."
            } else {
                "Practice ended."
            };
            terminal.line(&format!("{closing} {correct}/{done} correct."))?;
        }
        VocabCommand::List {
            search,
            saved,
            entry,
            paging,
        } => list(&items, search, saved, entry, &paging, terminal)?,
        // `vocab search <query>` is shorthand for `vocab list --search <query>`.
        VocabCommand::Search { query } => {
            if query.trim().is_empty() {
                bail!("vocabulary search query must not be empty");
            }
            list(
                &items,
                Some(query),
                false,
                None,
                &crate::cli::Paging::default(),
                terminal,
            )?;
        }
        VocabCommand::Show { id } => {
            let item = items
                .iter()
                .find(|item| item.id == id)
                .ok_or_else(|| anyhow!("no vocabulary item with id '{id}'"))?;
            print_lines(terminal, vocab::detail_lines(item))?;
        }
        VocabCommand::Edit {
            id,
            meaning,
            example,
            notes,
            clear_example,
            clear_notes,
            add_entries,
            remove_entries,
        } => {
            if meaning.is_none()
                && example.is_none()
                && notes.is_none()
                && !clear_example
                && !clear_notes
                && add_entries.is_empty()
                && remove_entries.is_empty()
            {
                bail!("nothing to change; pass at least one option");
            }
            for entry_id in &add_entries {
                find_entry(entries, entry_id)?;
            }
            let position = items
                .iter()
                .position(|item| item.id == id)
                .ok_or_else(|| anyhow!("no vocabulary item with id '{id}'"))?;
            if let Some(value) = meaning {
                let value = value.trim();
                if value.is_empty() {
                    bail!("meaning must not be empty");
                }
                value.clone_into(&mut items[position].meaning);
            }
            if let Some(value) = example {
                items[position].example = Some(value);
            }
            if let Some(value) = notes {
                items[position].notes = Some(value);
            }
            if clear_example {
                items[position].example = None;
            }
            if clear_notes {
                items[position].notes = None;
            }
            for entry_id in add_entries {
                if !items[position].linked_to(&entry_id) {
                    items[position].entry_links.push(vocab::EntryLink {
                        source: key.clone(),
                        id: entry_id,
                    });
                }
            }
            items[position]
                .entry_ids
                .retain(|entry_id| !remove_entries.contains(entry_id));
            items[position]
                .entry_links
                .retain(|link| !remove_entries.contains(&link.id));
            store.save(&items)?;
            terminal.line(&format!("Updated {id}."))?;
        }
        VocabCommand::Clean => {
            let count = |items: &[vocab::VocabItem]| -> usize {
                items.iter().map(|item| item.entry_links.len()).sum()
            };
            let before = count(&items);
            for item in &mut items {
                // Only links from this source can be checked against this collection.
                item.entry_links.retain(|link| {
                    link.source != key || entries.iter().any(|entry| entry.id == link.id)
                });
            }
            let removed = before - count(&items);
            if removed == 0 {
                terminal.line("No stale references.")?;
            } else {
                store.save(&items)?;
                terminal.line(&format!("Cleaned {removed} stale references."))?;
            }
            let legacy: usize = items.iter().map(|item| item.entry_ids.len()).sum();
            if legacy > 0 {
                terminal.line(&format!(
                    "{legacy} unqualified references are kept; remove one with 'dicho vocab edit <id> --remove-entry <entry>'."
                ))?;
            }
        }
        VocabCommand::Remove { id } => {
            let position = items
                .iter()
                .position(|item| item.id == id)
                .ok_or_else(|| anyhow!("no vocabulary item with id '{id}'"))?;
            items.remove(position);
            store.save(&items)?;
            terminal.line(&format!("Removed {id}."))?;
        }
        VocabCommand::Save { id } => {
            let position = items
                .iter()
                .position(|item| item.id == id)
                .ok_or_else(|| anyhow!("no vocabulary item with id '{id}'"))?;
            if items[position].saved {
                terminal.line(&format!("Already saved {id}."))?;
            } else {
                items[position].saved = true;
                store.save(&items)?;
                terminal.line(&format!("Saved {id}."))?;
            }
        }
        VocabCommand::Unsave { id } => {
            let position = items
                .iter()
                .position(|item| item.id == id)
                .ok_or_else(|| anyhow!("no vocabulary item with id '{id}'"))?;
            if items[position].saved {
                items[position].saved = false;
                store.save(&items)?;
                terminal.line(&format!("Unsaved {id}."))?;
            } else {
                terminal.line(&format!("Not saved: {id}."))?;
            }
        }
    }

    Ok(())
}

/// Print vocabulary items filtered by text, saved flag, or linked entry.
fn list(
    items: &[vocab::VocabItem],
    search: Option<String>,
    saved: bool,
    entry: Option<String>,
    paging: &crate::cli::Paging,
    terminal: &mut io::Terminal,
) -> Result<()> {
    let mut shown: Vec<&vocab::VocabItem> = items.iter().collect();
    if let Some(query) = search {
        shown.retain(|item| vocab::matches(item, &query));
    }
    if saved {
        shown.retain(|item| item.saved);
    }
    if let Some(entry) = entry {
        shown.retain(|item| item.linked_to(&entry));
    }
    shown.sort_by_key(|item| vocab::sort_key(item));
    let total = shown.len();
    if total == 0 {
        return terminal.line("No vocabulary items.");
    }
    let shown: Vec<&vocab::VocabItem> = shown
        .into_iter()
        .skip(paging.offset)
        .take(paging.limit.unwrap_or(usize::MAX))
        .collect();
    if shown.is_empty() {
        return terminal.line(&format!(
            "No vocabulary items at offset {} ({total} available).",
            paging.offset
        ));
    }
    print_lines(terminal, shown.iter().copied().map(vocab::line))?;
    if paging.limit.is_some() || paging.offset > 0 {
        terminal.line(&format!(
            "Showing {}-{} of {total} items.",
            paging.offset + 1,
            paging.offset + shown.len()
        ))?;
    }
    Ok(())
}
