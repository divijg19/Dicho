//! Entry, detail and vocabulary rendering.

use anyhow::Result;

use crate::content::Entry;
use crate::io::Terminal;

pub fn print_detail(terminal: &mut Terminal, entry: &Entry) -> Result<()> {
    terminal.line(&format!("Entry: {}", entry.id))?;
    print_entry_with(terminal, entry, "Spanish entry", false)?;
    if !entry.vocabulary.is_empty() {
        terminal.blank()?;
        terminal.line("Vocabulary:")?;
        print_vocabulary(terminal, entry)?;
    }
    terminal.blank()?;
    if let Some(author) = &entry.author {
        terminal.line(&format!("  Author: {author}"))?;
    }
    terminal.line(&format!("  Source: {}", entry.source))?;
    terminal.line(&format!("  License: {}", entry.license))?;
    if !entry.tags.is_empty() {
        terminal.line(&format!("  Tags: {}", entry.tags.join(", ")))?;
    }
    if let Some(difficulty) = entry.difficulty {
        terminal.line(&format!(
            "  Difficulty: {difficulty:.2}, heuristic estimate"
        ))?;
    }
    Ok(())
}

/// One aligned line per vocabulary record: term, meaning, syllables, grammar.
pub fn print_vocabulary(terminal: &mut Terminal, entry: &Entry) -> Result<()> {
    for item in &entry.vocabulary {
        let mut tail = crate::spanish::analyze(&item.term)
            .map_or_default(|word| format!("{} · {}", word.marked, word.stress.name()));
        let grammar = item.grammar();
        if !grammar.is_empty() {
            tail.push_str(" · ");
            tail.push_str(&grammar.join(" · "));
        }
        terminal.paragraph(&format!("  {:<12} {:<18} {tail}", item.term, item.meaning))?;
    }
    Ok(())
}

/// Entry text with every vocabulary item, for a lesson reading step.
pub fn print_reading(terminal: &mut Terminal, entry: &Entry, heading: &str) -> Result<()> {
    print_entry_with(terminal, entry, heading, false)?;
    if !entry.vocabulary.is_empty() {
        terminal.blank()?;
        terminal.line("Vocabulary:")?;
        print_vocabulary(terminal, entry)?;
    }
    Ok(())
}

/// `1 review`, `2 reviews`.
pub fn plural(number: usize, noun: &str) -> String {
    if number == 1 {
        format!("1 {noun}")
    } else {
        format!("{number} {noun}s")
    }
}

pub fn print_entry(terminal: &mut Terminal, entry: &Entry, heading: &str) -> Result<()> {
    print_entry_with(terminal, entry, heading, true)
}

/// Entry text and metadata. `featured` adds the first vocabulary item, which
/// `show` leaves out because it lists every item instead.
fn print_entry_with(
    terminal: &mut Terminal,
    entry: &Entry,
    heading: &str,
    featured: bool,
) -> Result<()> {
    terminal.heading(heading)?;
    terminal.blank()?;
    terminal.paragraph(&format!("  {}", entry.es))?;
    terminal.paragraph(&format!("  {}", entry.en))?;
    terminal.blank()?;
    terminal.emphasis(&format!("  Category: {}", entry.category.as_str()))?;

    if let Some(featured) = entry.vocabulary.first().filter(|_| featured) {
        terminal.blank()?;
        // One-word terms get their syllable split and stress alongside the gloss.
        let analysis = if featured.term.split_whitespace().count() == 1 {
            crate::spanish::analyze(&featured.term)
                .map_or_default(|word| format!(" · {} · {}", word.marked, word.stress.name()))
        } else {
            String::new()
        };
        terminal.paragraph(&format!(
            "  Featured vocabulary: {} ({}){analysis}",
            featured.term, featured.meaning
        ))?;
        if let Some(note) = &featured.note {
            terminal.line(&format!("  Note: {note}"))?;
        }
        let grammar = featured.grammar();
        if !grammar.is_empty() {
            terminal.line(&format!("  Grammar: {}", grammar.join(" · ")))?;
        }
    }

    if entry.translation_status == crate::content::TranslationStatus::Draft {
        terminal.blank()?;
    }
    draft_notice(terminal, entry)?;
    Ok(())
}

/// Show the draft notice at most once per session.
pub fn draft_notice(terminal: &mut Terminal, entry: &Entry) -> Result<()> {
    if entry.translation_status == crate::content::TranslationStatus::Draft
        && terminal.note_draft_once()
    {
        terminal.dim("  Translation status: draft, awaiting review")?;
    }
    Ok(())
}
