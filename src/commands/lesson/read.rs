//! The reading step.

use super::*;

pub(super) fn read(entry: &Entry, terminal: &mut Terminal) -> Result<bool> {
    let show = |terminal: &mut Terminal| {
        display::print_reading(
            terminal,
            entry,
            presentation::activity_label(LessonMode::Read),
        )?;
        terminal.blank()
    };
    show(terminal)?;
    while let Some(answer) = terminal.prompt("Press Enter to finish (q to quit):")? {
        terminal.blank()?;
        if answer.is_empty() {
            return Ok(true);
        }
        if terminal.can_redraw() {
            show(terminal)?;
        }
        terminal.line("Press Enter to finish, or q to quit.")?;
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_requires_enter_to_complete() {
        let entries = content::load().expect("embedded content");
        let (mut terminal, output) = Terminal::scripted(&["later", ""]);
        assert!(read(&entries[0], &mut terminal).expect("read lesson"));
        let output = output.text();
        assert!(output.contains(&entries[0].es));
        assert!(output.contains(&entries[0].en));
        assert!(output.contains("Translation status: draft"));
        assert_eq!(
            output.matches("Press Enter to finish (q to quit)").count(),
            2
        );
    }
}
