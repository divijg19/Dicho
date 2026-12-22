//! Compact listings for entries, categories and tags, plus related ranking.

use std::collections::BTreeMap;

use crate::content::Entry;

pub fn browse_lines(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| {
            let difficulty = entry
                .difficulty
                .map_or_else(|| "n/a".to_owned(), |value| format!("{value:.2}"));
            format!(
                "{}  {}  [{}]  difficulty {difficulty}",
                entry.id,
                entry.es,
                entry.category.as_str()
            )
        })
        .collect()
}

pub fn category_lines(entries: &[Entry]) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries {
        *counts.entry(entry.category.as_str()).or_insert(0) += 1;
    }
    count_lines(counts)
}

pub fn tag_lines(entries: &[Entry]) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries {
        for tag in &entry.tags {
            *counts.entry(tag.as_str()).or_insert(0) += 1;
        }
    }
    count_lines(counts)
}

/// Entries related to `entry` by shared vocabulary, tags or category,
/// strongest first and ties broken by id.
pub fn related<'a>(entries: &'a [Entry], entry: &Entry, limit: usize) -> Vec<&'a Entry> {
    let fold = crate::search::fold;
    let mut scored: Vec<(usize, &Entry)> = entries
        .iter()
        .filter(|other| other.id != entry.id)
        .filter_map(|other| {
            let shared_vocabulary = other
                .vocabulary
                .iter()
                .filter(|item| {
                    entry
                        .vocabulary
                        .iter()
                        .any(|mine| fold(&mine.term) == fold(&item.term))
                })
                .count();
            let shared_tags = other
                .tags
                .iter()
                .filter(|tag| entry.tags.contains(tag))
                .count();
            let same_category = usize::from(other.category == entry.category);
            let score = shared_vocabulary * 3 + shared_tags * 2 + same_category;
            (score > 0).then_some((score, other))
        })
        .collect();
    scored.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.id.cmp(&right.1.id)));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, entry)| entry)
        .collect()
}

/// One aligned `name  count entries` line per key.
fn count_lines(counts: BTreeMap<&str, usize>) -> Vec<String> {
    let width = counts
        .keys()
        .map(|name| name.chars().count())
        .max()
        .unwrap_or(0);
    counts
        .into_iter()
        .map(|(name, count)| {
            let noun = if count == 1 { "entry" } else { "entries" };
            format!("{name:<width$}  {count} {noun}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<Entry> {
        crate::content::load().expect("embedded collection should parse")
    }

    #[test]
    fn browse_lines_cover_every_entry() {
        let lines = browse_lines(&entries());
        assert_eq!(lines.len(), 100);
        assert!(lines[0].starts_with("expr-001  "));
        assert!(lines[0].contains("[expression]"));
    }

    #[test]
    fn category_counts_are_sorted() {
        let lines = category_lines(&entries());
        assert_eq!(lines.len(), 7);
        assert!(lines[0].starts_with("expression "));
        assert!(lines[0].ends_with("15 entries"));
        assert!(lines[1].starts_with("graded_material "));
        assert!(
            lines
                .last()
                .expect("categories")
                .starts_with("useful_sentence ")
        );
    }

    #[test]
    fn related_ranks_shared_vocabulary_over_tags() {
        let mut entries = entries();
        entries.truncate(3);
        for entry in &mut entries {
            entry.vocabulary.clear();
            entry.tags.clear();
            entry.category = crate::content::Category::Proverb;
        }
        entries[0].tags = vec!["shared".to_owned()];
        entries[1].tags = vec!["shared".to_owned()];
        entries[2].tags = vec!["other".to_owned()];
        let anchor = entries[0].clone();
        let found = related(&entries, &anchor, 5);
        assert_eq!(found[0].id, entries[1].id);
        assert!(!found.iter().any(|entry| entry.id == anchor.id));

        entries[0].vocabulary = vec![crate::content::Vocabulary {
            term: "palabra".to_owned(),
            ..Default::default()
        }];
        entries[2].vocabulary = entries[0].vocabulary.clone();
        let anchor = entries[0].clone();
        let found = related(&entries, &anchor, 5);
        assert_eq!(found[0].id, entries[2].id);
    }

    #[test]
    fn tag_counts_include_known_tags() {
        let lines = tag_lines(&entries());
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("optimism ") && line.ends_with("2 entries"))
        );
    }
}
