//! Lesson sessions, review, status and summaries.

use std::fmt::Write as _;

use super::*;

#[allow(clippy::too_many_lines)]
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
        default_theme,
        default_direction,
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
        let mut ctx = Context {
            entry,
            entries,
            pool,
            date: &date,
            direction,
            terminal,
        };
        let finished = run_practice(&plan, &mut ctx)?;
        if finished == plan.len() {
            ctx.terminal.paragraph(&format!(
                "Practice complete. {finished}/{} activities finished.",
                plan.len()
            ))?;
        } else {
            ctx.terminal.paragraph(&format!(
                "Practice ended after {finished}/{} activities. Run 'dicho lesson --practice' to try again.",
                plan.len()
            ))?;
        }
        return Ok(());
    }

    let store = LessonStore::new(&storage::data_dir()?, date.clone(), source)?;
    // Configured preferences fill in for a new lesson only; a saved lesson
    // keeps its own context.
    let resuming = !restart && store.status()?.is_some();
    let (direction, theme) = if resuming {
        (direction, theme)
    } else {
        (direction.or(default_direction), theme.or(default_theme))
    };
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
    let mut ctx = Context {
        entry,
        entries,
        pool,
        date: &date,
        direction,
        terminal,
    };
    while lesson.position() < plan.len() {
        let index = lesson.position();
        let outcome = run_activity(plan[index], index, plan.len(), &mut ctx)?;
        match outcome {
            Some(outcome) => {
                lesson = store.record(&lesson, outcome)?;
                ctx.terminal.blank()?;
            }
            None => return incomplete(&lesson, &plan, ctx.terminal),
        }
    }

    let missed = lesson.missed();
    if !lesson.replayed() && !missed.is_empty() {
        if lesson.replay_outcomes().is_empty() {
            ctx.terminal.heading("Repaso")?;
            ctx.terminal.blank()?;
        }
        let finished = lesson.replay_outcomes().len();
        for (index, activity) in missed.iter().enumerate().skip(finished) {
            let review = repaso(*activity);
            ctx.terminal
                .line(&format!("Review {}/{}", index + 1, missed.len()))?;
            ctx.terminal.blank()?;
            match play(review, &mut ctx)? {
                Some(outcome) => lesson = store.record_replay(&lesson, outcome)?,
                None => return incomplete(&lesson, &plan, ctx.terminal),
            }
            ctx.terminal.blank()?;
        }
        lesson = store.mark_replayed(&lesson)?;
    }
    let replayed = lesson.replay_outcomes();

    if store.complete(&lesson)?
        && let Err(error) =
            history::append(history::EventKind::Lesson, &lesson.entry_id, source, None)
    {
        ctx.terminal
            .line(&format!("History was not updated: {error}"))?;
    }
    let streak = store.streak()?;
    for line in summary(entry, &lesson, &plan, replayed, streak) {
        ctx.terminal.line(&line)?;
    }
    print_review(source, &date, ctx.terminal)?;
    Ok(())
}

/// Shared context for running lesson activities.
pub(super) struct Context<'a> {
    pub entry: &'a Entry,
    pub entries: &'a [Entry],
    pub pool: &'a [Entry],
    pub date: &'a str,
    pub direction: Direction,
    pub terminal: &'a mut Terminal,
}

/// Run one activity with its progress in the heading.
pub(super) fn run_activity(
    activity: LessonMode,
    index: usize,
    total: usize,
    ctx: &mut Context<'_>,
) -> Result<Option<Outcome>> {
    ctx.terminal.set_progress(Some((index, total)));
    let outcome = play(activity, ctx);
    ctx.terminal.set_progress(None);
    outcome
}

/// Revisit material missed in recent lessons, replacing the screen like a lesson.
pub(crate) fn review(
    options: ReviewOptions,
    entries: &[Entry],
    pool: &[Entry],
    source: Option<&Path>,
    terminal: &mut Terminal,
) -> Result<()> {
    let paged = terminal.can_redraw();
    if paged {
        terminal.begin_page();
    }
    let result = review_inner(options, entries, pool, source, terminal);
    let ended = if paged { terminal.end_page() } else { Ok(()) };
    result.and(ended)
}

#[allow(clippy::too_many_lines)]
fn review_inner(
    options: ReviewOptions,
    entries: &[Entry],
    pool: &[Entry],
    source: Option<&Path>,
    terminal: &mut Terminal,
) -> Result<()> {
    let ReviewOptions {
        days,
        limit,
        mode,
        list,
        cards: show_cards,
        forget,
        from,
        direction: configured,
    } = options;
    let date = daily::today()?;
    let data_dir = storage::data_dir()?;
    let store = LessonStore::new(&data_dir, date.clone(), source)?;
    let cards = crate::review::ReviewStore::new(&data_dir, source)?;
    if let Some(entry_id) = forget {
        let removed = cards.forget(&entry_id, mode)?;
        return if removed > 0 {
            terminal.line(&format!("Forgot {removed} card(s) for {entry_id}."))
        } else {
            terminal.line(&format!("No card for {entry_id}."))
        };
    }
    if show_cards {
        let all = cards.cards()?;
        if all.is_empty() {
            return terminal.line("No review cards yet.");
        }
        for (entry_id, activity, card) in all {
            terminal.line(&format!(
                "  {entry_id}  {}  level {}  due {}",
                activity.name(),
                card.level,
                card.due
            ))?;
        }
        return Ok(());
    }
    let weak = store.weak(days)?;
    let saved = cards.cards()?;

    // Scheduled cards that are due come first, then new weak activities.
    let mut queue: Vec<(WeakActivity, Option<crate::review::Card>)> = Vec::new();
    if from.is_some() {
        // A personal deck is reviewed on request, whatever the schedule says.
        // Its order rotates by date so the same entries do not always lead.
        let start = id::index(id::fnv1a(&date), pool.len());
        for entry in pool.iter().cycle().skip(start).take(pool.len()) {
            let activity = mode.unwrap_or_else(|| {
                [
                    LessonMode::Recall,
                    LessonMode::Cloze,
                    LessonMode::Vocabulary,
                ][id::index(id::fnv1a(&format!("{date}:{}", entry.id)), 3)]
            });
            queue.push((
                WeakActivity {
                    entry_id: entry.id.clone(),
                    activity,
                    direction: configured.unwrap_or_default(),
                    date: date.clone(),
                },
                None,
            ));
        }
    }
    let mut due: Vec<(String, LessonMode, crate::review::Card)> = saved
        .iter()
        .filter(|(_, _, card)| card.due.as_str() <= date.as_str())
        .filter(|_| from.is_none())
        .cloned()
        .collect();
    due.sort_by(|left, right| left.2.due.cmp(&right.2.due).then(left.0.cmp(&right.0)));
    for (entry_id, activity, card) in due {
        let direction = card.direction;
        queue.push((
            WeakActivity {
                entry_id,
                activity,
                direction,
                date: date.clone(),
            },
            Some(card),
        ));
    }
    for item in weak.into_iter().filter(|_| from.is_none()) {
        let scheduled = saved.iter().any(|(entry_id, activity, _)| {
            *entry_id == item.entry_id && *activity == item.activity
        });
        if !scheduled {
            queue.push((item, None));
        }
    }
    let queued = queue.len();
    let mut missing: Vec<String> = Vec::new();
    let selected: Vec<(WeakActivity, Option<crate::review::Card>, &Entry)> = queue
        .into_iter()
        .filter(|(item, _)| mode.is_none_or(|mode| item.activity == mode))
        .filter_map(|(item, card)| {
            let entry = entries.iter().find(|entry| entry.id == item.entry_id);
            if entry.is_none() {
                missing.push(item.entry_id.clone());
            }
            entry.map(|entry| (item, card, entry))
        })
        .collect();
    missing.sort();
    missing.dedup();
    for entry_id in &missing {
        terminal.line(&format!(
            "Skipped {entry_id}: not in this collection. Forget it with 'dicho review --forget {entry_id}'."
        ))?;
    }
    if selected.is_empty() {
        if !missing.is_empty() {
            return Ok(());
        }
        if let Some(mode) = mode.filter(|_| queued > 0) {
            return terminal.line(&format!("Nothing to review in {} mode.", mode.name()));
        }
        if !saved.is_empty() {
            let next = saved
                .iter()
                .map(|(_, _, card)| card.due.clone())
                .filter(|due| due.as_str() > date.as_str())
                .min();
            return terminal.line(&match next {
                Some(next) => format!("Nothing due. Next review: {next}."),
                None => "Nothing due.".to_owned(),
            });
        }
        return terminal.line(&format!(
            "Nothing to review from the last {days} days. Finish a lesson first."
        ));
    }
    let available = selected.len();
    let chosen: Vec<_> = selected.into_iter().take(limit.max(1)).collect();
    if list {
        for (item, card, _) in &chosen {
            let state = match card {
                Some(card) => format!("due {}  level {}", card.due, card.level),
                None => format!("new  from {}", item.date),
            };
            terminal.line(&format!(
                "  {}  {}  {state}",
                item.entry_id,
                item.activity.name()
            ))?;
        }
        if chosen.len() < available {
            terminal.line(&format!("{available} activities available."))?;
        }
        return Ok(());
    }
    let total = chosen.len();
    let mut outcomes: Vec<Outcome> = Vec::new();
    let mut recorded: Vec<String> = Vec::new();
    for (index, (item, _, entry)) in chosen.iter().enumerate() {
        let mut ctx = Context {
            entry,
            entries,
            pool,
            date: &item.date,
            direction: item.direction,
            terminal,
        };
        let outcome = run_activity(item.activity, index, total, &mut ctx)?;
        let Some(outcome) = outcome else {
            break;
        };
        outcomes.push(outcome);
        let card = cards.record(
            &item.entry_id,
            item.activity,
            outcome,
            item.direction,
            &date,
        )?;
        ctx.terminal.line(&format!(
            "  Next review: {}  level {}",
            card.due, card.level
        ))?;
        if !recorded.contains(&item.entry_id) {
            recorded.push(item.entry_id.clone());
            let detail = format!("{} {}", item.activity.name(), outcome.name());
            if let Err(error) = history::append(
                history::EventKind::Review,
                &item.entry_id,
                source,
                Some(&detail),
            ) {
                ctx.terminal
                    .line(&format!("History was not updated: {error}"))?;
            }
        }
        ctx.terminal.blank()?;
    }
    terminal.line(&review_summary(&outcomes))?;
    let remaining = available.saturating_sub(outcomes.len());
    if remaining > 0 {
        terminal.line(&format!(
            "{remaining} more to review. Run 'dicho review' to continue."
        ))?;
    }
    Ok(())
}

/// Count review results without calling a recovered answer fully correct.
fn review_summary(outcomes: &[Outcome]) -> String {
    let count = |wanted: Outcome| outcomes.iter().filter(|o| **o == wanted).count();
    let mut text = format!(
        "Review complete. {}/{} correct.",
        count(Outcome::Correct),
        outcomes.len()
    );
    for (count, label) in [
        (count(Outcome::Assisted), "with a hint"),
        (count(Outcome::Recovered), "recovered"),
        (count(Outcome::Incorrect), "needs review"),
    ] {
        if count > 0 {
            let _ = write!(text, " {count} {label}.");
        }
    }
    text
}

/// A different activity for reviewing a missed one.
pub(super) fn repaso(activity: LessonMode) -> LessonMode {
    match activity {
        LessonMode::Recall | LessonMode::Guess => LessonMode::Cloze,
        LessonMode::Choice => LessonMode::Vocabulary,
        LessonMode::Vocabulary | LessonMode::Matching => LessonMode::Choice,
        LessonMode::Cloze | LessonMode::Order | LessonMode::Read | LessonMode::Mixed => {
            LessonMode::Recall
        }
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

pub(super) fn run_practice(plan: &[LessonMode], ctx: &mut Context<'_>) -> Result<usize> {
    for (index, activity) in plan.iter().enumerate() {
        if run_activity(*activity, index, plan.len(), ctx)?.is_none() {
            return Ok(index);
        }
        ctx.terminal.blank()?;
    }
    Ok(plan.len())
}

pub(super) fn incomplete(
    lesson: &Lesson,
    plan: &[LessonMode],
    terminal: &mut Terminal,
) -> Result<()> {
    if lesson.position() == plan.len() && !lesson.missed().is_empty() && !lesson.replayed() {
        return terminal.paragraph(&format!(
            "Lesson left incomplete during Repaso. {}/{} reviews finished. Run 'dicho lesson' to continue.",
            lesson.replay_outcomes().len(),
            lesson.missed().len()
        ));
    }
    terminal.paragraph(&format!(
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
    streak: u32,
) -> Vec<String> {
    let mut lines = vec![
        format!(
            "Lesson complete. {}/{} activities finished.",
            plan.len(),
            plan.len()
        ),
        String::new(),
        format!("  {}", entry.es),
        format!("  {}", entry.en),
        String::new(),
    ];
    let mut replay_index = 0;
    for (index, activity) in plan.iter().enumerate() {
        let outcome = lesson
            .outcomes()
            .get(index)
            .copied()
            .unwrap_or(Outcome::Done);
        let mut state = outcome.name().to_owned();
        if outcome == Outcome::Incorrect {
            if let Some(replay) = replayed.get(replay_index) {
                state.push_str(", reviewed: ");
                state.push_str(replay.name());
            }
            replay_index += 1;
        }
        lines.push(format!(
            "  {:<13} {state}",
            presentation::activity_name(*activity)
        ));
    }
    let noun = if streak == 1 { "day" } else { "days" };
    lines.extend([
        String::new(),
        format!("  Entry: {}", entry.id),
        format!("  Streak: {streak} {noun}"),
        String::new(),
        "Next: 'dicho' for a new encounter or 'dicho lesson --practice' to practise again."
            .to_owned(),
    ]);
    lines
}

pub(super) fn play(mode: LessonMode, ctx: &mut Context<'_>) -> Result<Option<Outcome>> {
    match mode {
        LessonMode::Read => Ok(read::read(ctx.entry, ctx.terminal)?.then_some(Outcome::Done)),
        LessonMode::Recall => recall::recall(ctx.entry, ctx.date, ctx.direction, ctx.terminal),
        LessonMode::Vocabulary => vocabulary::vocabulary(ctx.entry, ctx.terminal),
        LessonMode::Choice => choice::choice(ctx.entry, ctx.entries, ctx.date, ctx.terminal),
        LessonMode::Cloze => cloze::cloze(ctx.entry, ctx.date, ctx.direction, ctx.terminal),
        LessonMode::Matching => {
            matching::matching(ctx.entry, ctx.entries, ctx.pool, ctx.date, ctx.terminal)
        }
        LessonMode::Order => order::order(ctx.entry, ctx.date, ctx.direction, ctx.terminal),
        LessonMode::Guess => guess::guess(ctx.entry, ctx.terminal),
        LessonMode::Mixed => unreachable!("mixed lessons run a plan of activities"),
    }
}

/// One line about scheduled reviews, shared by status and lesson recaps.
/// Returns nothing when no cards exist.
pub(super) fn review_line(source: Option<&Path>, date: &str) -> Result<Option<String>> {
    let (cards, due, next) =
        crate::review::ReviewStore::new(&storage::data_dir()?, source)?.summary(date)?;
    if cards == 0 {
        return Ok(None);
    }
    let noun = if cards == 1 { "card" } else { "cards" };
    Ok(Some(match (due, next) {
        (0, Some(next)) => format!("Review: {cards} {noun}, next {next}."),
        (due, _) => format!("Review: {cards} {noun}, {due} due."),
    }))
}

/// Print the review line, or a warning when its state cannot be read.
fn print_review(source: Option<&Path>, date: &str, terminal: &mut Terminal) -> Result<()> {
    match review_line(source, date) {
        Ok(Some(line)) => terminal.line(&format!("  {line}")),
        Ok(None) => Ok(()),
        Err(error) => terminal.line(&format!("  Review unavailable: {error}")),
    }
}

pub(crate) fn status(source: Option<&Path>, terminal: &mut Terminal) -> Result<()> {
    let date = daily::today()?;
    let store = LessonStore::new(&storage::data_dir()?, date.clone(), source)?;
    let streak = store.streak()?;
    let review = match review_line(source, &date) {
        Ok(line) => line,
        Err(error) => Some(format!("Review unavailable: {error}")),
    };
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
            terminal.paragraph(&format!(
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
    if let Some(review) = review {
        terminal.line(&review)?;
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
            let state = match index.cmp(&position) {
                std::cmp::Ordering::Less => lesson
                    .outcomes()
                    .get(index)
                    .copied()
                    .map_or("done", Outcome::name),
                std::cmp::Ordering::Equal => "next",
                std::cmp::Ordering::Greater => "pending",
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
    // Hash once per position instead of once per comparison.
    let mut keyed: Vec<(u64, usize)> = (0..len)
        .map(|index| (id::fnv1a(&format!("{seed}:{index}")), index))
        .collect();
    keyed.sort_unstable();
    let mut order: Vec<usize> = keyed.into_iter().map(|(_, index)| index).collect();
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
    fn review_summary_separates_partial_results() {
        assert_eq!(
            review_summary(&[Outcome::Correct, Outcome::Assisted]),
            "Review complete. 1/2 correct. 1 with a hint."
        );
        assert_eq!(
            review_summary(&[Outcome::Recovered, Outcome::Incorrect]),
            "Review complete. 0/2 correct. 1 recovered. 1 needs review."
        );
    }

    #[test]
    fn repaso_uses_a_different_activity() {
        assert_eq!(repaso(LessonMode::Recall), LessonMode::Cloze);
        assert_eq!(repaso(LessonMode::Cloze), LessonMode::Recall);
        assert_eq!(repaso(LessonMode::Choice), LessonMode::Vocabulary);
        assert_ne!(repaso(LessonMode::Guess), LessonMode::Guess);
    }
}
