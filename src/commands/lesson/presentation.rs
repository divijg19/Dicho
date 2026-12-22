//! Activity labels and shared prompt helpers.

use super::*;

/// Spanish-first name for an activity, with a short English cue.
pub(crate) fn activity_label(mode: LessonMode) -> &'static str {
    match mode {
        LessonMode::Read => "Lectura · Read",
        LessonMode::Recall => "Recuerda · Translate",
        LessonMode::Vocabulary => "Vocabulario · Recall the meaning",
        LessonMode::Choice => "Elige · Choose the translation",
        LessonMode::Cloze => "Completa · Fill the gap",
        LessonMode::Matching => "Empareja · Match the pairs",
        LessonMode::Order => "Ordena · Rebuild the sentence",
        LessonMode::Guess => "Adivina · Guess the word",
        LessonMode::Mixed => "Lección · Lesson",
    }
}

/// Short Spanish name of an activity, for recaps.
pub(super) fn activity_name(mode: LessonMode) -> &'static str {
    activity_label(mode)
        .split(" · ")
        .next()
        .unwrap_or("Lección")
}

pub(super) fn board_notice(terminal: &mut Terminal, entries: &[&Entry]) -> Result<()> {
    if let Some(draft) = entries
        .iter()
        .find(|entry| entry.translation_status == TranslationStatus::Draft)
    {
        draft_notice(terminal, draft)?;
    }
    Ok(())
}

/// Repeat the question only when a new prompt replaces the previous screen.
pub(super) fn hinted_answer(
    terminal: &mut Terminal,
    prompt: &str,
    reference: &str,
    question: impl Fn(&mut Terminal) -> Result<()>,
) -> Result<Option<(String, bool)>> {
    question(terminal)?;
    let mut hints = 0;
    while let Some(answer) = terminal.prompt(prompt)? {
        terminal.blank()?;
        if answer != "?" && !answer.is_empty() {
            return Ok(Some((answer, hints > 0)));
        }
        if terminal.can_redraw() {
            question(terminal)?;
        }
        if answer == "?" {
            hints += 1;
        }
        if hints > 0 && (answer == "?" || terminal.can_redraw()) {
            terminal.line(&format!("Hint: {}", hint(reference, hints)))?;
        }
    }
    Ok(None)
}
