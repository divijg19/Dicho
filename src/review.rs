//! Spaced review cards for material that was not answered independently.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::cli::Direction;
use crate::lesson_state::{LessonMode, Outcome};
use crate::storage::{load_versioned, lock_state, save_versioned, source_key};

const STATE_VERSION: u32 = 1;
/// Days until a card is due again, indexed by level minus one.
const INTERVALS: [u32; 5] = [1, 2, 4, 7, 14];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    /// Leitner level from 0 to 5; higher levels are reviewed less often.
    pub level: u8,
    /// Next UTC date the card is due.
    pub due: String,
    /// Number of reviews recorded.
    pub seen: u32,
    /// Prompt language the card was created with.
    #[serde(default)]
    pub direction: Direction,
}

#[derive(Default, Serialize, Deserialize)]
struct ReviewData {
    #[serde(default)]
    items: BTreeMap<String, Card>,
}

/// Review cards for one content source, stored in `review.json`.
pub struct ReviewStore {
    path: PathBuf,
    source: String,
}

impl ReviewStore {
    pub fn new(data_dir: &Path, source: Option<&Path>) -> Result<Self> {
        Ok(Self {
            path: data_dir.join("review.json"),
            source: source_key(source)?,
        })
    }

    fn key(&self, entry_id: &str, activity: LessonMode) -> String {
        format!("{}|{}|{}", self.source, entry_id, activity.name())
    }

    /// Every card for this source.
    pub fn cards(&self) -> Result<Vec<(String, LessonMode, Card)>> {
        let data: ReviewData = load_versioned(&self.path, STATE_VERSION)?;
        let prefix = format!("{}|", self.source);
        Ok(data
            .items
            .into_iter()
            .filter_map(|(key, card)| {
                let rest = key.strip_prefix(&prefix)?;
                let (entry_id, activity) = rest.split_once('|')?;
                Some((entry_id.to_owned(), LessonMode::from_name(activity)?, card))
            })
            .collect())
    }

    /// Card count, due count, and the next date after `date`.
    pub fn summary(&self, date: &str) -> Result<(usize, usize, Option<String>)> {
        let cards = self.cards()?;
        let due = cards
            .iter()
            .filter(|(_, _, card)| card.due.as_str() <= date)
            .count();
        let next = cards
            .iter()
            .map(|(_, _, card)| card.due.clone())
            .filter(|due| due.as_str() > date)
            .min();
        Ok((cards.len(), due, next))
    }

    /// Record a finished review and schedule the next one.
    pub fn record(
        &self,
        entry_id: &str,
        activity: LessonMode,
        outcome: Outcome,
        direction: Direction,
        date: &str,
    ) -> Result<Card> {
        let _lock = self.lock()?;
        let mut state: ReviewData = load_versioned(&self.path, STATE_VERSION)?;
        let key = self.key(entry_id, activity);
        let previous = state.items.get(&key).cloned().unwrap_or(Card {
            level: 0,
            due: date.to_owned(),
            seen: 0,
            direction,
        });
        let level = match outcome {
            Outcome::Correct => {
                (previous.level + 1).min(u8::try_from(INTERVALS.len()).unwrap_or(u8::MAX))
            }
            Outcome::Incorrect => 1,
            Outcome::Assisted | Outcome::Recovered => previous.level.max(1),
            Outcome::Done => previous.level,
        };
        let wait = INTERVALS[usize::from(level.saturating_sub(1))];
        let card = Card {
            level,
            due: crate::daily::add_days(date, wait).unwrap_or_else(|| date.to_owned()),
            seen: previous.seen + 1,
            direction: previous.direction,
        };
        state.items.insert(key, card.clone());
        save_versioned(&self.path, STATE_VERSION, &state)?;
        Ok(card)
    }

    /// Drop cards for an entry, optionally only one activity. Returns how
    /// many were removed.
    pub fn forget(&self, entry_id: &str, activity: Option<LessonMode>) -> Result<usize> {
        let _lock = self.lock()?;
        let mut state: ReviewData = load_versioned(&self.path, STATE_VERSION)?;
        let prefix = format!("{}|{entry_id}|", self.source);
        let before = state.items.len();
        state.items.retain(|key, _| {
            !key.starts_with(&prefix)
                || !activity.is_none_or(|activity| key.ends_with(activity.name()))
        });
        let removed = before - state.items.len();
        if removed > 0 {
            save_versioned(&self.path, STATE_VERSION, &state)?;
        }
        Ok(removed)
    }

    fn lock(&self) -> Result<File> {
        lock_state(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("dicho-review-{name}-{}", std::process::id()))
    }

    #[test]
    fn correct_answers_move_cards_forward_and_mistakes_reset_them() {
        let dir = test_dir("schedule");
        let store = ReviewStore::new(&dir, None).unwrap();
        let first = store
            .record(
                "refran-001",
                LessonMode::Recall,
                Outcome::Incorrect,
                Direction::EsEn,
                "2026-12-01",
            )
            .unwrap();
        assert_eq!(
            (first.level, first.due.as_str(), first.seen),
            (1, "2026-12-02", 1)
        );
        let second = store
            .record(
                "refran-001",
                LessonMode::Recall,
                Outcome::Correct,
                Direction::EsEn,
                "2026-12-02",
            )
            .unwrap();
        assert_eq!((second.level, second.due.as_str()), (2, "2026-12-04"));
        let helped = store
            .record(
                "refran-001",
                LessonMode::Recall,
                Outcome::Assisted,
                Direction::EsEn,
                "2026-12-04",
            )
            .unwrap();
        assert_eq!((helped.level, helped.due.as_str()), (2, "2026-12-06"));
        let reset = store
            .record(
                "refran-001",
                LessonMode::Recall,
                Outcome::Incorrect,
                Direction::EsEn,
                "2026-12-06",
            )
            .unwrap();
        assert_eq!((reset.level, reset.due.as_str()), (1, "2026-12-07"));
        assert_eq!(reset.direction, Direction::EsEn);
        assert_eq!(
            store.cards().unwrap()[0].2.direction,
            Direction::EsEn,
            "direction survives a reload"
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cards_can_be_forgotten_by_entry_or_activity() {
        let dir = test_dir("forget");
        let store = ReviewStore::new(&dir, None).unwrap();
        for (entry, activity) in [
            ("one", LessonMode::Recall),
            ("one", LessonMode::Cloze),
            ("two", LessonMode::Recall),
        ] {
            store
                .record(
                    entry,
                    activity,
                    Outcome::Incorrect,
                    Direction::EnEs,
                    "2026-12-01",
                )
                .unwrap();
        }
        assert_eq!(store.forget("one", Some(LessonMode::Recall)).unwrap(), 1);
        assert_eq!(store.cards().unwrap().len(), 2);
        assert_eq!(store.forget("one", None).unwrap(), 1);
        assert_eq!(store.forget("missing", None).unwrap(), 0);
        assert_eq!(store.cards().unwrap().len(), 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cards_are_listed_per_source() {
        let dir = test_dir("sources");
        let first = dir.join("first.jsonl");
        let second = dir.join("second.jsonl");
        fs::create_dir_all(&dir).ok();
        fs::write(&first, "").ok();
        fs::write(&second, "").ok();
        ReviewStore::new(&dir, Some(&first))
            .unwrap()
            .record(
                "shared",
                LessonMode::Recall,
                Outcome::Incorrect,
                Direction::EsEn,
                "2026-12-01",
            )
            .unwrap();
        let cards = ReviewStore::new(&dir, Some(&second))
            .unwrap()
            .cards()
            .unwrap();
        assert_eq!(cards, [] as [(String, LessonMode, Card); 0]);
        let cards = ReviewStore::new(&dir, Some(&first))
            .unwrap()
            .cards()
            .unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].0, "shared");
        assert_eq!(cards[0].1, LessonMode::Recall);
        fs::remove_dir_all(dir).ok();
    }
}
