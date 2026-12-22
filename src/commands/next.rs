use std::fmt::Write as _;

use anyhow::Result;

use crate::io::Terminal;
use crate::lesson_state::LessonStore;
use crate::review::ReviewStore;
use crate::{daily, saved, storage, vocab};

/// The facts a recommendation is based on.
#[derive(Debug, Default)]
struct State {
    /// Today's lesson as (finished activities, plan length, completed).
    lesson: Option<(usize, usize, bool)>,
    due: usize,
    next: Option<String>,
    vocabulary: usize,
    saved: usize,
}

/// Suggest one thing to do and why.
fn recommend(state: &State) -> (&'static str, String) {
    let count = |number: usize, noun: &str| {
        if number == 1 {
            format!("1 {noun}")
        } else {
            format!("{number} {noun}s")
        }
    };
    match state.lesson {
        None => ("dicho lesson", "Today's lesson has not started.".to_owned()),
        Some((position, plan, false)) => (
            "dicho lesson",
            format!("Today's lesson is in progress ({position}/{plan})."),
        ),
        Some(_) if state.due > 0 => (
            "dicho review",
            format!("{} due.", count(state.due, "review")),
        ),
        Some(_) if state.vocabulary > 0 => (
            "dicho vocab practice",
            format!("{} to practise.", count(state.vocabulary, "personal term")),
        ),
        Some(_) if state.saved > 0 => (
            "dicho review --from saved",
            format!("{} to review.", count(state.saved, "saved entry")),
        ),
        Some(_) => {
            let mut reason = "Nothing is due; meet a new entry.".to_owned();
            if let Some(next) = &state.next {
                let _ = write!(reason, " Next review: {next}.");
            }
            ("dicho random", reason)
        }
    }
}

pub(super) fn run(source: Option<&std::path::Path>, terminal: &mut Terminal) -> Result<()> {
    let date = daily::today()?;
    let data_dir = storage::data_dir()?;
    let lesson = LessonStore::new(&data_dir, date.clone(), source)?.status()?;
    let (_, due, next) = ReviewStore::new(&data_dir, source)?.summary(&date)?;
    let state = State {
        lesson: lesson
            .as_ref()
            .map(|lesson| (lesson.position(), lesson.plan().len(), lesson.completed)),
        due,
        next,
        vocabulary: vocab::VocabStore::new(vocab::VocabStore::default_path()?)
            .load()?
            .len(),
        saved: saved::Store::new(saved::Store::default_path()?)
            .load()?
            .len(),
    };
    let (command, reason) = recommend(&state);
    terminal.line(&format!("Next: '{command}'"))?;
    terminal.line(&format!("  {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(lesson: Option<(usize, usize, bool)>) -> State {
        State {
            lesson,
            ..State::default()
        }
    }

    #[test]
    fn the_lesson_comes_first() {
        assert_eq!(recommend(&state(None)).0, "dicho lesson");
        assert_eq!(recommend(&state(Some((1, 3, false)))).0, "dicho lesson");
        assert!(recommend(&state(Some((1, 3, false)))).1.contains("(1/3)"));
    }

    #[test]
    fn then_reviews_then_personal_material() {
        let complete = Some((3, 3, true));
        let mut current = state(complete);
        current.due = 2;
        assert_eq!(recommend(&current).0, "dicho review");
        assert!(recommend(&current).1.contains("2 reviews due"));

        let mut current = state(complete);
        current.next = Some("2026-12-24".to_owned());
        current.vocabulary = 1;
        assert_eq!(recommend(&current).0, "dicho vocab practice");
        assert!(
            recommend(&current)
                .1
                .contains("1 personal term to practise")
        );

        let mut current = state(complete);
        current.saved = 4;
        assert_eq!(recommend(&current).0, "dicho review --from saved");

        let mut current = state(complete);
        current.next = Some("2026-12-24".to_owned());
        assert_eq!(recommend(&current).0, "dicho random");
        assert!(recommend(&current).1.contains("Next review: 2026-12-24"));
    }
}
