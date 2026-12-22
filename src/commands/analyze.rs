//! Word and entry analysis output.

use anyhow::Result;

use crate::content::Entry;
use crate::io::Terminal;
use crate::search;

/// Analyse Spanish text, or the Spanish of a curated entry.
pub(super) fn run(entries: &[Entry], text: &str, terminal: &mut Terminal) -> Result<()> {
    let entry = entries.iter().find(|entry| entry.id == text.trim());
    let text = entry.map_or(text, |entry| entry.es.as_str());
    terminal.paragraph(&format!("  {text}"))?;
    terminal.blank()?;
    let (mut words, mut syllables) = (0, 0);
    for token in text.split_whitespace() {
        let Some(word) = crate::spanish::analyze(token) else {
            continue;
        };
        words += 1;
        syllables += word.syllables.len();
        let count = match word.syllables.len() {
            1 => "1 syllable".to_owned(),
            count => format!("{count} syllables"),
        };
        terminal.line(&format!(
            "  {:<14} {:<20} {:<13} {:<11} {}",
            word.text,
            word.marked,
            count,
            word.stress.name(),
            word.rule
        ))?;
    }
    terminal.blank()?;
    // One decimal of the mean, rounded, without floating point casts.
    let tenths = (syllables * 10 + words / 2).checked_div(words).unwrap_or(0);
    let word_noun = if words == 1 { "word" } else { "words" };
    let syllable_noun = if syllables == 1 {
        "syllable"
    } else {
        "syllables"
    };
    terminal.line(&format!(
        "{words} {word_noun}, {syllables} {syllable_noun}, {}.{} per word.",
        tenths / 10,
        tenths % 10
    ))?;
    if let Some(entry) = entry {
        terminal.blank()?;
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for class in entry
            .vocabulary
            .iter()
            .filter_map(|item| item.part_of_speech)
        {
            match counts.iter_mut().find(|(name, _)| *name == class.name()) {
                Some((_, count)) => *count += 1,
                None => counts.push((class.name(), 1)),
            }
        }
        counts.sort_unstable();
        let detail: Vec<String> = counts
            .iter()
            .map(|(name, count)| format!("{count} {name}"))
            .collect();
        term_line(terminal, entry.vocabulary.len(), &detail.join(", "))?;
        for item in &entry.vocabulary {
            let status = if appears(&entry.es, &item.term) {
                "in text"
            } else {
                "not in text"
            };
            let mut analysis = crate::spanish::analyze(&item.term)
                .map_or_default(|word| format!("{} · {}", word.marked, word.stress.name()));
            let grammar = item.grammar();
            if !grammar.is_empty() {
                analysis.push_str(" · ");
                analysis.push_str(&grammar.join(" · "));
            }
            terminal.paragraph(&format!("  {:<12} {:<11} {analysis}", item.term, status))?;
        }
    }
    Ok(())
}

/// Print the vocabulary count with its grammatical breakdown.
fn term_line(terminal: &mut Terminal, total: usize, detail: &str) -> anyhow::Result<()> {
    if detail.is_empty() {
        terminal.line(&format!("Vocabulary: {total}"))?;
    } else {
        terminal.line(&format!("Vocabulary: {total} ({detail})"))?;
    }
    Ok(())
}

/// Whether the term appears as whole words, ignoring case and accents.
fn appears(text: &str, term: &str) -> bool {
    let words = |value: &str| -> Vec<String> {
        search::fold(value)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let text = words(text);
    let term = words(term);
    !term.is_empty() && text.windows(term.len()).any(|window| window == term)
}
