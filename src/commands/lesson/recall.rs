//! Translate from memory.

use super::*;

pub(super) fn recall(
    entry: &Entry,
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let direction = resolve_direction(direction, date, entry);
    let (shown, prompt, reference) = match direction {
        Direction::EsEn => (
            entry.es.as_str(),
            "Write the English translation (q to quit, ? for a hint):",
            entry.en.as_str(),
        ),
        Direction::EnEs => (
            entry.en.as_str(),
            "Write the Spanish entry (q to quit, ? for a hint):",
            entry.es.as_str(),
        ),
        Direction::Mixed => unreachable!("direction is resolved"),
    };

    let Some((answer, assisted)) =
        presentation::hinted_answer(terminal, prompt, reference, |terminal| {
            begin_activity(terminal, presentation::activity_label(LessonMode::Recall))?;
            terminal.paragraph(&format!("  {shown}"))?;
            draft_notice(terminal, entry)?;
            terminal.blank()
        })?
    else {
        return Ok(None);
    };
    let outcome = answer_feedback(terminal, &answer, reference)?;
    reveal(terminal, reference)?;
    Ok(Some(if assisted && outcome == Outcome::Correct {
        Outcome::Assisted
    } else {
        outcome
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_direction_is_stable_and_concrete_directions_pass_through() {
        let entries = content::load().expect("embedded content");
        let entry = &entries[0];
        assert_eq!(
            resolve_direction(Direction::EsEn, "2026-12-11", entry),
            Direction::EsEn
        );
        assert_eq!(
            resolve_direction(Direction::EnEs, "2026-12-11", entry),
            Direction::EnEs
        );
        let mixed = resolve_direction(Direction::Mixed, "2026-12-11", entry);
        assert_ne!(mixed, Direction::Mixed);
        assert_eq!(
            mixed,
            resolve_direction(Direction::Mixed, "2026-12-11", entry)
        );
    }

    #[test]
    fn recall_in_spanish_to_english_direction_reveals_the_english_reference() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "Hola mundo.".to_owned();
        entry.en = "Hello world.".to_owned();
        let (mut terminal, output) = Terminal::scripted(&["hello WORLD"]);
        assert_eq!(
            recall(&entry, "2026-12-11", Direction::EsEn, &mut terminal).unwrap(),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("Write the English translation"));
        assert!(output.contains("Reference: Hello world."));
        assert!(!output.contains("Write the Spanish entry"));
    }

    #[test]
    fn recall_reprompts_on_blank_and_matches_case_and_spacing() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "¡Buenos días!".to_owned();
        let (mut terminal, output) = Terminal::scripted(&["  ", "buenos DIAS"]);
        assert!(
            recall(&entry, "2026-12-11", Direction::EnEs, &mut terminal)
                .expect("recall lesson")
                .is_some()
        );
        let output = output.text();
        let (prompt, reference) = output.split_once("Reference: ").expect("reference reveal");
        assert_eq!(prompt.matches("Write the Spanish entry").count(), 2);
        assert!(prompt.contains("Your answer matches the reference."));
        assert!(prompt.contains("Watch the accents: ¡Buenos días!"));
        assert!(
            !prompt
                .split("Watch the accents")
                .next()
                .expect("before the note")
                .contains(&entry.es)
        );
        assert_eq!(reference.trim_end(), entry.es);
    }

    #[test]
    fn recall_hint_is_marked_in_the_outcome() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "Hola mundo.".to_owned();
        entry.en = "Hello world.".to_owned();
        let (mut terminal, output) = Terminal::scripted(&["?", "hola mundo"]);
        assert_eq!(
            recall(&entry, "2026-12-11", Direction::EnEs, &mut terminal).unwrap(),
            Some(Outcome::Assisted)
        );
        let output = output.text();
        assert!(output.contains("Hint:"));
        assert!(output.contains("Reference: Hola mundo."));
    }
}
