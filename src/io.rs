//! Injectable terminal input and output for interactive commands.
//!
//! Production uses stdin and stdout. Tests use scripted lines and a shared
//! buffer so prompts and rendering can be verified without a terminal.
//!
use std::io::{self, IsTerminal, Write};
#[cfg(test)]
use std::rc::Rc;
#[cfg(test)]
use std::{cell::RefCell, collections::VecDeque};

use anyhow::Result;

use crate::config::{ColorPolicy, DisplayPolicy};

const BOLD: &str = "\x1b[1m";
const BOLD_CYAN: &str = "\x1b[1;36m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";
/// Home the cursor and clear the visible screen.
const CLEAR_SCREEN: &str = "\x1b[H\x1b[2J";

/// A source of input lines. End of input is represented by `None`.
pub trait Input {
    fn read_line(&mut self) -> Result<Option<String>>;
}

struct StdinInput;

impl Input for StdinInput {
    fn read_line(&mut self) -> Result<Option<String>> {
        let mut line = String::new();
        let count = io::stdin().read_line(&mut line)?;
        if count == 0 {
            Ok(None)
        } else {
            Ok(Some(line.trim_end_matches(['\r', '\n']).to_owned()))
        }
    }
}

#[cfg(test)]
struct ScriptedInput {
    lines: VecDeque<String>,
}

#[cfg(test)]
impl Input for ScriptedInput {
    fn read_line(&mut self) -> Result<Option<String>> {
        Ok(self.lines.pop_front())
    }
}

/// A byte buffer that can be inspected after rendering.
#[derive(Clone)]
#[cfg(test)]
pub struct SharedBuffer(Rc<RefCell<Vec<u8>>>);

#[cfg(test)]
impl SharedBuffer {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.borrow()).into_owned()
    }
}

#[cfg(test)]
impl Write for SharedBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Wrap text to `width` columns, keeping the first line's indentation.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let indent = text.len() - text.trim_start().len();
    let prefix = " ".repeat(indent);
    let mut lines = Vec::new();
    let mut current = prefix.clone();
    let mut pending = false;
    for word in text.split_whitespace() {
        let length = word.chars().count();
        if pending && current.chars().count() + 1 + length > width {
            lines.push(std::mem::take(&mut current));
            current.clone_from(&prefix);
            pending = false;
        }
        if pending {
            current.push(' ');
        }
        current.push_str(word);
        pending = true;
    }
    lines.push(current);
    lines
}

/// Decide whether the lesson screen can be replaced.
fn use_redraw(display: DisplayPolicy, dumb: bool, terminal: bool) -> bool {
    if dumb || !terminal {
        return false;
    }
    display == DisplayPolicy::Pages
}

/// Decide whether ANSI styling is used. `NO_COLOR` and dumb terminals always
/// win over the configured policy.
fn use_styling(policy: ColorPolicy, no_color: bool, dumb: bool, terminal: bool) -> bool {
    if no_color || dumb {
        return false;
    }
    match policy {
        ColorPolicy::Never => false,
        ColorPolicy::Auto => terminal,
        ColorPolicy::Always => true,
    }
}

/// Terminal IO with optional ANSI styling and paged redrawing.
///
/// A page buffers output until the next prompt. On a capable terminal the
/// buffered page replaces the screen instead of appending to it, so a long
/// session does not flood the scrollback. Piped and scripted output is
/// written directly, unchanged.
pub struct Terminal {
    input: Box<dyn Input>,
    output: Box<dyn Write>,
    styled: bool,
    /// Whether output goes to a terminal whose size can be queried.
    sized: bool,
    page: Page,
}

/// Presentation state shared by paging, progress, and notices.
#[derive(Default)]
struct Page {
    /// Whether the terminal can replace output in place.
    redraw: bool,
    /// Buffered output while a page is active. `None` writes directly.
    buffer: Option<Vec<u8>>,
    /// Activity progress prefixed to headings, as (finished, total).
    progress: Option<(usize, usize)>,
    /// Whether the draft notice was already shown.
    draft_noted: bool,
}

impl Terminal {
    pub fn is_interactive() -> bool {
        io::stdin().is_terminal() && io::stdout().is_terminal()
    }

    pub fn system(policy: ColorPolicy, display: DisplayPolicy) -> Self {
        let dumb = std::env::var("TERM").is_ok_and(|term| term == "dumb");
        let terminal = io::stdout().is_terminal();
        Self {
            input: Box::new(StdinInput),
            output: Box::new(io::stdout()),
            styled: use_styling(
                policy,
                std::env::var_os("NO_COLOR").is_some(),
                dumb,
                terminal,
            ),
            sized: terminal,
            page: Page {
                redraw: use_redraw(display, dumb, Self::is_interactive()),
                ..Page::default()
            },
        }
    }

    /// Build a terminal from scripted lines and capture its output.
    #[cfg(test)]
    pub fn scripted(lines: &[&str]) -> (Self, SharedBuffer) {
        let buffer = SharedBuffer(Rc::new(RefCell::new(Vec::new())));
        let terminal = Self {
            input: Box::new(ScriptedInput {
                lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            }),
            output: Box::new(buffer.clone()),
            styled: false,
            sized: false,
            page: Page::default(),
        };
        (terminal, buffer)
    }

    /// Whether this terminal can replace its own output.
    pub fn can_redraw(&self) -> bool {
        self.page.redraw
    }

    /// Current terminal size as (columns, rows), when output is a terminal.
    pub fn size(&self) -> Option<(usize, usize)> {
        if !self.sized {
            return None;
        }
        terminal_size::terminal_size()
            .map(|(width, height)| (usize::from(width.0), usize::from(height.0)))
    }

    /// Text split to the terminal width, or unchanged when it already fits.
    fn wrapped(&self, text: &str) -> Vec<String> {
        match self.size() {
            Some((width, _)) if width > 2 && text.chars().count() > width => wrap(text, width),
            _ => vec![text.to_owned()],
        }
    }

    /// Write text, wrapping only when it is wider than the terminal.
    pub fn paragraph(&mut self, text: &str) -> Result<()> {
        match self.size() {
            Some((width, _)) if width > 2 && text.chars().count() > width => {
                for line in wrap(text, width) {
                    self.write_line(&line)?;
                }
                Ok(())
            }
            _ => self.write_line(text),
        }
    }

    /// Prefix headings with activity progress until cleared.
    pub fn set_progress(&mut self, progress: Option<(usize, usize)>) {
        self.page.progress = progress;
    }

    /// Allow the draft notice to appear again.
    pub fn reset_draft_notice(&mut self) {
        self.page.draft_noted = false;
    }

    /// Claim the draft notice, returning true only the first time per page.
    pub fn note_draft_once(&mut self) -> bool {
        !std::mem::replace(&mut self.page.draft_noted, true)
    }

    /// Start buffering output into a page.
    ///
    /// Writes accumulate until the next prompt or [`Terminal::end_page`], which
    /// replaces the screen with the buffered page. Does nothing when the
    /// terminal cannot redraw.
    pub fn begin_page(&mut self) {
        if self.page.redraw {
            self.page.buffer = Some(Vec::new());
        }
    }

    /// Flush any buffered page and stop paging.
    pub fn end_page(&mut self) -> Result<()> {
        if self.page.buffer.is_some() {
            self.flush_page()?;
            self.page.buffer = None;
        }
        Ok(())
    }

    /// Draw the buffered page over the previous one.
    ///
    /// An empty page is skipped so ending a session without output leaves the
    /// screen untouched.
    fn flush_page(&mut self) -> Result<()> {
        let Some(buffer) = self.page.buffer.take() else {
            return Ok(());
        };
        // A page taller than the screen would lose its first lines to the
        // clear, so print it like normal output instead.
        let lines = buffer
            .split(|byte| *byte == b'\n')
            .count()
            .saturating_sub(1);
        let fits = self
            .size()
            .is_none_or(|(_, rows)| lines <= rows.saturating_sub(2));
        let written = if buffer.is_empty() {
            Ok(())
        } else if fits {
            self.output
                .write_all(CLEAR_SCREEN.as_bytes())
                .and_then(|()| self.output.write_all(&buffer))
        } else {
            self.output.write_all(&buffer)
        };
        if let Err(error) = written
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }
        self.page.buffer = Some(Vec::new());
        self.reset_draft_notice();
        Ok(())
    }

    fn raw(&mut self, text: &str) -> Result<()> {
        if let Some(buffer) = &mut self.page.buffer {
            buffer.extend_from_slice(text.as_bytes());
            return Ok(());
        }
        if let Err(error) = self.output.write_all(text.as_bytes())
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }
        Ok(())
    }

    fn write_line(&mut self, text: &str) -> Result<()> {
        self.raw(&format!("{text}\n"))
    }

    pub fn line(&mut self, text: &str) -> Result<()> {
        self.write_line(text)
    }

    pub fn blank(&mut self) -> Result<()> {
        self.write_line("")
    }

    pub fn heading(&mut self, text: &str) -> Result<()> {
        let text = match self.page.progress {
            Some((index, total)) => format!("Activity {}/{}: {text}", index + 1, total),
            None => text.to_owned(),
        };
        if self.styled {
            self.write_line(&format!("{BOLD_CYAN}{text}{RESET}"))
        } else {
            self.write_line(&text)
        }
    }

    pub fn emphasis(&mut self, text: &str) -> Result<()> {
        for line in self.wrapped(text) {
            if self.styled {
                self.write_line(&format!("{BOLD}{line}{RESET}"))?;
            } else {
                self.write_line(&line)?;
            }
        }
        Ok(())
    }

    /// Write secondary text, dimmed when styling is enabled.
    pub fn dim(&mut self, text: &str) -> Result<()> {
        for line in self.wrapped(text) {
            if self.styled {
                self.write_line(&format!("{DIM}{line}{RESET}"))?;
            } else {
                self.write_line(&line)?;
            }
        }
        Ok(())
    }

    /// Write a prompt and read one line. Quit words and end of input cancel.
    pub fn prompt(&mut self, label: &str) -> Result<Option<String>> {
        if self.styled {
            self.raw(&format!("{BOLD}{label}{RESET} "))?;
        } else {
            self.raw(&format!("{label} "))?;
        }
        self.flush_page()?;
        if let Err(error) = self.output.flush()
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }

        let Some(line) = self.input.read_line()? else {
            self.blank()?;
            return Ok(None);
        };
        let answer = line.trim();
        if answer.eq_ignore_ascii_case("q") || answer.eq_ignore_ascii_case("quit") || answer == ":q"
        {
            return Ok(None);
        }
        Ok(Some(answer.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled_terminal(lines: &[&str]) -> (Terminal, SharedBuffer) {
        terminal_with(lines, true, false)
    }

    fn redraw_terminal(lines: &[&str]) -> (Terminal, SharedBuffer) {
        terminal_with(lines, false, true)
    }

    fn terminal_with(lines: &[&str], styled: bool, redraw: bool) -> (Terminal, SharedBuffer) {
        let buffer = SharedBuffer(Rc::new(RefCell::new(Vec::new())));
        let terminal = Terminal {
            input: Box::new(ScriptedInput {
                lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            }),
            output: Box::new(buffer.clone()),
            styled,
            sized: false,
            page: Page {
                redraw,
                ..Page::default()
            },
        };
        (terminal, buffer)
    }

    #[test]
    fn a_page_replaces_the_previous_screen() {
        let (mut terminal, buffer) = redraw_terminal(&["uno", "dos"]);
        terminal.begin_page();
        terminal.line("first page").expect("line");
        terminal.prompt("Q:").expect("prompt");
        terminal.line("second page").expect("line");
        terminal.prompt("Q2:").expect("prompt");
        terminal.end_page().expect("end page");

        let text = buffer.text();
        assert_eq!(text.matches("\x1b[H\x1b[2J").count(), 2);
        let last = text.rsplit("\x1b[H\x1b[2J").next().expect("last page");
        assert_eq!(last, "second page\nQ2: ");
    }

    #[test]
    fn an_empty_page_is_not_drawn() {
        let (mut terminal, buffer) = redraw_terminal(&[]);
        terminal.begin_page();
        terminal.end_page().expect("end page");
        assert_eq!(buffer.text(), "");
    }

    #[test]
    fn end_page_draws_buffered_output_without_a_prompt() {
        let (mut terminal, buffer) = redraw_terminal(&[]);
        terminal.begin_page();
        terminal.line("summary").expect("line");
        assert_eq!(buffer.text(), "");
        terminal.end_page().expect("end page");
        assert_eq!(buffer.text(), "\x1b[H\x1b[2Jsummary\n");
    }

    #[test]
    fn heading_includes_activity_progress() {
        let (mut terminal, buffer) = Terminal::scripted(&[]);
        terminal.set_progress(Some((1, 3)));
        terminal
            .heading("Elige · Choose the translation")
            .expect("heading");
        terminal.set_progress(None);
        terminal.heading("Repaso").expect("heading");
        assert_eq!(
            buffer.text(),
            "Activity 2/3: Elige · Choose the translation\nRepaso\n"
        );
    }

    #[test]
    fn draft_notice_is_claimed_once_per_page() {
        let (mut terminal, _) = Terminal::scripted(&[]);
        assert!(terminal.note_draft_once());
        assert!(!terminal.note_draft_once());
        terminal.reset_draft_notice();
        assert!(terminal.note_draft_once());
    }

    #[test]
    fn scripted_terminal_cannot_redraw() {
        let (terminal, _) = Terminal::scripted(&[]);
        assert!(!terminal.can_redraw());
    }

    #[test]
    fn without_redraw_a_page_is_written_directly() {
        let (mut terminal, buffer) = Terminal::scripted(&["uno"]);
        terminal.begin_page();
        terminal.line("first").expect("line");
        terminal.prompt("Q:").expect("prompt");
        terminal.end_page().expect("end page");
        assert_eq!(buffer.text(), "first\nQ: ");
    }

    #[test]
    fn wrapping_keeps_indentation_and_all_words() {
        let text = "  El rápido zorro marrón salta sobre el perro perezoso.";
        let lines = wrap(text, 20);
        assert!(lines.iter().all(|line| line.chars().count() <= 20));
        assert!(lines[0].starts_with("  El"));
        assert!(lines[1..].iter().all(|line| line.starts_with("  ")));
        assert_eq!(
            lines.join(" ").split_whitespace().collect::<Vec<_>>(),
            text.split_whitespace().collect::<Vec<_>>()
        );
    }

    #[test]
    fn broken_pipe_output_is_ignored() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed"))
            }
        }
        let mut terminal = Terminal {
            input: Box::new(ScriptedInput {
                lines: std::collections::VecDeque::new(),
            }),
            output: Box::new(Closed),
            styled: false,
            sized: false,
            page: Page::default(),
        };
        terminal.line("text").expect("broken pipe is ignored");
        assert_eq!(terminal.prompt("Term:").expect("prompt"), None);
    }

    #[test]
    fn prompt_returns_a_trimmed_answer() {
        let (mut terminal, _) = Terminal::scripted(&["  hola  "]);
        assert_eq!(
            terminal.prompt("Term:").expect("prompt"),
            Some("hola".to_owned())
        );
    }

    #[test]
    fn prompt_ends_on_end_of_input() {
        let (mut terminal, buffer) = Terminal::scripted(&[]);
        assert_eq!(terminal.prompt("Term:").expect("prompt"), None);
        assert!(buffer.text().contains("Term:"));
    }

    #[test]
    fn prompt_ends_on_quit_words() {
        for word in ["q", "QUIT", ":q"] {
            let (mut terminal, _) = Terminal::scripted(&[word]);
            assert_eq!(terminal.prompt("Term:").expect("prompt"), None);
        }
    }

    #[test]
    fn scripted_output_is_plain() {
        let (mut terminal, buffer) = Terminal::scripted(&[]);
        terminal.heading("Daily Spanish").expect("heading");
        assert_eq!(buffer.text(), "Daily Spanish\n");
    }

    #[test]
    fn dim_text_is_plain_or_dimmed() {
        let (mut terminal, buffer) = Terminal::scripted(&[]);
        terminal.dim("quiet").expect("dim");
        assert_eq!(buffer.text(), "quiet\n");

        let (mut terminal, buffer) = styled_terminal(&[]);
        terminal.dim("quiet").expect("dim");
        assert!(buffer.text().contains(DIM));
        assert!(buffer.text().contains(RESET));
    }

    #[test]
    fn styled_heading_uses_ansi() {
        let (mut terminal, buffer) = styled_terminal(&[]);
        terminal.heading("Daily Spanish").expect("heading");
        assert!(buffer.text().contains(BOLD_CYAN));
        assert!(buffer.text().contains(RESET));
    }

    #[test]
    fn styled_prompt_uses_bold() {
        let (mut terminal, buffer) = styled_terminal(&["hola"]);
        assert_eq!(
            terminal.prompt("Term:").expect("prompt"),
            Some("hola".to_owned())
        );
        assert!(buffer.text().contains(BOLD));
    }

    #[test]
    fn display_policy_can_disable_redrawing() {
        assert!(use_redraw(DisplayPolicy::Pages, false, true));
        assert!(!use_redraw(DisplayPolicy::Scroll, false, true));
        assert!(!use_redraw(DisplayPolicy::Pages, true, true));
        assert!(!use_redraw(DisplayPolicy::Pages, false, false));
    }

    #[test]
    fn styling_policy_precedence() {
        assert!(use_styling(ColorPolicy::Auto, false, false, true));
        assert!(!use_styling(ColorPolicy::Auto, false, false, false));
        assert!(use_styling(ColorPolicy::Always, false, false, false));
        assert!(!use_styling(ColorPolicy::Never, false, false, true));
        assert!(!use_styling(ColorPolicy::Always, true, false, true));
        assert!(!use_styling(ColorPolicy::Always, false, true, true));
    }
}
