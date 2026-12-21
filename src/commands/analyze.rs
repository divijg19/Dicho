use anyhow::Result;

use crate::content::Entry;
use crate::io::Terminal;

/// Analyse Spanish text, or the Spanish of a curated entry.
pub(super) fn run(entries: &[Entry], text: &str, terminal: &mut Terminal) -> Result<()> {
    let text = entries
        .iter()
        .find(|entry| entry.id == text.trim())
        .map_or(text, |entry| entry.es.as_str());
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
        let stress = if word.accented {
            format!("{}, with a written accent", word.stress.name())
        } else {
            word.stress.name().to_owned()
        };
        terminal.line(&format!(
            "  {:<14} {:<20} {:<13} {stress}",
            word.text, word.marked, count
        ))?;
    }
    terminal.blank()?;
    terminal.line(&format!("{words} words, {syllables} syllables."))
}
