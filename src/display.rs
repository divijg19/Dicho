use anyhow::Result;

use crate::content::Entry;
use crate::io::Terminal;

pub fn print_detail(terminal: &mut Terminal, entry: &Entry) -> Result<()> {
    terminal.line(&format!("Entry: {}", entry.id))?;
    print_entry(terminal, entry, "Spanish entry")?;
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

pub fn print_entry(terminal: &mut Terminal, entry: &Entry, heading: &str) -> Result<()> {
    terminal.heading(heading)?;
    terminal.blank()?;
    terminal.paragraph(&format!("  {}", entry.es))?;
    terminal.paragraph(&format!("  {}", entry.en))?;
    terminal.blank()?;
    terminal.emphasis(&format!("  Category: {}", entry.category.as_str()))?;

    if let Some(featured) = entry.vocabulary.first() {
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
