use super::*;

pub(super) fn run_session(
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
            requested_mode
                .or(theme.map(|_| LessonMode::Mixed))
                .or(default_mode),
            &date,
            source,
            entry,
            theme.unwrap_or_default(),
        )?;
        let direction = direction.unwrap_or_default();
        let finished = run_practice(&plan, entry, entries, pool, &date, direction, terminal)?;
        if finished == plan.len() {
            terminal.line("Practice complete.")?;
        } else {
            terminal.line(&format!(
                "Practice ended after {finished}/{} activities. Run 'dicho lesson --practice' to try again.",
                plan.len()
            ))?;
        }
        return Ok(());
    }

    let store = LessonStore::new(&storage::data_dir()?, date.clone(), source)?;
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
    let requested_direction = direction;
    let (mut lesson, entry) = if restart {
        store.restart(
            pool,
            requested_mode,
            default_mode,
            theme,
            requested_direction.unwrap_or_default(),
        )?
    } else {
        store.start(
            entries,
            pool,
            requested_mode,
            default_mode,
            theme,
            requested_direction.unwrap_or_default(),
        )?
    };
    // A resume keeps the prompt language and entry pool it started with.
    let direction = requested_direction.unwrap_or(lesson.direction());
    let restored: Vec<Entry> = lesson
        .pool_ids()
        .iter()
        .filter_map(|id| entries.iter().find(|entry| entry.id == *id))
        .cloned()
        .collect();
    let pool = if restored.is_empty() { pool } else { &restored };
    if lesson.completed {
        return if is_bare {
            entries::encounter(entries, source, terminal, true)
        } else {
            terminal.line(
                "Today's lesson is already complete. Run 'dicho lesson --restart' to start again or 'dicho lesson --practice' to keep practising.",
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

    let missed = lesson.missed();
    if !lesson.replayed() && !missed.is_empty() {
        if lesson.replay_outcomes().is_empty() {
            terminal.heading("Repaso")?;
            terminal.blank()?;
        }
        let finished = lesson.replay_outcomes().len();
        for (index, activity) in missed.iter().enumerate().skip(finished) {
            let review = repaso(*activity);
            terminal.line(&format!("Review {}/{}", index + 1, missed.len()))?;
            terminal.blank()?;
            match play(review, entry, entries, pool, &date, direction, terminal)? {
                Some(outcome) => lesson = store.record_replay(&lesson, outcome)?,
                None => return incomplete(&lesson, &plan, terminal),
            }
            terminal.blank()?;
        }
        lesson = store.mark_replayed(&lesson)?;
    }
    let replayed = lesson.replay_outcomes();

    if store.complete(&lesson)?
        && let Err(error) = history::append(history::EventKind::Lesson, &lesson.entry_id, source)
    {
        terminal.line(&format!("History was not updated: {error}"))?;
    }
    for line in summary(entry, &lesson, &plan, replayed) {
        terminal.line(&line)?;
    }
    Ok(())
}

/// Run one activity with its progress in the heading.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_activity(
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
pub(super) fn repaso(activity: LessonMode) -> LessonMode {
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

pub(super) fn plan_for(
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

pub(super) fn run_practice(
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

pub(super) fn incomplete(
    lesson: &Lesson,
    plan: &[LessonMode],
    terminal: &mut Terminal,
) -> Result<()> {
    if lesson.position() == plan.len() && !lesson.missed().is_empty() && !lesson.replayed() {
        return terminal.line(&format!(
            "Lesson left incomplete during Repaso. {}/{} reviews finished. Run 'dicho lesson' to continue.",
            lesson.replay_outcomes().len(),
            lesson.missed().len()
        ));
    }
    terminal.line(&format!(
        "Lesson left incomplete. {}/{} activities finished. Run 'dicho lesson' to resume.",
        lesson.position(),
        plan.len()
    ))
}

pub(super) fn summary(
    entry: &Entry,
    lesson: &Lesson,
    plan: &[LessonMode],
    replayed: &[Outcome],
) -> Vec<String> {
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
    let recovered = count(Outcome::Recovered);
    if recovered > 0 {
        text.push_str(&format!(" {recovered} solved after retries."));
    }
    vec![
        text,
        format!("  Entry: {}  {}", entry.id, entry.es),
        activity_sequence(lesson),
    ]
}

pub(super) fn play(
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
        LessonMode::Matching => matching::matching(entry, entries, pool, date, terminal),
        LessonMode::Order => order::order(entry, date, direction, terminal),
        LessonMode::Guess => guess::guess(entry, terminal),
        LessonMode::Mixed => unreachable!("mixed lessons run a plan of activities"),
    }
}

pub(crate) fn status(source: Option<&Path>, terminal: &mut Terminal) -> Result<()> {
    let store = LessonStore::new(&storage::data_dir()?, daily::today()?, source)?;
    let streak = store.streak()?;
    let source = source.map_or("embedded".to_owned(), |path| path.display().to_string());
    terminal.line(&format!("Content source: {source}"))?;
    match store.status()? {
        None => terminal.line("Today's lesson: not started. Run 'dicho lesson' to begin.")?,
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
            if !lesson.replayed() && !lesson.missed().is_empty() {
                terminal.line(&format!(
                    "  Repaso: {}/{} reviews finished.",
                    lesson.replay_outcomes().len(),
                    lesson.missed().len()
                ))?;
            }
        }
    }
    let noun = if streak == 1 { "day" } else { "days" };
    terminal.line(&format!("Streak: {streak} {noun}."))
}

pub(super) fn lesson_label(lesson: &Lesson) -> String {
    if lesson.mode == LessonMode::Mixed {
        format!("{} theme", lesson.theme().name())
    } else {
        format!("{} mode", lesson.mode.name())
    }
}

pub(super) fn activity_sequence(lesson: &Lesson) -> String {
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

pub(super) fn resolve_direction(direction: Direction, date: &str, entry: &Entry) -> Direction {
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

pub(super) fn shuffled_order(len: usize, seed: &str) -> Vec<usize> {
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
}
