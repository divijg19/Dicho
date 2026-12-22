//! Letter-by-letter word guessing.

use super::*;
use unicode_normalization::UnicodeNormalization;

const GUESS_LIMIT: u32 = 6;

#[allow(clippy::too_many_lines)]
pub(super) fn guess(entry: &Entry, terminal: &mut Terminal) -> Result<Option<Outcome>> {
    let Some(featured) = entry
        .vocabulary
        .first()
        .filter(|item| !item.term.trim().is_empty() && !item.meaning.trim().is_empty())
    else {
        return Ok(read_fallback(
            entry,
            terminal,
            "This entry has no usable featured vocabulary. Starting a read activity.",
        )?
        .then_some(Outcome::Done));
    };
    let word = featured.term.as_str();
    let letters: Vec<char> = word.nfc().collect();
    if !letters.iter().any(|letter| letter.is_alphabetic()) {
        return Ok(read_fallback(
            entry,
            terminal,
            "This term has no letters to guess. Starting a read activity.",
        )?
        .then_some(Outcome::Done));
    }

    let mut revealed = vec![false; letters.len()];
    let mut guessed = Vec::new();
    let mut mistakes = 0;

    let mut first = true;
    loop {
        if first || terminal.can_redraw() {
            begin_activity(terminal, presentation::activity_label(LessonMode::Guess))?;
            terminal.line(&format!("  Clue: {}", featured.meaning))?;
            terminal.blank()?;
            first = false;
        }
        let display: Vec<String> = letters
            .iter()
            .enumerate()
            .map(|(index, letter)| {
                if !letter.is_alphabetic() || revealed[index] {
                    letter.to_string()
                } else {
                    "_".to_owned()
                }
            })
            .collect();
        terminal.line(&format!(
            "  {}   mistakes {mistakes}/{GUESS_LIMIT}",
            display.join(" ")
        ))?;

        if complete(&letters, &revealed) {
            terminal.line(&format!("You guessed it: {word}"))?;
            return Ok(Some(if mistakes == 0 {
                Outcome::Correct
            } else {
                Outcome::Recovered
            }));
        }
        if mistakes >= GUESS_LIMIT {
            terminal.line("Out of attempts.")?;
            reveal(terminal, word)?;
            return Ok(Some(Outcome::Incorrect));
        }

        if !guessed.is_empty() {
            terminal.line(&format!("  Guessed: {}", guessed.join(", ")))?;
        }
        let Some(answer) =
            terminal.prompt("Guess a letter or the word (q to quit, /q for the letter q):")?
        else {
            return Ok(None);
        };
        terminal.blank()?;
        if answer.is_empty() {
            continue;
        }
        let answer = if answer.eq_ignore_ascii_case("/q") {
            "q"
        } else {
            &answer
        };
        if !answer.chars().any(char::is_alphabetic)
            || !answer.chars().all(|c| {
                c.is_alphabetic()
                    || c.is_whitespace()
                    || matches!(c, '-' | '\'' | '’')
                    || ('\u{0300}'..='\u{036f}').contains(&c)
            })
        {
            terminal.line("Enter a letter or a word.")?;
            continue;
        }
        let key = answer_key(answer)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if guessed.contains(&key) {
            terminal.line("Already guessed.")?;
            continue;
        }
        guessed.push(key.clone());
        if key.chars().count() > 1 {
            if same_answer(answer, word) {
                revealed.fill(true);
                continue;
            }
            mistakes += 1;
            terminal.line("Not the word.")?;
            continue;
        }

        let mut hit = false;
        for (index, letter) in letters.iter().enumerate() {
            if answer_key(&letter.to_string()) == key {
                revealed[index] = true;
                hit = true;
            }
        }
        if hit {
            terminal.line("Good guess.")?;
        } else {
            mistakes += 1;
            terminal.line("Not in the word.")?;
        }
    }
}

fn complete(letters: &[char], revealed: &[bool]) -> bool {
    letters
        .iter()
        .zip(revealed)
        .all(|(letter, revealed)| !letter.is_alphabetic() || *revealed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guess_reveals_letters_and_accepts_accent_free_guesses() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "día".to_owned(),
            meaning: "day".to_owned(),
            ..Default::default()
        }];
        let (mut terminal, output) = Terminal::scripted(&["d", "i", "a"]);
        assert_eq!(
            guess(&entry, &mut terminal).expect("guess lesson"),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("Clue: day"));
        assert!(output.contains("_ _ _   mistakes 0/6"));
        assert!(output.contains("You guessed it: día"));
        assert!(!output.contains("Reference:"));
    }

    #[test]
    fn repeated_words_and_invalid_guesses_do_not_cost_attempts() {
        let mut entry = content::load().unwrap().remove(0);
        entry.vocabulary[0].term = "que".into();
        let (mut terminal, output) =
            Terminal::scripted(&["123", "??", "otro", "OTRO", "/q", "u", "e"]);
        guess(&entry, &mut terminal).unwrap();
        let text = output.text();
        assert!(text.contains("Already guessed."));
        assert!(text.contains("q u e   mistakes 1/6"));
        assert!(text.contains("You guessed it: que"));
    }

    #[test]
    fn guess_reveals_the_reference_after_too_many_mistakes() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "casa".to_owned(),
            meaning: "house".to_owned(),
            ..Default::default()
        }];
        let (mut terminal, output) = Terminal::scripted(&["b", "d", "e", "f", "g", "h"]);
        assert_eq!(
            guess(&entry, &mut terminal).expect("guess lesson"),
            Some(Outcome::Incorrect)
        );
        let output = output.text();
        assert!(output.contains("Out of attempts."));
        assert!(output.contains("Reference: casa"));
    }
}
