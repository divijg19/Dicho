//! Fill the missing word from its sentence.

use super::read::read;
use super::recall::recall;
use super::*;

pub(super) fn cloze(
    entry: &Entry,
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let Some(featured) = entry
        .vocabulary
        .first()
        .filter(|item| !item.term.trim().is_empty() && !item.meaning.trim().is_empty())
    else {
        terminal.line("This entry has no usable featured vocabulary. Starting a read activity.")?;
        terminal.blank()?;
        return Ok(read(entry, terminal)?.then_some(Outcome::Done));
    };
    let Some(blanked) = blank_term(&entry.es, &featured.term) else {
        terminal
            .line("The featured term does not appear in this entry. Starting a recall activity.")?;
        terminal.blank()?;
        return recall(entry, date, direction, terminal);
    };
    let direction = resolve_direction(direction, date, entry);
    let (prompt, secret) = match direction {
        Direction::EsEn => (
            "What does the missing word mean in English? (q to quit, ? for a hint):",
            featured.meaning.as_str(),
        ),
        Direction::EnEs => (
            "Fill in the missing Spanish word (q to quit, ? for a hint):",
            featured.term.as_str(),
        ),
        Direction::Mixed => unreachable!("direction is resolved"),
    };

    let Some((answer, assisted)) =
        presentation::hinted_answer(terminal, prompt, secret, |terminal| {
            begin_activity(terminal, presentation::activity_label(LessonMode::Cloze))?;
            terminal.paragraph(&format!("  {blanked}"))?;
            if direction == Direction::EnEs {
                terminal.paragraph(&format!("  {}", entry.en))?;
            }
            draft_notice(terminal, entry)?;
            terminal.blank()
        })?
    else {
        return Ok(None);
    };
    let outcome = if direction == Direction::EsEn {
        vocabulary::gloss_feedback(terminal, &answer, featured)?
    } else {
        let outcome = answer_feedback(terminal, &answer, secret)?;
        reveal(terminal, secret)?;
        outcome
    };
    Ok(Some(if assisted && outcome == Outcome::Correct {
        Outcome::Assisted
    } else {
        outcome
    }))
}

/// Replace the first occurrence of `term` in `text`, ignoring case and accents.
fn blank_term(text: &str, term: &str) -> Option<String> {
    let wanted: Vec<String> = word_spans(term).map(|(_, word)| answer_key(word)).collect();
    if wanted.is_empty() {
        return None;
    }
    let spans: Vec<((usize, usize), String)> = word_spans(text)
        .map(|(span, word)| (span, answer_key(word)))
        .collect();
    let start = spans.windows(wanted.len()).position(|window| {
        window
            .iter()
            .map(|(_, word)| word.as_str())
            .eq(wanted.iter().map(String::as_str))
    })?;
    let begin = spans[start].0.0;
    let end = spans[start + wanted.len() - 1].0.1;
    Some(format!("{}____{}", &text[..begin], &text[end..]))
}

/// Word byte spans in order.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloze_blanks_the_featured_term_and_accepts_folded_answers() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "El día es largo.".to_owned();
        entry.en = "The day is long.".to_owned();
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "día".to_owned(),
            meaning: "day".to_owned(),
            ..Default::default()
        }];
        let (mut terminal, output) = Terminal::scripted(&["?", "dia"]);
        assert_eq!(
            cloze(&entry, "2026-12-11", Direction::EnEs, &mut terminal).expect("cloze lesson"),
            Some(Outcome::Assisted)
        );
        let output = output.text();
        assert!(output.contains("El ____ es largo."));
        assert!(output.contains("Hint: Starts with 'd' and has 3 letters."));
        assert!(output.contains("Reference: día"));
        assert!(!output.contains("El día es largo."));
    }

    #[test]
    fn blank_term_matches_whole_words_ignoring_case_and_accents() {
        assert_eq!(
            blank_term("La Casa está aquí.", "casa").as_deref(),
            Some("La ____ está aquí.")
        );
        assert_eq!(
            blank_term("El día es largo.", "DIA").as_deref(),
            Some("El ____ es largo.")
        );
        assert_eq!(blank_term("Nada que ver.", "casa"), None);
    }

    #[test]
    fn cloze_in_spanish_to_english_direction_hides_the_translation() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "El día es largo.".to_owned();
        entry.en = "The day is long.".to_owned();
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "día".to_owned(),
            meaning: "day".to_owned(),
            ..Default::default()
        }];
        let (mut terminal, output) = Terminal::scripted(&["DAY"]);
        assert_eq!(
            cloze(&entry, "2026-12-11", Direction::EsEn, &mut terminal).unwrap(),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("What does the missing word mean in English?"));
        assert!(output.contains("Reference: day"));
        assert!(!output.contains("The day is long."));
    }
}
