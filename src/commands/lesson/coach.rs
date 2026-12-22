//! Answer matching, feedback, hints and fallbacks.

use super::*;
use unicode_normalization::UnicodeNormalization;

/// Allow omitted vowel accents, but keep ñ distinct from n.
pub(super) fn answer_key(text: &str) -> String {
    text.nfc()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            _ => c,
        })
        .collect()
}

pub(super) fn same_answer(answer: &str, reference: &str) -> bool {
    let left = answer_key(answer);
    let right = answer_key(reference);
    word_spans(&left)
        .map(|(_, word)| word)
        .eq(word_spans(&right).map(|(_, word)| word))
}

pub(super) fn begin_activity(terminal: &mut Terminal, heading: &str) -> Result<()> {
    terminal.heading(heading)?;
    terminal.blank()
}

pub(super) fn reveal(terminal: &mut Terminal, reference: &str) -> Result<()> {
    terminal.line(&format!("Reference: {reference}"))
}

/// Report whether an answer matches, with extra notes for accents and near misses.
pub(super) fn answer_feedback(
    terminal: &mut Terminal,
    answer: &str,
    reference: &str,
) -> Result<Outcome> {
    if same_answer(answer, reference) {
        terminal.line("Your answer matches the reference.")?;
        if accent_hint(answer, reference) {
            terminal.line(&format!("Watch the accents: {reference}"))?;
        }
        Ok(Outcome::Correct)
    } else {
        if search::same_words(answer, reference)
            && (answer_key(answer).contains('ñ') || answer_key(reference).contains('ñ'))
        {
            terminal.line("Check n and ñ. They are different letters in Spanish.")?;
        } else if is_close(answer, reference) {
            terminal.line("Close. Check the spelling and accents against the reference.")?;
        } else {
            terminal
                .line("Your answer differs from the reference. Other wording may also be valid.")?;
        }
        Ok(Outcome::Incorrect)
    }
}

/// Whether matching text differs only by accents or diacritics.
pub(super) fn accent_hint(answer: &str, reference: &str) -> bool {
    let plain = |text: &str| {
        word_spans(text)
            .map(|(_, word)| word.nfc().collect::<String>().to_lowercase())
            .collect::<Vec<_>>()
    };
    plain(answer) != plain(reference)
}

/// Whether a wrong answer is a small edit away from the reference.
pub(super) fn is_close(answer: &str, reference: &str) -> bool {
    let clean = |text: &str| {
        answer_key(text)
            .chars()
            .filter(|character| character.is_alphanumeric() || character.is_whitespace())
            .collect::<Vec<_>>()
    };
    let left = clean(answer);
    let right = clean(reference);
    let distance = edit_distance(&left, &right);
    distance > 0 && distance <= 2 && distance * 3 <= left.len().max(right.len())
}

pub(super) fn edit_distance(left: &[char], right: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, a) in left.iter().enumerate() {
        let mut current = vec![row + 1];
        for (column, b) in right.iter().enumerate() {
            let substitution = previous[column] + usize::from(a != b);
            current.push(
                substitution
                    .min(previous[column + 1] + 1)
                    .min(current[column] + 1),
            );
        }
        previous = current;
    }
    previous[right.len()]
}

/// Explain why an activity cannot run, then fall back to reading the entry.
pub(super) fn read_fallback(entry: &Entry, terminal: &mut Terminal, reason: &str) -> Result<bool> {
    terminal.line(reason)?;
    terminal.blank()?;
    read::read(entry, terminal)
}

pub(super) fn word_spans(text: &str) -> impl Iterator<Item = ((usize, usize), &str)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, character) in text.char_indices() {
        if character.is_alphanumeric()
            || (start.is_some() && unicode_normalization::char::is_combining_mark(character))
        {
            start.get_or_insert(index);
        } else if let Some(begin) = start.take() {
            spans.push(((begin, index), &text[begin..index]));
        }
    }
    if let Some(begin) = start {
        spans.push(((begin, text.len()), &text[begin..]));
    }
    spans.into_iter()
}

pub(super) fn hint(term: &str, level: usize) -> String {
    let characters: Vec<char> = term.chars().collect();
    let first = characters.iter().position(|c| c.is_alphabetic());
    let last = characters.iter().rposition(|c| c.is_alphabetic());
    let letters = characters.iter().filter(|c| c.is_alphabetic()).count();
    let noun = if letters == 1 { "letter" } else { "letters" };
    match level {
        1 => format!(
            "Starts with '{}' and has {letters} {noun}.",
            first.map_or(characters[0], |index| characters[index])
        ),
        2 => {
            let pattern: String = characters
                .iter()
                .enumerate()
                .map(|(index, character)| {
                    if !character.is_alphabetic() || Some(index) == first || Some(index) == last {
                        *character
                    } else {
                        '_'
                    }
                })
                .collect();
            format!("Pattern: {pattern}")
        }
        _ if characters.len() == 1 => format!("It has {letters} {noun}."),
        _ => {
            let revealed: String = characters
                .iter()
                .take(characters.len().saturating_sub(2).max(1))
                .collect();
            format!("It begins with '{revealed}'.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letter_distinctions_survive_answer_normalisation() {
        for (answer, reference) in [("ano", "año"), ("NINO", "niño"), ("caña", "cana")] {
            let (mut terminal, output) = Terminal::scripted(&[]);
            assert_eq!(
                answer_feedback(&mut terminal, answer, reference).unwrap(),
                Outcome::Incorrect
            );
            assert!(output.text().contains("n and ñ"));
        }
        for (answer, reference) in [
            ("AN\u{303}O", "año"),
            ("mas", "más"),
            ("si", "sí"),
            ("pinguino", "pingüino"),
        ] {
            assert!(same_answer(answer, reference));
        }
        assert!(!accent_hint("di\u{301}a", "día"));
        assert!(search::same_words("ano", "año"));
    }

    #[test]
    fn coaching_notes_accents_and_close_answers() {
        let (mut terminal, output) = Terminal::scripted(&[]);
        assert_eq!(
            answer_feedback(&mut terminal, "buenos dias", "buenos días").unwrap(),
            Outcome::Correct
        );
        assert!(output.text().contains("Watch the accents: buenos días"));

        let (mut terminal, output) = Terminal::scripted(&[]);
        assert_eq!(
            answer_feedback(&mut terminal, "cas", "casa").unwrap(),
            Outcome::Incorrect
        );
        assert!(output.text().contains("Close. Check the spelling"));

        let (mut terminal, output) = Terminal::scripted(&[]);
        assert_eq!(
            answer_feedback(&mut terminal, "hola", "buenas noches").unwrap(),
            Outcome::Incorrect
        );
        assert!(output.text().contains("differs from the reference"));
    }

    #[test]
    fn hints_reveal_progressively() {
        assert_eq!(hint("casa", 1), "Starts with 'c' and has 4 letters.");
        assert_eq!(hint("El día.", 1), "Starts with 'E' and has 5 letters.");
        assert_eq!(hint("casa", 2), "Pattern: c__a");
        assert_eq!(hint("casa", 3), "It begins with 'ca'.");
        assert_eq!(hint("a", 3), "It has 1 letter.");
        assert_eq!(hint("ab", 3), "It begins with 'a'.");
        assert_eq!(hint("¡Hola!", 1), "Starts with 'H' and has 4 letters.");
        assert_eq!(hint("¿Qué?", 2), "Pattern: ¿Q_é?");
        assert_eq!(hint("...", 1), "Starts with '.' and has 0 letters.");
    }
}
