//! Lesson modes, themes, outcomes and the saved lesson record.

use std::path::Path;

use anyhow::{Result, bail};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::content::Entry;
use crate::storage::source_key;

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    clap::ValueEnum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Direction {
    /// Spanish prompt, English answer
    #[serde(rename = "es-en")]
    EsEn,
    /// English prompt, Spanish answer
    #[default]
    #[serde(rename = "en-es")]
    EnEs,
    /// Alternate by UTC date and entry
    #[serde(rename = "mixed")]
    Mixed,
}

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Self::EsEn => "es-en",
            Self::EnEs => "en-es",
            Self::Mixed => "mixed",
        }
    }
}

/// Activities that can be reviewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReviewMode {
    Recall,
    Vocabulary,
    Choice,
    Cloze,
    Matching,
    Order,
    Guess,
}

impl From<ReviewMode> for LessonMode {
    fn from(mode: ReviewMode) -> Self {
        match mode {
            ReviewMode::Recall => Self::Recall,
            ReviewMode::Vocabulary => Self::Vocabulary,
            ReviewMode::Choice => Self::Choice,
            ReviewMode::Cloze => Self::Cloze,
            ReviewMode::Matching => Self::Matching,
            ReviewMode::Order => Self::Order,
            ReviewMode::Guess => Self::Guess,
        }
    }
}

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

pub(super) fn conflict_label(lesson: &Lesson) -> String {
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

pub(super) fn compose(seed: &str, entry: &Entry, theme: LessonTheme) -> Vec<LessonMode> {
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
            Self::Assisted => "with a hint",
            Self::Recovered => "recovered",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub entry_id: String,
    pub mode: LessonMode,
    pub completed: bool,
    pub(super) activities: Vec<LessonMode>,
    /// Number of activities finished in the main pass.
    pub(super) position: usize,
    /// Outcome for each finished activity, aligned with `position`.
    pub(super) outcomes: Vec<Outcome>,
    /// Whether missed activities have been replayed.
    pub(super) replayed: bool,
    /// Outcomes of Repaso activities completed so far.
    pub(super) replay_outcomes: Vec<Outcome>,
    /// Theme used when this mixed session was composed.
    pub(super) theme: LessonTheme,
    /// Prompt language chosen when the lesson started.
    pub(super) direction: Direction,
    /// Entries available to the lesson, so a resume keeps the same pool.
    pub(super) pool_ids: Vec<String>,
}

impl Lesson {
    pub fn plan(&self) -> Vec<LessonMode> {
        self.activities.clone()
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
    pub(super) fn check(&self) -> Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content;
    use crate::lesson_state::LessonStore;
    use std::fs;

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
}
