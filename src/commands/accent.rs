//! Practise restoring written accents in context.

use anyhow::Result;

use crate::content::Entry;
use crate::io::Terminal;
use crate::spanish;

/// Practise restoring the written accent of a word in context.
pub(super) fn run(
    entries: &[Entry],
    entry_id: Option<&str>,
    limit: usize,
    terminal: &mut Terminal,
) -> Result<()> {
    let date = crate::daily::today()?;
    let pool: Vec<&Entry> = if let Some(id) = entry_id {
        vec![super::find_entry(entries, id)?]
    } else {
        let start = crate::id::index(crate::id::fnv1a(&date), entries.len());
        entries
            .iter()
            .cycle()
            .skip(start)
            .take(entries.len())
            .collect()
    };
    let (mut done, mut correct, mut assisted) = (0, 0, 0);
    for entry in pool {
        if done >= limit.max(1) {
            break;
        }
        let Some((start, end)) = accented_span(&entry.es) else {
            continue;
        };
        let original = &entry.es[start..end];
        let stripped = strip_accents(original);
        if stripped == original {
            continue;
        }
        let shown = format!("{}{}{}", &entry.es[..start], stripped, &entry.es[end..]);
        terminal.paragraph(&format!("  {shown}"))?;
        terminal.blank()?;
        match ask(original, &stripped, terminal)? {
            Attempt::Quit => break,
            Attempt::Skip => {}
            Attempt::Correct => {
                done += 1;
                correct += 1;
            }
            Attempt::Assisted => {
                done += 1;
                assisted += 1;
            }
            Attempt::Incorrect => done += 1,
        }
        terminal.blank()?;
    }
    terminal.line(&format!(
        "Accent practice complete. {correct}/{done} correct."
    ))?;
    if assisted > 0 {
        terminal.line(&format!("Hints used: {assisted}."))?;
    }
    Ok(())
}

/// How one accent attempt ended.
enum Attempt {
    Quit,
    Skip,
    Correct,
    Assisted,
    Incorrect,
}

/// Ask for one word to be restored.
fn ask(original: &str, stripped: &str, terminal: &mut Terminal) -> Result<Attempt> {
    let word = spanish::analyze(original);
    let mut hints = 0;
    loop {
        let prompt =
            format!("Write \"{stripped}\" with its accents (Enter to skip, ? for a hint):");
        let Some(answer) = terminal.prompt(&prompt)? else {
            return Ok(Attempt::Quit);
        };
        terminal.blank()?;
        if answer.is_empty() {
            return Ok(Attempt::Skip);
        }
        if answer == "?" {
            hints += 1;
            terminal.line(&hint(word.as_ref(), hints))?;
            continue;
        }
        let matched = same_text(&answer, original);
        if matched {
            terminal.line("Correct.")?;
        } else {
            terminal.line("Not quite.")?;
        }
        terminal.line(&format!(
            "Reference: {original} · {}",
            word.as_ref().map_or("", |word| word.rule.as_str())
        ))?;
        return Ok(match (matched, hints) {
            (true, 0) => Attempt::Correct,
            (true, _) => Attempt::Assisted,
            (false, _) => Attempt::Incorrect,
        });
    }
}

/// A hint that reveals a little more each time.
fn hint(word: Option<&spanish::Word>, level: usize) -> String {
    let Some(word) = word else {
        return "No hint available.".to_owned();
    };
    match level {
        1 => format!("It has {} syllable(s).", word.syllables.len()),
        2 => format!("Stress: {}.", word.stress.name()),
        _ => {
            let stressed = word
                .syllables
                .iter()
                .position(|syllable| syllable.chars().any(accented))
                .map_or(1, |index| index + 1);
            format!(
                "The accent is on syllable {stressed} of {}.",
                word.syllables.len()
            )
        }
    }
}

fn accented(c: char) -> bool {
    matches!(c, 'á' | 'é' | 'í' | 'ó' | 'ú' | 'Á' | 'É' | 'Í' | 'Ó' | 'Ú')
}

/// Byte span of the first word that carries a stress accent.
fn accented_span(text: &str) -> Option<(usize, usize)> {
    let mut start = None;
    for (index, character) in text.char_indices() {
        if character.is_alphabetic() {
            start.get_or_insert(index);
        } else if let Some(begin) = start.take()
            && text[begin..index].chars().any(accented)
        {
            return Some((begin, index));
        }
    }
    let begin = start?;
    text[begin..]
        .chars()
        .any(accented)
        .then_some((begin, text.len()))
}

/// Drop stress accents while keeping ñ, ü and the surrounding text.
fn strip_accents(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'u',
            'Á' => 'A',
            'É' => 'E',
            'Í' => 'I',
            'Ó' => 'O',
            'Ú' => 'U',
            other => other,
        })
        .collect()
}

/// Compare ignoring case and Unicode composition, but not accents.
fn same_text(left: &str, right: &str) -> bool {
    use unicode_normalization::UnicodeNormalization;
    left.nfc()
        .flat_map(char::to_lowercase)
        .eq(right.nfc().flat_map(char::to_lowercase))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_first_accented_word() {
        let text = "Más vale tarde que nunca.";
        let (start, end) = accented_span(text).expect("accented word");
        assert_eq!(&text[start..end], "Más");
        assert_eq!(strip_accents("Más"), "Mas");
        assert_eq!(accented_span("hola que tal"), None);
        assert_eq!(strip_accents("pingüino"), "pingüino");
        assert!(same_text("MÁS", "más"));
        assert!(!same_text("mas", "más"));
        assert_eq!(accented_span("Árbol alto"), Some((0, "Árbol".len())));
        assert_eq!(strip_accents("ÁRBOL"), "ARBOL");
    }
}
