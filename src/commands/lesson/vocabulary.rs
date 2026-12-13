use super::*;

pub(super) fn vocabulary(entry: &Entry, terminal: &mut Terminal) -> Result<Option<Outcome>> {
    let Some(featured) = entry
        .vocabulary
        .first()
        .filter(|item| !item.term.trim().is_empty() && !item.meaning.trim().is_empty())
    else {
        return Ok(read_fallback(
            entry,
            terminal,
            "This entry has no usable featured vocabulary. Starting a read activity.",
        )?
        .then_some(Outcome::Done));
    };

    begin_activity(terminal, "Daily Spanish vocabulary")?;
    terminal.line(&format!("  {}", entry.es))?;
    terminal.line(&format!("  Featured term: {}", featured.term))?;
    draft_notice(terminal, entry)?;
    terminal.blank()?;

    let Some(answer) =
        nonblank_answer(terminal, "What does the term mean in English? (q to quit):")?
    else {
        return Ok(None);
    };
    let outcome = answer_feedback(terminal, &answer, &featured.meaning)?;
    reveal(terminal, &featured.meaning)?;
    Ok(Some(outcome))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulary_without_a_featured_term_falls_back_to_read() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary.clear();
        let (mut terminal, output) = Terminal::scripted(&[""]);
        assert_eq!(
            vocabulary(&entry, &mut terminal).expect("read fallback"),
            Some(Outcome::Done)
        );
        let output = output.text();
        assert!(output.contains("no usable featured vocabulary"));
        assert!(output.contains("Press Enter to finish"));
        assert!(output.contains(&entry.en));
    }
}
