use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::cli::Direction;
use crate::content::Entry;
use crate::storage::{load_versioned, lock_state, save_versioned, source_key};

const STATE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum LessonMode {
    #[default]
    Read,
    Recall,
    Vocabulary,
    Choice,
    Cloze,
    Matching,
    Order,
    Guess,
    /// A session that mixes several activities. Not a single activity.
    #[value(skip)]
    Mixed,
}

impl LessonMode {
    /// Parse the stable name used in state files and the CLI.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::value_variants()
            .iter()
            .copied()
            .find(|mode| mode.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Recall => "recall",
            Self::Vocabulary => "vocabulary",
            Self::Choice => "choice",
            Self::Cloze => "cloze",
            Self::Matching => "matching",
            Self::Order => "order",
            Self::Guess => "guess",
            Self::Mixed => "mixed",
        }
    }
}

/// A named activity mix for a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum LessonTheme {
    /// Read, recognise, and produce the daily entry.
    #[default]
    Daily,
    /// Featured vocabulary, matching, and a word game.
    Words,
    /// Cloze, recall, and sentence building.
    Writing,
    /// Read, multiple choice, and sentence building.
    Reading,
}

impl LessonTheme {
    pub fn name(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Words => "words",
            Self::Writing => "writing",
            Self::Reading => "reading",
        }
    }
}

fn conflict_label(lesson: &Lesson) -> String {
    if lesson.mode == LessonMode::Mixed {
        format!("the {} theme", lesson.theme.name())
    } else {
        format!("{} mode", lesson.mode.name())
    }
}

/// Build the activity plan for a mixed session.
///
/// The plan depends only on the date, source, entry, and theme, so restarts
/// are stable.
pub fn session_plan(
    date: &str,
    source: Option<&Path>,
    entry: &Entry,
    theme: LessonTheme,
) -> Result<Vec<LessonMode>> {
    let seed = format!("{date}:{}", source_key(source)?);
    Ok(compose(&seed, entry, theme))
}

fn compose(seed: &str, entry: &Entry, theme: LessonTheme) -> Vec<LessonMode> {
    let seed = format!("{seed}:{}", entry.id);
    match theme {
        LessonTheme::Daily => {
            let recognition = if crate::id::fnv1a(&format!("{seed}:recognition")).is_multiple_of(2)
            {
                LessonMode::Choice
            } else {
                LessonMode::Vocabulary
            };
            let production = if crate::id::fnv1a(&format!("{seed}:production")).is_multiple_of(2) {
                LessonMode::Recall
            } else {
                LessonMode::Cloze
            };
            let mut plan = vec![LessonMode::Read, recognition, production];
            // Harder entries get one more production activity.
            if entry.difficulty.is_some_and(|value| value >= 0.65) {
                plan.push(if production == LessonMode::Recall {
                    LessonMode::Cloze
                } else {
                    LessonMode::Recall
                });
            }
            plan
        }
        LessonTheme::Words => vec![
            LessonMode::Vocabulary,
            LessonMode::Matching,
            LessonMode::Guess,
        ],
        LessonTheme::Writing => vec![LessonMode::Cloze, LessonMode::Recall, LessonMode::Order],
        LessonTheme::Reading => vec![LessonMode::Read, LessonMode::Choice, LessonMode::Order],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Finished an activity that has no right answer.
    Done,
    Correct,
    Incorrect,
    /// Finished correctly after using a hint.
    Assisted,
    /// Finished after a retry or a mistake, without a hint.
    Recovered,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Correct => "correct",
            Self::Incorrect => "needs review",
            Self::Assisted => "with hint",
            Self::Recovered => "recovered",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lesson {
    pub entry_id: String,
    pub mode: LessonMode,
    pub completed: bool,
    #[serde(default)]
    activities: Vec<LessonMode>,
    /// Number of activities finished in the main pass.
    #[serde(default)]
    position: usize,
    /// Outcome for each finished activity, aligned with `position`.
    #[serde(default)]
    outcomes: Vec<Outcome>,
    /// Whether missed activities have been replayed.
    #[serde(default)]
    replayed: bool,
    /// Outcomes of Repaso activities completed so far.
    #[serde(default)]
    replay_outcomes: Vec<Outcome>,
    /// Theme used when this mixed session was composed.
    #[serde(default)]
    theme: LessonTheme,
    /// Prompt language chosen when the lesson started.
    #[serde(default)]
    direction: Direction,
    /// Entries available to the lesson, so a resume keeps the same pool.
    #[serde(default)]
    pool_ids: Vec<String>,
}

impl Lesson {
    /// Activities in this lesson. Older single-activity records have none stored.
    pub fn plan(&self) -> Vec<LessonMode> {
        if !self.activities.is_empty() {
            return self.activities.clone();
        }
        if self.mode == LessonMode::Mixed {
            vec![LessonMode::Read]
        } else {
            vec![self.mode]
        }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn outcomes(&self) -> &[Outcome] {
        &self.outcomes
    }

    pub fn replayed(&self) -> bool {
        self.replayed
    }

    pub fn replay_outcomes(&self) -> &[Outcome] {
        &self.replay_outcomes
    }

    pub fn theme(&self) -> LessonTheme {
        self.theme
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    pub fn pool_ids(&self) -> &[String] {
        &self.pool_ids
    }

    /// Reject records that cannot be resumed safely.
    fn check(&self) -> Result<()> {
        if self.position > self.plan().len() || self.outcomes.len() != self.position {
            bail!("lesson progress does not match its activities");
        }
        if self.replay_outcomes.len() > self.missed().len() {
            bail!("review progress does not match the missed activities");
        }
        Ok(())
    }

    /// Activities that were missed and can be replayed. Recovered or hinted
    /// answers count as finished, not missed.
    pub fn missed(&self) -> Vec<LessonMode> {
        self.plan()
            .into_iter()
            .zip(&self.outcomes)
            .filter(|(_, outcome)| **outcome == Outcome::Incorrect)
            .map(|(activity, _)| activity)
            .collect()
    }
}

/// A finished activity that was not answered independently, for review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeakActivity {
    pub entry_id: String,
    pub activity: LessonMode,
    pub direction: Direction,
    pub date: String,
}

#[derive(Default, Serialize, Deserialize)]
struct LessonState {
    // Date, then source. A lesson finishing after midnight updates its start date.
    days: BTreeMap<String, BTreeMap<String, Lesson>>,
}

pub struct LessonStore {
    path: PathBuf,
    date: String,
    source: String,
}

impl LessonStore {
    pub fn new(data_dir: &Path, date: String, source: Option<&Path>) -> Result<Self> {
        let source = source_key(source)?;
        Ok(Self {
            path: data_dir.join("lessons.json"),
            date,
            source,
        })
    }

    pub fn start<'a>(
        &self,
        entries: &'a [Entry],
        pool: &'a [Entry],
        requested_mode: Option<LessonMode>,
        default_mode: Option<LessonMode>,
        theme: Option<LessonTheme>,
        direction: Direction,
    ) -> Result<(Lesson, &'a Entry)> {
        let _lock = self.lock()?;
        let mut state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let saved = state
            .days
            .get(&self.date)
            .and_then(|lessons| lessons.get(&self.source))
            .cloned();
        if let Some(lesson) = &saved {
            self.check_lesson(lesson)?;
            if !lesson.completed {
                if let Some(requested) = requested_mode
                    && requested != lesson.mode
                {
                    bail!(
                        "Today's lesson is already in {}. Run 'dicho lesson --restart --mode {}' to change it.",
                        conflict_label(lesson),
                        requested.name()
                    );
                }
                if let Some(requested) = theme
                    && (lesson.mode != LessonMode::Mixed || requested != lesson.theme)
                {
                    bail!(
                        "Today's lesson is already in {}. Run 'dicho lesson --restart --theme {}' to change it.",
                        conflict_label(lesson),
                        requested.name()
                    );
                }
            }
            if let Some(entry) = entries.iter().find(|entry| entry.id == lesson.entry_id) {
                return Ok((lesson.clone(), entry));
            }
        }

        let mode = requested_mode
            .or(theme.map(|_| LessonMode::Mixed))
            .or(saved.as_ref().map(|lesson| lesson.mode))
            .or(default_mode);
        let theme = theme
            .or(saved.as_ref().map(|lesson| lesson.theme))
            .unwrap_or_default();
        self.begin(&mut state, pool, mode, theme, direction)
    }

    /// Report today's lesson without creating or changing it.
    pub fn status(&self) -> Result<Option<Lesson>> {
        let state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let lesson = state
            .days
            .get(&self.date)
            .and_then(|lessons| lessons.get(&self.source))
            .cloned();
        if let Some(lesson) = &lesson {
            self.check_lesson(lesson)?;
        }
        Ok(lesson)
    }

    fn check_lesson(&self, lesson: &Lesson) -> Result<()> {
        lesson.check().with_context(|| {
            format!(
                "inconsistent lesson state in {}; run 'dicho lesson --restart'",
                self.path.display()
            )
        })
    }

    /// Discard today's lesson and start a new one.
    pub fn restart<'a>(
        &self,
        pool: &'a [Entry],
        requested_mode: Option<LessonMode>,
        default_mode: Option<LessonMode>,
        theme: Option<LessonTheme>,
        direction: Direction,
    ) -> Result<(Lesson, &'a Entry)> {
        let _lock = self.lock()?;
        let mut state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let saved_theme = state
            .days
            .get(&self.date)
            .and_then(|lessons| lessons.get(&self.source))
            .map(|lesson| lesson.theme);
        if let Some(lessons) = state.days.get_mut(&self.date) {
            lessons.remove(&self.source);
        }
        self.begin(
            &mut state,
            pool,
            requested_mode
                .or(theme.map(|_| LessonMode::Mixed))
                .or(default_mode),
            theme.or(saved_theme).unwrap_or_default(),
            direction,
        )
    }

    fn begin<'a>(
        &self,
        state: &mut LessonState,
        pool: &'a [Entry],
        mode: Option<LessonMode>,
        theme: LessonTheme,
        direction: Direction,
    ) -> Result<(Lesson, &'a Entry)> {
        if pool.is_empty() {
            bail!("the lesson has no entries to choose from");
        }
        let entry = crate::daily::daily(pool, &self.date);
        let (mode, activities) = match mode {
            Some(LessonMode::Mixed) | None => (
                LessonMode::Mixed,
                compose(&format!("{}:{}", self.date, self.source), entry, theme),
            ),
            Some(mode) => (mode, vec![mode]),
        };
        let lesson = Lesson {
            entry_id: entry.id.clone(),
            mode,
            completed: false,
            activities,
            position: 0,
            outcomes: Vec::new(),
            replayed: false,
            replay_outcomes: Vec::new(),
            theme,
            direction,
            pool_ids: pool.iter().map(|entry| entry.id.clone()).collect(),
        };
        state
            .days
            .entry(self.date.clone())
            .or_default()
            .insert(self.source.clone(), lesson.clone());
        save_versioned(&self.path, STATE_VERSION, state)?;
        Ok((lesson, entry))
    }

    /// Consecutive days with a completed lesson, ending today or yesterday.
    pub fn streak(&self) -> Result<u32> {
        let state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let completed = |date: &str| {
            state
                .days
                .get(date)
                .and_then(|lessons| lessons.get(&self.source))
                .is_some_and(|lesson| lesson.completed)
        };
        let mut date = self.date.clone();
        if !completed(&date) {
            let Some(previous) = crate::daily::previous_date(&date) else {
                return Ok(0);
            };
            date = previous;
        }
        let mut streak = 0;
        while completed(&date) {
            streak += 1;
            let Some(previous) = crate::daily::previous_date(&date) else {
                break;
            };
            date = previous;
        }
        Ok(streak)
    }

    /// Finish the lesson, reporting whether this run completed it first.
    pub fn complete(&self, started: &Lesson) -> Result<bool> {
        self.update(started, |lesson| {
            if lesson.position < lesson.plan().len() {
                bail!("the daily lesson is not finished");
            }
            if !lesson.replayed && !lesson.missed().is_empty() {
                bail!("the missed activities have not been replayed");
            }
            let newly = !lesson.completed;
            lesson.completed = true;
            Ok(newly)
        })
    }

    /// Record the outcome of the next activity and return the updated lesson.
    pub fn record(&self, started: &Lesson, outcome: Outcome) -> Result<Lesson> {
        self.update(started, |lesson| {
            if lesson.position != started.position || lesson.position >= lesson.plan().len() {
                bail!("the daily lesson changed; start it again");
            }
            lesson.outcomes.push(outcome);
            lesson.position += 1;
            Ok(lesson.clone())
        })
    }

    /// Record the outcome of the next Repaso activity.
    pub fn record_replay(&self, started: &Lesson, outcome: Outcome) -> Result<Lesson> {
        self.update(started, |lesson| {
            if lesson.replayed
                || lesson.replay_outcomes.len() != started.replay_outcomes.len()
                || lesson.replay_outcomes.len() >= lesson.missed().len()
            {
                bail!("the review activities changed; start the lesson again");
            }
            lesson.replay_outcomes.push(outcome);
            Ok(lesson.clone())
        })
    }

    /// Mark the missed-activity replay as done.
    pub fn mark_replayed(&self, started: &Lesson) -> Result<Lesson> {
        self.update(started, |lesson| {
            if lesson.replay_outcomes.len() < lesson.missed().len() {
                bail!("the review activities are not finished");
            }
            lesson.replayed = true;
            Ok(lesson.clone())
        })
    }

    /// Apply one change to today's lesson under a lock and save it.
    fn update<T>(
        &self,
        started: &Lesson,
        change: impl FnOnce(&mut Lesson) -> Result<T>,
    ) -> Result<T> {
        let _lock = self.lock()?;
        let mut state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let lesson = state
            .days
            .get_mut(&self.date)
            .and_then(|lessons| lessons.get_mut(&self.source))
            .context("the daily lesson no longer exists")?;
        if lesson.entry_id != started.entry_id || lesson.plan() != started.plan() {
            bail!("the daily lesson changed; start it again");
        }
        self.check_lesson(lesson)?;
        let result = change(lesson)?;
        save_versioned(&self.path, STATE_VERSION, &state)?;
        Ok(result)
    }

    /// Weakest finished activities in the last `days`, newest first and
    /// deduplicated by entry and activity.
    pub fn weak(&self, days: u32) -> Result<Vec<WeakActivity>> {
        let state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let mut cutoff = self.date.clone();
        for _ in 1..days.max(1) {
            match crate::daily::previous_date(&cutoff) {
                Some(previous) => cutoff = previous,
                None => break,
            }
        }
        let mut seen: Vec<(String, LessonMode)> = Vec::new();
        let mut found = Vec::new();
        for (date, lessons) in state.days.iter().rev() {
            if *date < cutoff {
                break;
            }
            let Some(lesson) = lessons.get(&self.source) else {
                continue;
            };
            for (activity, outcome) in lesson.plan().into_iter().zip(&lesson.outcomes) {
                let weak = matches!(
                    outcome,
                    Outcome::Incorrect | Outcome::Assisted | Outcome::Recovered
                );
                let pair = (lesson.entry_id.clone(), activity);
                if weak && !seen.contains(&pair) {
                    seen.push(pair);
                    found.push(WeakActivity {
                        entry_id: lesson.entry_id.clone(),
                        activity,
                        direction: lesson.direction(),
                        date: date.clone(),
                    });
                }
            }
        }
        Ok(found)
    }

    fn lock(&self) -> Result<File> {
        lock_state(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content;
    use std::fs;

    #[test]
    fn resuming_keeps_the_direction_and_entry_pool() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-context-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();
        let pool = entries[..3].to_vec();
        let (started, _) = store
            .start(&entries, &pool, None, None, None, Direction::EsEn)
            .unwrap();

        let (resumed, _) = store
            .start(&entries, &entries, None, None, None, Direction::EnEs)
            .unwrap();
        assert_eq!(resumed.entry_id, started.entry_id);
        assert_eq!(resumed.direction(), Direction::EsEn);
        assert_eq!(
            resumed.pool_ids(),
            pool.iter()
                .map(|entry| entry.id.clone())
                .collect::<Vec<_>>()
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn inconsistent_lesson_state_is_reported_and_restart_repairs_it() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-check-{}", std::process::id()));
        fs::create_dir_all(&dir).ok();
        let path = dir.join("lessons.json");
        fs::write(
            &path,
            r#"{"version":1,"days":{"2026-12-01":{"embedded":{"entry_id":"refran-001","mode":"read","completed":false,"activities":["read"],"position":2,"outcomes":["done"],"replayed":false,"theme":"daily","direction":"en_es","pool_ids":[]}}}}"#,
        )
        .unwrap();
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        for error in [
            store.status().unwrap_err().to_string(),
            store
                .start(&entries, &entries, None, None, None, Direction::EnEs)
                .unwrap_err()
                .to_string(),
        ] {
            assert!(error.contains("inconsistent lesson state"));
            assert!(error.contains("--restart"));
        }
        store
            .restart(&entries, None, None, None, Direction::EnEs)
            .unwrap();
        assert!(store.status().unwrap().is_some());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn status_reports_without_writing_and_restart_replaces_the_lesson() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-restart-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        assert!(store.status().unwrap().is_none());
        assert!(!dir.join("lessons.json").exists());

        let (first, _) = store
            .start(
                &entries,
                &entries,
                Some(LessonMode::Recall),
                Some(LessonMode::Read),
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        assert!(!store.status().unwrap().unwrap().completed);
        let finished = store.record(&first, Outcome::Correct).unwrap();
        store.complete(&finished).unwrap();
        assert!(store.status().unwrap().unwrap().completed);

        let (second, _) = store
            .restart(
                &entries,
                Some(LessonMode::Choice),
                Some(LessonMode::Read),
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(second.mode, LessonMode::Choice);
        assert!(!second.completed);
        assert_eq!(store.status().unwrap().unwrap().mode, LessonMode::Choice);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn version_one_read_lesson_preserves_mode_and_completion() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-legacy-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("lessons.json"),
            serde_json::json!({
                "version": 1,
                "days": {"2026-12-01": {"embedded": {
                    "entry_id": entries[0].id, "mode": "read", "completed": true
                }}}
            })
            .to_string(),
        )
        .unwrap();
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();
        let (lesson, entry) = store
            .start(
                &entries,
                &entries,
                Some(LessonMode::Recall),
                Some(LessonMode::Read),
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(entry.id, entries[0].id);
        assert_eq!(lesson.mode, LessonMode::Read);
        assert_eq!(lesson.plan(), vec![LessonMode::Read]);
        assert!(lesson.completed);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn default_mode_applies_only_to_new_lessons() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-default-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        let (lesson, _) = store
            .start(
                &entries,
                &entries,
                None,
                Some(LessonMode::Choice),
                None,
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(lesson.mode, LessonMode::Choice);
        let (saved, _) = store
            .start(
                &entries,
                &entries,
                None,
                Some(LessonMode::Recall),
                None,
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(saved.mode, LessonMode::Choice);
        let (explicit, _) = store
            .restart(
                &entries,
                Some(LessonMode::Vocabulary),
                Some(LessonMode::Read),
                None,
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(explicit.mode, LessonMode::Vocabulary);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn themes_compose_their_own_activity_mixes() {
        fn plan(store: &LessonStore, entries: &[Entry], theme: LessonTheme) -> Vec<LessonMode> {
            store
                .restart(entries, None, None, Some(theme), Direction::EnEs)
                .unwrap()
                .0
                .plan()
        }
        let dir = std::env::temp_dir().join(format!("dicho-lesson-themes-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        assert_eq!(
            plan(&store, &entries, LessonTheme::Words),
            vec![
                LessonMode::Vocabulary,
                LessonMode::Matching,
                LessonMode::Guess
            ]
        );
        assert_eq!(
            plan(&store, &entries, LessonTheme::Writing),
            vec![LessonMode::Cloze, LessonMode::Recall, LessonMode::Order]
        );
        assert_eq!(
            plan(&store, &entries, LessonTheme::Reading),
            vec![LessonMode::Read, LessonMode::Choice, LessonMode::Order]
        );
        let daily = plan(&store, &entries, LessonTheme::Daily);
        assert_eq!(daily.len(), 3);
        assert_eq!(daily[0], LessonMode::Read);
        assert_eq!(
            store
                .restart(
                    &entries,
                    Some(LessonMode::Recall),
                    None,
                    Some(LessonTheme::Words),
                    Direction::EnEs,
                )
                .unwrap()
                .0
                .plan(),
            vec![LessonMode::Recall]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn hard_entries_get_an_extra_activity_deterministically() {
        let entries = content::load().expect("embedded content");
        let mut entry = entries[0].clone();
        entry.difficulty = Some(0.9);
        let hard = compose("seed", &entry, LessonTheme::Daily);
        assert_eq!(hard.len(), 4);
        assert_eq!(hard, compose("seed", &entry, LessonTheme::Daily));
        entry.difficulty = Some(0.2);
        assert_eq!(compose("seed", &entry, LessonTheme::Daily).len(), 3);
    }

    #[test]
    fn streak_counts_consecutive_completed_days() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-streak-{}", std::process::id()));
        let entries = content::load().expect("embedded content");

        let first = LessonStore::new(&dir, "2026-12-03".to_owned(), None).unwrap();
        let (lesson, _) = first
            .start(
                &entries,
                &entries,
                Some(LessonMode::Read),
                None,
                None,
                Direction::EnEs,
            )
            .unwrap();
        let finished = first.record(&lesson, Outcome::Done).unwrap();
        first.complete(&finished).unwrap();
        assert_eq!(first.streak().unwrap(), 1);

        let second = LessonStore::new(&dir, "2026-12-04".to_owned(), None).unwrap();
        assert_eq!(second.streak().unwrap(), 1);
        let (lesson, _) = second
            .start(
                &entries,
                &entries,
                Some(LessonMode::Read),
                None,
                None,
                Direction::EnEs,
            )
            .unwrap();
        let finished = second.record(&lesson, Outcome::Done).unwrap();
        second.complete(&finished).unwrap();
        assert_eq!(second.streak().unwrap(), 2);

        let skipped = LessonStore::new(&dir, "2026-12-06".to_owned(), None).unwrap();
        assert_eq!(skipped.streak().unwrap(), 0);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn weak_activities_are_newest_first_and_deduplicated() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-weak-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let pool = entries[..1].to_vec();
        for (date, outcome) in [
            ("2026-12-01", Outcome::Incorrect),
            ("2026-12-02", Outcome::Assisted),
            ("2026-12-03", Outcome::Correct),
        ] {
            let store = LessonStore::new(&dir, date.to_owned(), None).unwrap();
            let (lesson, _) = store
                .start(
                    &entries,
                    &pool,
                    Some(LessonMode::Recall),
                    None,
                    None,
                    Direction::EsEn,
                )
                .unwrap();
            store.record(&lesson, outcome).unwrap();
        }
        let store = LessonStore::new(&dir, "2026-12-03".to_owned(), None).unwrap();
        let weak = store.weak(7).unwrap();
        assert_eq!(weak.len(), 1);
        assert_eq!(weak[0].date, "2026-12-02");
        assert_eq!(weak[0].activity, LessonMode::Recall);
        assert_eq!(weak[0].direction, Direction::EsEn);
        assert_eq!(store.weak(1).unwrap(), [] as [WeakActivity; 0]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn replay_progress_is_saved_between_runs() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-replay-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();
        let (started, _) = store
            .start(
                &entries,
                &entries,
                Some(LessonMode::Read),
                None,
                None,
                Direction::EnEs,
            )
            .unwrap();
        let after = store.record(&started, Outcome::Incorrect).unwrap();
        let reviewed = store.record_replay(&after, Outcome::Correct).unwrap();
        assert!(store.record_replay(&reviewed, Outcome::Correct).is_err());

        let (resumed, _) = store
            .start(&entries, &entries, None, None, None, Direction::EnEs)
            .unwrap();
        assert_eq!(resumed.replay_outcomes(), &[Outcome::Correct]);
        let replayed = store.mark_replayed(&resumed).unwrap();
        store.complete(&replayed).unwrap();
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn completion_requires_a_finished_plan_and_resolved_replay() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-gate-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        let (started, _) = store
            .start(
                &entries,
                &entries,
                Some(LessonMode::Recall),
                None,
                None,
                Direction::EnEs,
            )
            .unwrap();
        assert!(store.complete(&started).is_err());
        let after = store.record(&started, Outcome::Incorrect).unwrap();
        assert!(store.complete(&after).is_err());
        assert!(store.mark_replayed(&after).is_err());
        let reviewed = store.record_replay(&after, Outcome::Correct).unwrap();
        let replayed = store.mark_replayed(&reviewed).unwrap();
        store.complete(&replayed).unwrap();
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn theme_changes_conflict_with_an_unfinished_session() {
        let dir =
            std::env::temp_dir().join(format!("dicho-lesson-theme-gate-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        store
            .start(
                &entries,
                &entries,
                None,
                None,
                Some(LessonTheme::Words),
                Direction::EnEs,
            )
            .unwrap();
        let error = store
            .start(
                &entries,
                &entries,
                None,
                None,
                Some(LessonTheme::Reading),
                Direction::EnEs,
            )
            .expect_err("theme change should conflict");
        assert!(error.to_string().contains("already in the words theme"));
        let (lesson, _) = store
            .start(
                &entries,
                &entries,
                None,
                None,
                Some(LessonTheme::Words),
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(lesson.theme(), LessonTheme::Words);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_restricted_pool_selects_new_lessons_but_saved_entries_resume() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-pool-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        let (first, entry) = store
            .start(
                &entries,
                &entries[3..4],
                None,
                None,
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(entry.id, entries[3].id);
        let (again, entry) = store
            .start(
                &entries,
                &entries[0..1],
                None,
                None,
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(again.entry_id, first.entry_id);
        assert_eq!(entry.id, entries[3].id);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn mixed_sessions_have_a_stable_plan_and_focused_modes_stay_single() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-mixed-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        let (lesson, entry) = store
            .start(
                &entries,
                &entries,
                None,
                None,
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        let plan = lesson.plan();
        assert_eq!(lesson.mode, LessonMode::Mixed);
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[0], LessonMode::Read);
        assert!(matches!(plan[2], LessonMode::Recall | LessonMode::Cloze));
        assert!(matches!(
            plan[1],
            LessonMode::Choice | LessonMode::Vocabulary
        ));

        let (again, _) = store
            .start(
                &entries,
                &entries,
                None,
                None,
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(again.entry_id, entry.id);
        assert_eq!(again.plan(), plan);

        let (focused, _) = store
            .restart(
                &entries,
                Some(LessonMode::Recall),
                None,
                Some(LessonTheme::Daily),
                Direction::EnEs,
            )
            .unwrap();
        assert_eq!(focused.plan(), vec![LessonMode::Recall]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn completion_after_midnight_applies_only_to_the_start_date() {
        let dir =
            std::env::temp_dir().join(format!("dicho-lesson-rollover-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let first = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();
        let next = LessonStore::new(&dir, "2026-12-02".to_owned(), None).unwrap();

        let (started, _) = first
            .start(
                &entries,
                &entries,
                Some(LessonMode::Read),
                None,
                None,
                Direction::EnEs,
            )
            .unwrap();
        next.start(
            &entries,
            &entries,
            None,
            None,
            Some(LessonTheme::Daily),
            Direction::EnEs,
        )
        .unwrap();
        let finished = first.record(&started, Outcome::Done).unwrap();
        first.complete(&finished).unwrap();
        first.complete(&finished).unwrap();

        assert!(
            first
                .start(
                    &entries,
                    &entries,
                    None,
                    None,
                    Some(LessonTheme::Daily),
                    Direction::EnEs
                )
                .unwrap()
                .0
                .completed
        );
        assert!(
            !next
                .start(
                    &entries,
                    &entries,
                    None,
                    None,
                    Some(LessonTheme::Daily),
                    Direction::EnEs
                )
                .unwrap()
                .0
                .completed
        );
        fs::remove_dir_all(dir).ok();
    }
}
