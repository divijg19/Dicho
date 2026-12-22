//! Multiple-choice recognition.

use super::*;

pub(super) fn choice(
    entry: &Entry,
    entries: &[Entry],
    date: &str,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let mut options = choice_options(entry, entries, date);
    if options.len() == 1 {
        return Ok(read_fallback(
            entry,
            terminal,
            "No distinct translation choices in this collection. Starting a read activity.",
        )?
        .then_some(Outcome::Done));
    }
    let correct = id::index(id::fnv1a(&format!("{date}:{}", entry.id)), options.len());
    options.swap(0, correct);

    let show = |terminal: &mut Terminal| {
        begin_activity(terminal, presentation::activity_label(LessonMode::Choice))?;
        terminal.paragraph(&format!("  {}", entry.es))?;
        terminal.blank()?;
        for (index, option) in options.iter().enumerate() {
            terminal.paragraph(&format!("  {}. {}", index + 1, option.en))?;
        }
        presentation::board_notice(terminal, &options)?;
        terminal.blank()
    };
    show(terminal)?;

    let prompt = format!("Choose 1-{} (q to quit):", options.len());
    while let Some(answer) = terminal.prompt(&prompt)? {
        terminal.blank()?;
        let Some(number) = answer
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=options.len()).contains(n))
        else {
            if terminal.can_redraw() {
                show(terminal)?;
            }
            terminal.line(&format!("Enter a number from 1 to {}.", options.len()))?;
            continue;
        };
        let matched = number == correct + 1;
        if matched {
            terminal.line(&format!("Correct: option {number}."))?;
        } else {
            terminal.line(&format!(
                "Not quite. The matching option is {}.",
                correct + 1
            ))?;
        }
        reveal(terminal, &entry.en)?;
        draft_notice(terminal, entry)?;
        return Ok(Some(if matched {
            Outcome::Correct
        } else {
            Outcome::Incorrect
        }));
    }
    Ok(None)
}

/// The reference followed by up to two distinct alternatives. Alternatives
/// that are near-identical to the reference are only used when nothing else
/// exists, so a choice is always a real decision.
fn choice_options<'a>(entry: &'a Entry, entries: &'a [Entry], date: &str) -> Vec<&'a Entry> {
    let reference = translation_key(&entry.en);
    let mut seen = HashSet::from([reference.clone()]);
    let start = id::index(
        id::fnv1a(&format!("{date}:{}:options", entry.id)),
        entries.len(),
    );
    let candidates: Vec<&Entry> = (0..entries.len())
        .map(|offset| &entries[(start + offset) % entries.len()])
        .filter(|candidate| candidate.id != entry.id && seen.insert(translation_key(&candidate.en)))
        .collect();
    let reference_words = gloss_words(&reference);
    let (near, far): (Vec<&Entry>, Vec<&Entry>) = candidates.into_iter().partition(|candidate| {
        let words = gloss_words(&translation_key(&candidate.en));
        let shared = reference_words
            .iter()
            .zip(&words)
            .take_while(|(left, right)| left == right)
            .count();
        shared >= 2 && shared == reference_words.len().min(words.len())
    });
    let mut options = vec![entry];
    options.extend(far.into_iter().take(2));
    if options.len() < 2 {
        options.extend(near.into_iter().take(1));
    }
    options
}

/// Words of a translation without punctuation, for near-duplicate checks.
fn gloss_words(key: &str) -> Vec<String> {
    key.split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()).to_owned())
        .filter(|word| !word.is_empty())
        .collect()
}

pub(super) fn translation_key(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_shows_at_most_three_distinct_translations() {
        let mut entries: Vec<_> = content::load()
            .expect("embedded content")
            .into_iter()
            .take(5)
            .collect();
        for (entry, translation) in entries.iter_mut().zip([
            "The reference.",
            " THE   REFERENCE. ",
            "First alternative.",
            "Second alternative.",
            "Unused alternative.",
        ]) {
            entry.en = translation.to_owned();
        }
        let (mut terminal, output) = Terminal::scripted(&[]);
        assert!(
            choice(&entries[0], &entries, "2026-12-03", &mut terminal)
                .unwrap()
                .is_none()
        );
        let output = output.text();
        assert!(output.contains("The reference."));
        assert!(output.contains("First alternative."));
        assert!(output.contains("Second alternative."));
        assert!(!output.contains("THE   REFERENCE."));
        assert!(!output.contains("Unused alternative."));
        assert!(output.contains("Choose 1-3"));
        assert!(!output.contains("Reference:"));

        let number = output
            .lines()
            .find_map(|line| line.trim().strip_suffix(". The reference."))
            .expect("number of the reference option");
        let (mut terminal, output) = Terminal::scripted(&[number]);
        assert!(
            choice(&entries[0], &entries, "2026-12-03", &mut terminal)
                .unwrap()
                .is_some()
        );
        assert!(
            output
                .text()
                .contains(&format!("Correct: option {number}."))
        );
        assert!(output.text().contains("Reference: The reference."));
    }

    #[test]
    fn choice_avoids_near_identical_translations() {
        let mut entries: Vec<_> = content::load()
            .expect("embedded content")
            .into_iter()
            .take(3)
            .collect();
        entries[0].en = "Better late than never.".to_owned();
        entries[1].en = "Better late than never at all.".to_owned();
        entries[2].en = "Practice makes perfect.".to_owned();
        let options = choice_options(&entries[0], &entries, "2026-12-11");
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].id, entries[0].id);
        assert_eq!(options[1].id, entries[2].id);
    }

    #[test]
    fn choice_alternatives_vary_with_the_date() {
        let entries: Vec<_> = content::load()
            .expect("embedded content")
            .into_iter()
            .take(10)
            .collect();
        let entry = &entries[0];
        let alternatives: HashSet<String> = (1..=20)
            .flat_map(|day| {
                choice_options(entry, &entries, &format!("2026-12-{day:02}"))
                    .into_iter()
                    .skip(1)
                    .map(|option| option.id.clone())
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(alternatives.len() > 2, "{alternatives:?}");
        let ids = |date: &str| -> Vec<String> {
            choice_options(entry, &entries, date)
                .into_iter()
                .map(|option| option.id.clone())
                .collect()
        };
        assert_eq!(ids("2026-12-01"), ids("2026-12-01"));
    }
}
