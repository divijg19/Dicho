//! Pair Spanish entries with their translations.

use super::choice::translation_key;
use super::*;

pub(super) fn matching(
    entry: &Entry,
    entries: &[Entry],
    pool: &[Entry],
    date: &str,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let pairs = matching_pairs(entry, pool, entries, date);
    if pairs.len() < 2 {
        return Ok(read_fallback(
            entry,
            terminal,
            "Not enough distinct entries for a matching game. Starting a read activity.",
        )?
        .then_some(Outcome::Done));
    }

    let order = shuffled_order(pairs.len(), date);
    let mut mistakes = 0;
    for (index, current) in pairs.iter().enumerate() {
        let mut first = true;
        loop {
            if terminal.can_redraw() || (index == 0 && first) {
                begin_activity(terminal, presentation::activity_label(LessonMode::Matching))?;
                for (i, pair) in pairs.iter().enumerate() {
                    terminal.paragraph(&format!("  {}. {}", i + 1, pair.es))?;
                }
                terminal.blank()?;
                for (position, &pair) in order.iter().enumerate() {
                    let label = if pair < index {
                        "Matched"
                    } else {
                        &pairs[pair].en
                    };
                    terminal.paragraph(&format!("  {}. {label}", position + 1))?;
                }
                presentation::board_notice(terminal, &pairs)?;
                terminal.blank()?;
            }
            if first || terminal.can_redraw() {
                terminal.paragraph(&format!("Spanish {}: {}", index + 1, current.es))?;
            }
            first = false;
            let Some(answer) = terminal.prompt("Match with English number (q to quit):")? else {
                return Ok(None);
            };
            terminal.blank()?;
            let Ok(number) = answer.parse::<usize>() else {
                terminal.line(&format!("Enter a number from 1 to {}.", pairs.len()))?;
                continue;
            };
            if !(1..=pairs.len()).contains(&number) {
                terminal.line(&format!("Enter a number from 1 to {}.", pairs.len()))?;
                continue;
            }
            let chosen = order[number - 1];
            if chosen < index {
                terminal.line("That translation is already matched. Choose another.")?;
                continue;
            }
            if chosen == index {
                terminal.line("Match!")?;
                break;
            }
            mistakes += 1;
            terminal.line("Not a match. Try again.")?;
        }
    }
    let noun = if mistakes == 1 { "mistake" } else { "mistakes" };
    terminal.line(&format!("All pairs matched. {mistakes} {noun}."))?;
    Ok(Some(if mistakes == 0 {
        Outcome::Correct
    } else {
        Outcome::Recovered
    }))
}

/// Up to four pairs: the daily entry, then the lesson pool, then the rest of
/// the collection so a narrow deck still fills the board.
fn matching_pairs<'a>(
    entry: &'a Entry,
    pool: &'a [Entry],
    entries: &'a [Entry],
    date: &str,
) -> Vec<&'a Entry> {
    let rotated = |list: &'a [Entry], seed: u64| {
        let start = id::index(id::fnv1a(&format!("{date}:{seed}")), list.len());
        (0..list.len()).map(move |offset| &list[(start + offset) % list.len()])
    };
    let mut seen = HashSet::new();
    let mut pairs = Vec::new();
    for candidate in std::iter::once(entry)
        .chain(rotated(pool, 1))
        .chain(rotated(entries, 2))
    {
        if seen.insert(translation_key(&candidate.en)) {
            pairs.push(candidate);
            if pairs.len() == 4 {
                break;
            }
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_pairs_are_distinct_stable_and_start_with_the_entry() {
        let entries = content::load().expect("embedded content");
        let entry = &entries[5];
        let pairs = matching_pairs(entry, &entries, &entries, "2026-12-11");
        assert_eq!(pairs.len(), 4);
        assert_eq!(pairs[0].es, entry.es);
        let unique: HashSet<_> = pairs.iter().map(|pair| translation_key(&pair.en)).collect();
        assert_eq!(unique.len(), pairs.len());
        let again = matching_pairs(entry, &entries, &entries, "2026-12-11");
        assert!(pairs.iter().map(|p| &p.id).eq(again.iter().map(|p| &p.id)));

        let order = shuffled_order(pairs.len(), "2026-12-11");
        assert_eq!(order, shuffled_order(pairs.len(), "2026-12-11"));
        assert!(
            order
                .iter()
                .enumerate()
                .any(|(index, value)| index != *value)
        );
    }

    #[test]
    fn a_single_entry_pool_still_fills_the_board() {
        let entries = content::load().expect("embedded content");
        let entry = &entries[0];
        let pairs = matching_pairs(entry, std::slice::from_ref(entry), &entries, "2026-12-11");
        assert_eq!(pairs.len(), 4);
        assert_eq!(pairs[0].id, entry.id);
    }

    #[test]
    fn matching_requires_correct_pairs_and_counts_mistakes() {
        let entries = content::load().expect("embedded content");
        let entry = &entries[5];
        let pairs = matching_pairs(entry, &entries, &entries, "2026-12-11");
        let order = shuffled_order(pairs.len(), "2026-12-11");
        let number_of = |index: usize| order.iter().position(|value| *value == index).unwrap() + 1;

        let mut lines = Vec::new();
        let first = number_of(0);
        lines.push(if first == 1 { 2 } else { 1 }.to_string());
        lines.push(first.to_string());
        lines.extend((1..pairs.len()).map(|index| number_of(index).to_string()));
        let scripted: Vec<&str> = lines.iter().map(String::as_str).collect();

        let (mut terminal, output) = Terminal::scripted(&scripted);
        let outcome = matching(entry, &entries, &entries, "2026-12-11", &mut terminal)
            .expect("matching game");
        assert_eq!(outcome, Some(Outcome::Recovered));
        let output = output.text();
        assert!(output.contains("Not a match. Try again."));
        assert!(output.contains("All pairs matched. 1 mistake."));
    }
}
