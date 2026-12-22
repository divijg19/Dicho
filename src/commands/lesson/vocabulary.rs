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

    hinted_gloss(
        terminal,
        &featured.term,
        &featured.meaning,
        &featured.alternatives,
        featured.note.as_deref(),
        |terminal| {
            begin_activity(
                terminal,
                presentation::activity_label(LessonMode::Vocabulary),
            )?;
            terminal.paragraph(&format!("  {}", entry.es))?;
            terminal.line(&format!("  Featured term: {}", featured.term))?;
            draft_notice(terminal, entry)?;
            terminal.blank()
        },
    )
}

/// Ask for the English meaning of a term, sharing hints and feedback between
/// the lesson activity and personal vocabulary practice.
pub(crate) fn hinted_gloss(
    terminal: &mut Terminal,
    term: &str,
    meaning: &str,
    alternatives: &[String],
    note: Option<&str>,
    show: impl Fn(&mut Terminal) -> Result<()>,
) -> Result<Option<Outcome>> {
    let prompt = "What does the term mean in English? (q to quit, ? for a hint):";
    let Some((answer, assisted)) = presentation::hinted_answer(terminal, prompt, meaning, show)?
    else {
        return Ok(None);
    };
    let item = crate::content::Vocabulary {
        term: term.to_owned(),
        meaning: meaning.to_owned(),
        alternatives: alternatives.to_vec(),
        note: note.map(str::to_owned),
        ..Default::default()
    };
    let outcome = gloss_feedback(terminal, &answer, &item)?;
    Ok(Some(if assisted && outcome == Outcome::Correct {
        Outcome::Assisted
    } else {
        outcome
    }))
}

pub(super) fn gloss_feedback(
    terminal: &mut Terminal,
    answer: &str,
    item: &crate::content::Vocabulary,
) -> Result<Outcome> {
    let outcome = if item
        .alternatives
        .iter()
        .any(|other| same_answer(answer, other))
    {
        terminal.line("Correct. That's another accepted meaning.")?;
        Outcome::Correct
    } else {
        answer_feedback(terminal, answer, &item.meaning)?
    };
    reveal(terminal, &item.meaning)?;
    if let Some(note) = &item.note {
        terminal.line(&format!("Note: {note}"))?;
    }
    Ok(outcome)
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
            ..Default::default()
        }];
        let (mut terminal, output) = Terminal::scripted(&["?", "short group of words"]);
        assert_eq!(
            vocabulary(&entry, &mut terminal).expect("vocabulary lesson"),
            Some(Outcome::Assisted)
        );
        assert!(output.text().contains("Hint:"));
    }

    #[test]
    fn vocabulary_and_cloze_share_explicit_answers() {
        let entries = content::load().unwrap();
        let entry = entries.iter().find(|e| e.id == "refran-001").unwrap();
        for (answer, expected) in [
            ("worth", Outcome::Correct),
            ("IT IS WORTH", Outcome::Correct),
            ("it", Outcome::Incorrect),
            ("from valer", Outcome::Incorrect),
        ] {
            let (mut terminal, output) = Terminal::scripted(&[answer]);
            assert_eq!(vocabulary(entry, &mut terminal).unwrap(), Some(expected));
            assert!(output.text().contains("Note: From valer."));
            let (mut terminal, _) = Terminal::scripted(&[answer]);
            assert_eq!(
                cloze::cloze(entry, "2026-12-01", Direction::EsEn, &mut terminal).unwrap(),
                Some(expected)
            );
        }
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
