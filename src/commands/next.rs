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
    /// Newest activity not answered independently, as (entry, activity).
    weak: Option<(String, String)>,
    vocabulary: usize,
    saved: usize,
}

/// Suggest one thing to do and why.
fn recommend(state: &State) -> (String, String) {
    let count = |number: usize, noun: &str| {
        if number == 1 {
            format!("1 {noun}")
        } else {
            format!("{number} {noun}s")
        }
    };
    match state.lesson {
        None => (
            "dicho lesson".to_owned(),
            "Today's lesson has not started.".to_owned(),
        ),
        Some((position, plan, false)) => (
            "dicho lesson".to_owned(),
            format!("Today's lesson is in progress ({position}/{plan})."),
        ),
        Some(_) if state.due > 0 => (
            "dicho review".to_owned(),
            format!("{} due.", count(state.due, "review")),
        ),
        Some(_) if let Some((entry, activity)) = &state.weak => (
            format!("dicho lesson --practice --entry {entry} --mode {activity}"),
            format!("Practise {entry}: {activity} was not answered independently."),
        ),
        Some(_) if state.vocabulary > 0 => (
            "dicho vocab practice".to_owned(),
            format!("{} to practise.", count(state.vocabulary, "personal term")),
        ),
        Some(_) if state.saved > 0 => (
            "dicho review --from saved".to_owned(),
            format!("{} to review.", count(state.saved, "saved entry")),
        ),
        Some(_) => {
            let mut reason = "Nothing is due; meet a new entry.".to_owned();
            if let Some(next) = &state.next {
                let _ = write!(reason, " Next review: {next}.");
            }
            ("dicho random".to_owned(), reason)
        }
    }
}

pub(super) fn run(source: Option<&std::path::Path>, terminal: &mut Terminal) -> Result<()> {
    let date = daily::today()?;
    let data_dir = storage::data_dir()?;
    let lesson_store = LessonStore::new(&data_dir, date.clone(), source)?;
    let lesson = lesson_store.status()?;
    let (_, due, next) = ReviewStore::new(&data_dir, source)?.summary(&date)?;
    let weak = lesson_store
        .weak(7)?
        .into_iter()
        .next()
        .map(|item| (item.entry_id, item.activity.name().to_owned()));
    let state = State {
        lesson: lesson
            .as_ref()
            .map(|lesson| (lesson.position(), lesson.plan().len(), lesson.completed)),
        due,
        next,
        weak,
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
        current.weak = Some(("refran-008".to_owned(), "recall".to_owned()));
        assert_eq!(
            recommend(&current).0,
            "dicho lesson --practice --entry refran-008 --mode recall"
        );
        assert!(
            recommend(&current)
                .1
                .contains("recall was not answered independently")
        );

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
