use std::{collections::HashSet, path::Path};

use anyhow::{Result, bail};

use crate::cli::Direction;
#[cfg(test)]
use crate::content;
use crate::content::{Entry, TranslationStatus};
use crate::display::draft_notice;
use crate::io::Terminal;
use crate::lesson_state::{Lesson, LessonMode, LessonStore, LessonTheme, Outcome, session_plan};
use crate::{daily, display, history, id, search, storage};

use super::entries;

/// How a lesson invocation should behave.
pub(super) struct Options {
    /// Bare `dicho` invocation without an explicit command.
    pub is_bare: bool,
    pub mode: Option<LessonMode>,
    pub restart: bool,
    pub practice: bool,
    /// Mode from configuration for new lessons.
    pub default_mode: Option<LessonMode>,
    /// Prompt language for recall and cloze.
    pub direction: Direction,
    /// Whether an entry or deck was requested explicitly.
    pub explicit_pool: bool,
    /// Activity mix for a mixed session.
    pub theme: Option<LessonTheme>,
}

mod choice;
mod cloze;
mod guess;
mod matching;
mod order;
mod read;
mod recall;
mod vocabulary;

pub(super) fn run(
    source: Option<&Path>,
    entries: &[Entry],
    pool: &[Entry],
    terminal: &mut Terminal,
    options: Options,
) -> Result<()> {
    // Interactive sessions replace the screen on each prompt; piped output
    // keeps appending exactly as before.
    let paged = terminal.can_redraw();
    if paged {
        terminal.begin_page();
    }
    let result = run_session(source, entries, pool, terminal, options);
    let ended = if paged { terminal.end_page() } else { Ok(()) };
    // Keep the session's own error if both failed.
    result.and(ended)
}

fn run_session(
    source: Option<&Path>,
    entries: &[Entry],
    pool: &[Entry],
    terminal: &mut Terminal,
    options: Options,
) -> Result<()> {
    let Options {
        is_bare,
        mode: requested_mode,
        restart,
        practice,
        default_mode,
        direction,
        explicit_pool,
        theme,
    } = options;
    let date = daily::today()?;
    terminal.reset_draft_notice();
    if practice {
        let entry = daily::daily(pool, &date);
        let plan = plan_for(
            requested_mode.or(default_mode),
            &date,
            source,
            entry,
            theme.unwrap_or_default(),
        )?;
        if run_practice(&plan, entry, entries, pool, &date, direction, terminal)? == plan.len() {
            terminal.line("Practice complete.")?;
        } else {
            terminal.line("Practice ended.")?;
        }
        return Ok(());
    }

    let store = LessonStore::new(&storage::Store::data_dir()?, date.clone(), source)?;
    if explicit_pool
        && !restart
        && let Some(saved) = store.status()?
        && !saved.completed
        && !pool.iter().any(|entry| entry.id == saved.entry_id)
    {
        bail!(
            "Today's lesson is already in progress with entry {}. Run 'dicho lesson --restart' to start over.",
            saved.entry_id
        );
    }
    let (mut lesson, entry) = if restart {
        store.restart(pool, requested_mode, default_mode, theme)?
    } else {
        store.start(entries, pool, requested_mode, default_mode, theme)?
    };
    if lesson.completed {
        return if is_bare {
            entries::encounter(entries, source, terminal, true)
        } else {
            terminal.line(
                "Today's lesson is already complete. Run 'dicho lesson --restart' to start again.",
            )
        };
    }

    let plan = lesson.plan();
    while lesson.position() < plan.len() {
        let index = lesson.position();
        let outcome = run_activity(
            plan[index],
            index,
            plan.len(),
            entry,
            entries,
            pool,
            &date,
            direction,
            terminal,
        )?;
        match outcome {
            Some(outcome) => {
                lesson = store.record(&lesson, outcome)?;
                terminal.blank()?;
            }
            None => return incomplete(&lesson, &plan, terminal),
        }
    }

    let mut replayed = Vec::new();
    let missed = lesson.missed();
    if !lesson.replayed() && !missed.is_empty() {
        terminal.heading("Repaso")?;
        terminal.blank()?;
        for (index, activity) in missed.iter().enumerate() {
            let review = repaso(*activity);
            terminal.line(&format!("Review {}/{}", index + 1, missed.len()))?;
            terminal.blank()?;
            match play(review, entry, entries, pool, &date, direction, terminal)? {
                Some(outcome) => replayed.push(outcome),
                None => return incomplete(&lesson, &plan, terminal),
            }
            terminal.blank()?;
        }
        lesson = store.mark_replayed(&lesson)?;
    }

    store.complete(&lesson)?;
    history::append(history::EventKind::Lesson, &lesson.entry_id)?;
    terminal.line(&summary(&lesson, &plan, &replayed))?;
    Ok(())
}

/// Run one activity with its progress in the heading.
#[allow(clippy::too_many_arguments)]
fn run_activity(
    activity: LessonMode,
    index: usize,
    total: usize,
    entry: &Entry,
    entries: &[Entry],
    pool: &[Entry],
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    terminal.set_progress(Some((index, total)));
    let outcome = play(activity, entry, entries, pool, date, direction, terminal);
    terminal.set_progress(None);
    outcome
}

/// A different activity for reviewing a missed one.
fn repaso(activity: LessonMode) -> LessonMode {
    match activity {
        LessonMode::Recall => LessonMode::Cloze,
        LessonMode::Cloze => LessonMode::Recall,
        LessonMode::Choice => LessonMode::Vocabulary,
        LessonMode::Vocabulary => LessonMode::Choice,
        LessonMode::Matching => LessonMode::Choice,
        LessonMode::Order => LessonMode::Recall,
        LessonMode::Guess => LessonMode::Cloze,
        LessonMode::Read | LessonMode::Mixed => LessonMode::Recall,
    }
}

fn plan_for(
    mode: Option<LessonMode>,
    date: &str,
    source: Option<&Path>,
    entry: &Entry,
    theme: LessonTheme,
) -> Result<Vec<LessonMode>> {
    Ok(match mode {
        Some(LessonMode::Mixed) | None => session_plan(date, source, entry, theme)?,
        Some(mode) => vec![mode],
    })
}

fn run_practice(
    plan: &[LessonMode],
    entry: &Entry,
    entries: &[Entry],
    pool: &[Entry],
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<usize> {
    for (index, activity) in plan.iter().enumerate() {
        if run_activity(
            *activity,
            index,
            plan.len(),
            entry,
            entries,
            pool,
            date,
            direction,
            terminal,
        )?
        .is_none()
        {
            return Ok(index);
        }
        terminal.blank()?;
    }
    Ok(plan.len())
}

fn begin_activity(terminal: &mut Terminal, heading: &str) -> Result<()> {
    terminal.heading(heading)?;
    terminal.blank()
}

fn reveal(terminal: &mut Terminal, reference: &str) -> Result<()> {
    terminal.line(&format!("Reference: {reference}"))
}

/// Report whether an answer matches, with extra notes for accents and near misses.
fn answer_feedback(terminal: &mut Terminal, answer: &str, reference: &str) -> Result<Outcome> {
    if search::same_words(answer, reference) {
        terminal.line("Your answer matches the reference.")?;
        if accent_hint(answer, reference) {
            terminal.line(&format!("Watch the accents: {reference}"))?;
        }
        Ok(Outcome::Correct)
    } else {
        if is_close(answer, reference) {
            terminal.line("Close. Check the spelling and accents against the reference.")?;
        } else {
            terminal
                .line("Your answer differs from the reference. Other wording may also be valid.")?;
        }
        Ok(Outcome::Incorrect)
    }
}

/// Whether matching text differs only by accents or diacritics.
fn accent_hint(answer: &str, reference: &str) -> bool {
    if !search::same_words(answer, reference) {
        return false;
    }
    let plain = |text: &str| {
        word_spans(text)
            .map(|(_, word)| word.to_lowercase())
            .collect::<Vec<_>>()
    };
    plain(answer) != plain(reference)
}

/// Whether a wrong answer is a small edit away from the reference.
fn is_close(answer: &str, reference: &str) -> bool {
    let clean = |text: &str| {
        search::fold(text)
            .chars()
            .filter(|character| character.is_alphanumeric() || character.is_whitespace())
            .collect::<Vec<_>>()
    };
    let left = clean(answer);
    let right = clean(reference);
    let distance = edit_distance(&left, &right);
    distance > 0 && distance <= 2 && distance * 3 <= left.len().max(right.len())
}

fn edit_distance(left: &[char], right: &[char]) -> usize {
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
fn read_fallback(entry: &Entry, terminal: &mut Terminal, reason: &str) -> Result<bool> {
    terminal.line(reason)?;
    terminal.blank()?;
    read::read(entry, terminal)
}

fn incomplete(lesson: &Lesson, plan: &[LessonMode], terminal: &mut Terminal) -> Result<()> {
    if lesson.position() == plan.len() && !lesson.missed().is_empty() && !lesson.replayed() {
        return terminal
            .line("Lesson left incomplete during Repaso. Run 'dicho lesson' to continue.");
    }
    terminal.line(&format!(
        "Lesson left incomplete. {}/{} activities finished. Run 'dicho lesson' to resume.",
        lesson.position(),
        plan.len()
    ))
}

fn summary(lesson: &Lesson, plan: &[LessonMode], replayed: &[Outcome]) -> String {
    let count = |wanted: Outcome| {
        lesson
            .outcomes()
            .iter()
            .filter(|outcome| **outcome == wanted)
            .count()
    };
    let mut text = format!(
        "Lesson complete. {}/{} activities finished.",
        plan.len(),
        plan.len()
    );
    if replayed.is_empty() {
        let correct = count(Outcome::Correct);
        if correct > 0 {
            text.push_str(&format!(" {correct} answered correctly."));
        }
    } else {
        let correct = replayed
            .iter()
            .filter(|outcome| **outcome == Outcome::Correct)
            .count();
        let noun = if replayed.len() == 1 {
            "missed activity was"
        } else {
            "missed activities were"
        };
        text.push_str(&format!(" {} {noun} replayed", replayed.len()));
        if correct == replayed.len() {
            text.push_str(", all correctly.");
        } else if correct > 0 {
            text.push_str(&format!(", {correct} correctly."));
        } else {
            text.push('.');
        }
    }
    let assisted = count(Outcome::Assisted);
    if assisted > 0 {
        text.push_str(&format!(" {assisted} answered with hints."));
    }
    text
}

fn play(
    mode: LessonMode,
    entry: &Entry,
    entries: &[Entry],
    pool: &[Entry],
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    match mode {
        LessonMode::Read => Ok(read::read(entry, terminal)?.then_some(Outcome::Done)),
        LessonMode::Recall => recall::recall(entry, date, direction, terminal),
        LessonMode::Vocabulary => vocabulary::vocabulary(entry, terminal),
        LessonMode::Choice => choice::choice(entry, entries, date, terminal),
        LessonMode::Cloze => cloze::cloze(entry, date, direction, terminal),
        LessonMode::Matching => matching::matching(entry, pool, date, terminal),
        LessonMode::Order => order::order(entry, date, terminal),
        LessonMode::Guess => guess::guess(entry, terminal),
        LessonMode::Mixed => unreachable!("mixed lessons run a plan of activities"),
    }
}

pub(super) fn status(source: Option<&Path>, terminal: &mut Terminal) -> Result<()> {
    let store = LessonStore::new(&storage::Store::data_dir()?, daily::today()?, source)?;
    let streak = store.streak()?;
    let source = source.map_or("embedded".to_owned(), |path| path.display().to_string());
    terminal.line(&format!("Content source: {source}"))?;
    match store.status()? {
        None => terminal.line("Today's lesson: not started.")?,
        Some(lesson) if lesson.completed => {
            terminal.line(&format!(
                "Today's lesson: complete in {}.",
                lesson_label(&lesson)
            ))?;
            terminal.line(&activity_sequence(&lesson))?;
        }
        Some(lesson) => {
            terminal.line(&format!(
                "Today's lesson: in progress, {}/{} activities finished ({}). Run 'dicho lesson' to resume or 'dicho lesson --restart' to start over.",
                lesson.position(),
                lesson.plan().len(),
                lesson_label(&lesson)
            ))?;
            terminal.line(&activity_sequence(&lesson))?;
        }
    }
    let noun = if streak == 1 { "day" } else { "days" };
    terminal.line(&format!("Streak: {streak} {noun}."))
}

fn lesson_label(lesson: &Lesson) -> String {
    if lesson.mode == LessonMode::Mixed {
        format!("{} theme", lesson.theme().name())
    } else {
        format!("{} mode", lesson.mode.name())
    }
}

fn activity_sequence(lesson: &Lesson) -> String {
    let position = lesson.position();
    let items: Vec<String> = lesson
        .plan()
        .iter()
        .enumerate()
        .map(|(index, activity)| {
            let state = if index < position {
                lesson
                    .outcomes()
                    .get(index)
                    .map(|outcome| outcome.name())
                    .unwrap_or("done")
            } else if index == position {
                "next"
            } else {
                "pending"
            };
            format!("{}: {} ({state})", index + 1, activity.name())
        })
        .collect();
    format!("  {}", items.join(", "))
}

fn nonblank_answer(terminal: &mut Terminal, prompt: &str) -> Result<Option<String>> {
    while let Some(answer) = terminal.prompt(prompt)? {
        terminal.blank()?;
        if !answer.is_empty() {
            return Ok(Some(answer));
        }
    }
    Ok(None)
}

fn resolve_direction(direction: Direction, date: &str, entry: &Entry) -> Direction {
    match direction {
        Direction::Mixed => {
            if id::fnv1a(&format!("{date}:{}", entry.id)).is_multiple_of(2) {
                Direction::EnEs
            } else {
                Direction::EsEn
            }
        }
        concrete => concrete,
    }
}

fn shuffled_order(len: usize, seed: &str) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    order.sort_by_key(|index| id::fnv1a(&format!("{seed}:{index}")));
    if len > 1
        && order
            .iter()
            .enumerate()
            .all(|(index, value)| index == *value)
    {
        order.rotate_left(1);
    }
    order
}

pub(super) fn word_spans(text: &str) -> impl Iterator<Item = ((usize, usize), &str)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, character) in text.char_indices() {
        if character.is_alphanumeric() {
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

fn hint(term: &str, level: usize) -> String {
    let characters: Vec<char> = term.chars().collect();
    match level {
        1 => format!(
            "Starts with '{}' and has {} letters.",
            characters[0],
            characters
                .iter()
                .filter(|character| character.is_alphabetic())
                .count()
        ),
        2 => {
            let pattern: String = characters
                .iter()
                .enumerate()
                .map(|(index, character)| {
                    if index == 0 || index + 1 == characters.len() {
                        *character
                    } else if character.is_whitespace() {
                        ' '
                    } else {
                        '_'
                    }
                })
                .collect();
            format!("Pattern: {pattern}")
        }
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
    fn repaso_uses_a_different_activity() {
        assert_eq!(repaso(LessonMode::Recall), LessonMode::Cloze);
        assert_eq!(repaso(LessonMode::Cloze), LessonMode::Recall);
        assert_eq!(repaso(LessonMode::Choice), LessonMode::Vocabulary);
        assert_ne!(repaso(LessonMode::Guess), LessonMode::Guess);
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
        assert_eq!(hint("a", 3), "It begins with 'a'.");
        assert_eq!(hint("ab", 3), "It begins with 'a'.");
    }
}
