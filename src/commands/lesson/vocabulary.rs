use super::*;

pub(super) fn vocabulary(entry: &Entry, terminal: &mut Terminal) -> Result<Option<Outcome>> {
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

    begin_activity(terminal, "Daily Spanish vocabulary")?;
    terminal.line(&format!("  {}", entry.es))?;
    terminal.line(&format!("  Featured term: {}", featured.term))?;
    draft_notice(terminal, entry)?;
    terminal.blank()?;

    let mut hints = 0;
    let answer = loop {
        let Some(answer) =
            terminal.prompt("What does the term mean in English? (q to quit, ? for a hint):")?
        else {
            return Ok(None);
        };
        terminal.blank()?;
        if answer == "?" {
            hints += 1;
            terminal.line(&format!("Hint: {}", hint(&featured.meaning, hints)))?;
            continue;
        }
        if !answer.is_empty() {
            break answer;
        }
    };
    let outcome = gloss_feedback(terminal, &answer, &featured.meaning)?;
    reveal(terminal, &featured.meaning)?;
    Ok(Some(if hints > 0 && outcome == Outcome::Correct {
        Outcome::Assisted
    } else {
        outcome
    }))
}

/// Compare a gloss answer, accepting an exact match or whole words from the
/// reference before falling back to the usual spelling coaching.
fn gloss_feedback(terminal: &mut Terminal, answer: &str, gloss: &str) -> Result<Outcome> {
    if search::same_words(answer, gloss) {
        terminal.line("Your answer matches the reference.")?;
        return Ok(Outcome::Correct);
    }
    if search::contains_words(gloss, answer) {
        terminal.line("Your answer matches part of the reference.")?;
        return Ok(Outcome::Correct);
    }
    answer_feedback(terminal, answer, gloss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulary_hint_is_marked_in_the_outcome() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "phrase".to_owned(),
            meaning: "short group of words".to_owned(),
        }];
        let (mut terminal, output) = Terminal::scripted(&["?", "short group of words"]);
        assert_eq!(
            vocabulary(&entry, &mut terminal).expect("vocabulary lesson"),
            Some(Outcome::Assisted)
        );
        assert!(output.text().contains("Hint:"));
    }

    #[test]
    fn vocabulary_accepts_part_of_the_reference_gloss() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "phrase".to_owned(),
            meaning: "short group of words".to_owned(),
        }];
        let (mut terminal, output) = Terminal::scripted(&["group of words"]);
        assert_eq!(
            vocabulary(&entry, &mut terminal).expect("vocabulary lesson"),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("Your answer matches part of the reference."));
        assert!(output.contains("Reference: short group of words"));
    }

    #[test]
    fn vocabulary_without_a_featured_term_falls_back_to_read() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary.clear();
        let (mut terminal, output) = Terminal::scripted(&[""]);
        assert_eq!(
            vocabulary(&entry, &mut terminal).expect("read fallback"),
            Some(Outcome::Done)
        );
        let output = output.text();
        assert!(output.contains("no usable featured vocabulary"));
        assert!(output.contains("Press Enter to finish"));
        assert!(output.contains(&entry.en));
    }
}
