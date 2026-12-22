//! Browse filters and their query struct.

use anyhow::{Result, bail};
use clap::Args;

use crate::content::{Category, Entry, Gender, PartOfSpeech};
use crate::search::fold;

#[derive(Debug, Clone, Default, Args)]
pub struct Filters {
    /// Only entries in this category
    #[arg(long, value_name = "CATEGORY")]
    pub category: Option<String>,
    /// Only entries with this tag
    #[arg(long, value_name = "TAG")]
    pub tag: Option<String>,
    /// Only entries at or above this difficulty
    #[arg(long, value_name = "VALUE")]
    pub min_difficulty: Option<f32>,
    /// Only entries at or below this difficulty
    #[arg(long, value_name = "VALUE")]
    pub max_difficulty: Option<f32>,
    /// Only entries with vocabulary of this class
    #[arg(long = "class", value_name = "CLASS")]
    pub class: Option<String>,
    /// Only entries with a noun of this gender
    #[arg(long, value_name = "GENDER")]
    pub gender: Option<String>,
}

pub fn apply(entries: &[Entry], filters: &Filters) -> Result<Vec<Entry>> {
    if let Some(min) = filters.min_difficulty
        && !(0.0..=1.0).contains(&min)
    {
        bail!("min difficulty must be between 0.0 and 1.0");
    }
    if let Some(max) = filters.max_difficulty
        && !(0.0..=1.0).contains(&max)
    {
        bail!("max difficulty must be between 0.0 and 1.0");
    }
    if let (Some(min), Some(max)) = (filters.min_difficulty, filters.max_difficulty)
        && min > max
    {
        bail!("min difficulty must not exceed max difficulty");
    }

    let category = if let Some(value) = &filters.category {
        let Some(category) = Category::parse(&fold(value)) else {
            let expected = Category::ALL.map(Category::as_str).join(", ");
            bail!("unknown category '{value}' (expected one of: {expected})")
        };
        Some(category)
    } else {
        None
    };
    let tag = filters.tag.as_ref().map(|value| fold(value));
    let class = if let Some(value) = &filters.class {
        let Some(class) = PartOfSpeech::parse(value) else {
            let expected = PartOfSpeech::ALL.map(PartOfSpeech::name).join(", ");
            bail!("unknown part of speech '{value}' (expected one of: {expected})")
        };
        Some(class)
    } else {
        None
    };
    let gender = if let Some(value) = &filters.gender {
        let Some(gender) = Gender::parse(value) else {
            let expected = Gender::ALL.map(Gender::name).join(", ");
            bail!("unknown gender '{value}' (expected one of: {expected})")
        };
        Some(gender)
    } else {
        None
    };

    Ok(entries
        .iter()
        .filter(|entry| {
            if let Some(expected) = category
                && entry.category != expected
            {
                return false;
            }
            if let Some(expected) = &tag
                && !entry.tags.iter().any(|item| fold(item) == *expected)
            {
                return false;
            }
            if let Some(min) = filters.min_difficulty
                && entry.difficulty.is_none_or(|value| value < min)
            {
                return false;
            }
            if let Some(max) = filters.max_difficulty
                && entry.difficulty.is_none_or(|value| value > max)
            {
                return false;
            }
            if let Some(expected) = class
                && !entry
                    .vocabulary
                    .iter()
                    .any(|item| item.part_of_speech == Some(expected))
            {
                return false;
            }
            if let Some(expected) = gender
                && !entry
                    .vocabulary
                    .iter()
                    .any(|item| item.gender == Some(expected))
            {
                return false;
            }
            true
        })
        .cloned()
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<Entry> {
        crate::content::load().expect("embedded collection should parse")
    }

    #[test]
    fn category_filter_selects_one_category() {
        let filters = Filters {
            category: Some("saying".to_owned()),
            ..Filters::default()
        };
        let found = apply(&entries(), &filters).expect("filter should succeed");
        assert_eq!(found.len(), 5);
        assert!(found.iter().all(|entry| entry.category == Category::Saying));
    }

    #[test]
    fn category_filter_is_case_insensitive() {
        let filters = Filters {
            category: Some("SAYING".to_owned()),
            ..Filters::default()
        };
        let found = apply(&entries(), &filters).expect("filter should succeed");
        assert_eq!(found.len(), 5);
    }

    #[test]
    fn tag_filter_is_case_insensitive() {
        let filters = Filters {
            tag: Some("OPTIMISM".to_owned()),
            ..Filters::default()
        };
        let found = apply(&entries(), &filters).expect("filter should succeed");
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn difficulty_range_filters_entries() {
        let filters = Filters {
            min_difficulty: Some(0.40),
            max_difficulty: Some(0.55),
            ..Filters::default()
        };
        let found = apply(&entries(), &filters).expect("filter should succeed");
        assert!(found.iter().all(
            |entry| matches!(entry.difficulty, Some(value) if (0.40..=0.55).contains(&value))
        ));
        assert!(found.iter().any(|entry| entry.id == "refran-039"));
    }

    #[test]
    fn grammar_filters_match_any_vocabulary_item() {
        let filters = Filters {
            class: Some("VERB".to_owned()),
            ..Filters::default()
        };
        let found = apply(&entries(), &filters).expect("filter should succeed");
        assert!(!found.is_empty());
        assert!(found.iter().all(|entry| {
            entry
                .vocabulary
                .iter()
                .any(|item| item.part_of_speech == Some(PartOfSpeech::Verb))
        }));

        let filters = Filters {
            class: Some("noun".to_owned()),
            gender: Some("feminine".to_owned()),
            ..Filters::default()
        };
        let found = apply(&entries(), &filters).expect("filter should succeed");
        assert!(!found.is_empty());
        assert!(found.iter().all(|entry| {
            entry
                .vocabulary
                .iter()
                .any(|item| item.gender == Some(Gender::Feminine))
        }));

        let bad = Filters {
            class: Some("gerund".to_owned()),
            ..Filters::default()
        };
        let error = apply(&entries(), &bad).expect_err("class should be rejected");
        assert!(error.to_string().contains("expected one of: noun"));
    }

    #[test]
    fn invalid_filters_are_rejected() {
        let bad_category = Filters {
            category: Some("unknown".to_owned()),
            ..Filters::default()
        };
        let error = apply(&entries(), &bad_category).expect_err("category should be rejected");
        assert!(error.to_string().contains("expected one of: proverb"));

        let bad_range = Filters {
            min_difficulty: Some(0.8),
            max_difficulty: Some(0.2),
            ..Filters::default()
        };
        assert!(apply(&entries(), &bad_range).is_err());
    }
}
