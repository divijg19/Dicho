use super::*;

pub(super) fn order(entry: &Entry, date: &str, terminal: &mut Terminal) -> Result<Option<Outcome>> {
    let tokens: Vec<&str> = word_spans(&entry.es).map(|(_, word)| word).collect();
    if tokens.len() < 2 {
        return Ok(read_fallback(
            entry,
            terminal,
            "This entry is too short to reorder. Starting a read activity.",
        )?
        .then_some(Outcome::Done));
    }
    let shuffled = shuffled_order(tokens.len(), &format!("{date}:{}", entry.id));

    let show = |terminal: &mut Terminal| {
        begin_activity(terminal, presentation::activity_label(LessonMode::Order))?;
        terminal.line("Put the words back in order.")?;
        terminal.blank()?;
        for (position, index) in shuffled.iter().enumerate() {
            terminal.line(&format!("  {}. {}", position + 1, tokens[*index]))?;
        }
        draft_notice(terminal, entry)?;
        terminal.blank()
    };
    show(terminal)?;

    loop {
        let Some(answer) = terminal.prompt("Enter the word numbers in order (q to quit):")? else {
            return Ok(None);
        };
        terminal.blank()?;
        let Some(selection) = parse_order(&answer, tokens.len()) else {
            if terminal.can_redraw() {
                show(terminal)?;
            }
            terminal.line(&format!(
                "Enter each number from 1 to {} exactly once.",
                tokens.len()
            ))?;
            continue;
        };
        let chosen: Vec<String> = selection
            .iter()
            .map(|position| answer_key(tokens[shuffled[*position]]))
            .collect();
        let expected: Vec<String> = tokens.iter().map(|token| answer_key(token)).collect();
        let matched = chosen == expected;
        if matched {
            terminal.line("Your order matches the reference.")?;
        } else {
            terminal.line("Your order differs from the reference.")?;
        }
        reveal(terminal, &entry.es)?;
        return Ok(Some(if matched {
            Outcome::Correct
        } else {
            Outcome::Incorrect
        }));
    }
}

/// Parse a complete permutation of 1..=len into zero-based positions.
fn parse_order(answer: &str, len: usize) -> Option<Vec<usize>> {
    let numbers: Vec<usize> = answer
        .split_whitespace()
        .map(|part| {
            part.parse::<usize>()
                .ok()
                .filter(|number| (1..=len).contains(number))
                .map(|number| number - 1)
        })
        .collect::<Option<_>>()?;
    if numbers.len() != len {
        return None;
    }
    let unique: HashSet<&usize> = numbers.iter().collect();
    (unique.len() == len).then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_order_accepts_only_complete_permutations() {
        assert_eq!(parse_order("2 1 3", 3), Some(vec![1, 0, 2]));
        assert_eq!(parse_order("1 1 3", 3), None);
        assert_eq!(parse_order("1 2", 3), None);
        assert_eq!(parse_order("1 2 4", 3), None);
        assert_eq!(parse_order("a 1 2", 3), None);
    }

    #[test]
    fn order_reprompts_on_incomplete_input_and_reveals_the_reference() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "Uno dos tres.".to_owned();
        let shuffled = shuffled_order(3, &format!("2026-12-11:{}", entry.id));
        let answer: Vec<String> = (0..3)
            .map(|original| {
                (shuffled
                    .iter()
                    .position(|index| *index == original)
                    .expect("position")
                    + 1)
                .to_string()
            })
            .collect();
        let answer = answer.join(" ");

        let (mut terminal, output) = Terminal::scripted(&["1", &answer]);
        assert_eq!(
            order(&entry, "2026-12-11", &mut terminal).expect("order lesson"),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("Enter each number from 1 to 3 exactly once."));
        assert!(output.contains("Your order matches the reference."));
        assert!(output.contains("Reference: Uno dos tres."));

        let (mut terminal, output) = Terminal::scripted(&["1 2 3"]);
        assert_eq!(
            order(&entry, "2026-12-11", &mut terminal).expect("order lesson"),
            Some(Outcome::Incorrect)
        );
        assert!(
            output
                .text()
                .contains("Your order differs from the reference.")
        );
    }
}
