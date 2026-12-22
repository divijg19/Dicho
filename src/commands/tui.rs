//! A small optional full-screen browser built from ANSI control and raw mode.

use std::io::{Read, Write};

use anyhow::{Context, Result, bail};

use crate::content::Entry;
use crate::io::{self, wrap};

/// Raw terminal mode, restored when dropped.
struct RawMode {
    original: rustix::termios::Termios,
}

impl RawMode {
    fn enter() -> Result<Self> {
        let stdin = std::io::stdin();
        let original =
            rustix::termios::tcgetattr(&stdin).context("cannot read terminal settings")?;
        let mut raw = original.clone();
        raw.make_raw();
        rustix::termios::tcsetattr(&stdin, rustix::termios::OptionalActions::Now, &raw)
            .context("cannot switch the terminal to raw mode")?;
        Ok(Self { original })
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let stdin = std::io::stdin();
        let _ = rustix::termios::tcsetattr(
            &stdin,
            rustix::termios::OptionalActions::Now,
            &self.original,
        );
    }
}

/// The alternate screen, left when dropped.
struct Screen;

impl Screen {
    fn enter(output: &mut impl Write) -> std::io::Result<Self> {
        write!(output, "\x1b[?1049h\x1b[H\x1b[2J")?;
        output.flush()?;
        Ok(Self)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let mut output = std::io::stdout();
        let _ = write!(output, "\x1b[?1049l");
        let _ = output.flush();
    }
}

enum Key {
    Up,
    Down,
    Enter,
    Back,
    Home,
    End,
    Quit,
    Other,
}

fn read_key(input: &mut impl Read) -> std::io::Result<Key> {
    let mut byte = [0_u8; 1];
    input.read_exact(&mut byte)?;
    Ok(match byte[0] {
        b'k' => Key::Up,
        b'j' => Key::Down,
        b'\r' | b'\n' => Key::Enter,
        b'b' | 0x7f | 0x08 => Key::Back,
        b'g' => Key::Home,
        b'G' => Key::End,
        b'q' => Key::Quit,
        _ => Key::Other,
    })
}

pub(super) fn run(entries: &[Entry]) -> Result<()> {
    if !io::Terminal::is_interactive() {
        bail!("the full-screen browser needs interactive input and output");
    }
    if entries.is_empty() {
        bail!("the collection is empty");
    }
    let size = || {
        let (width, height) = terminal_size::terminal_size().map_or((80, 24), |(width, height)| {
            (usize::from(width.0), usize::from(height.0))
        });
        (width.max(20), height.max(6))
    };

    let _raw = RawMode::enter()?;
    let mut output = std::io::stdout();
    let _screen = Screen::enter(&mut output)?;
    let mut input = std::io::stdin().lock();
    let (mut selected, mut offset) = (0, 0);
    let mut detail: Option<(usize, usize)> = None;
    loop {
        // Re-read the size so a resize between keys is honoured.
        let (width, height) = size();
        let rows = height - 2;
        if selected >= offset + rows {
            offset = selected + 1 - rows;
        }
        let lines = match detail {
            Some((index, scroll)) => detail_lines(&entries[index], scroll, rows, width),
            None => list_lines(entries, selected, offset, rows, width),
        };
        draw(&mut output, &lines, width)?;
        match read_key(&mut input)? {
            Key::Quit => break,
            Key::Back => match detail {
                Some(_) => detail = None,
                None => break,
            },
            Key::Enter => {
                if detail.is_none() {
                    detail = Some((selected, 0));
                }
            }
            Key::Down => {
                if let Some((_, scroll)) = &mut detail {
                    *scroll += 1;
                } else {
                    selected = (selected + 1).min(entries.len() - 1);
                    if selected >= offset + rows {
                        offset += 1;
                    }
                }
            }
            Key::Up => {
                if let Some((_, scroll)) = &mut detail {
                    *scroll = scroll.saturating_sub(1);
                } else {
                    selected = selected.saturating_sub(1);
                    offset = offset.min(selected);
                }
            }
            Key::Home => {
                selected = 0;
                offset = 0;
            }
            Key::End => {
                selected = entries.len() - 1;
                offset = entries.len().saturating_sub(rows);
            }
            Key::Other => {}
        }
    }
    Ok(())
}

fn draw(output: &mut impl Write, lines: &[String], width: usize) -> std::io::Result<()> {
    write!(output, "\x1b[H")?;
    for line in lines {
        write!(output, "{}\x1b[K\r\n", fit(line, width))?;
    }
    write!(output, "\x1b[J")?;
    output.flush()
}

/// Truncate to the terminal width with an ellipsis.
fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let mut fitted: String = text.chars().take(width.saturating_sub(1)).collect();
    fitted.push('…');
    fitted
}

fn list_lines(
    entries: &[Entry],
    selected: usize,
    offset: usize,
    rows: usize,
    width: usize,
) -> Vec<String> {
    let mut lines = vec![fit(
        &format!(
            "dicho · {} entries · {}/{}",
            entries.len(),
            selected + 1,
            entries.len()
        ),
        width,
    )];
    for (index, entry) in entries.iter().enumerate().skip(offset).take(rows) {
        let marker = if index == selected { ">" } else { " " };
        lines.push(fit(&format!("{marker} {}  {}", entry.id, entry.es), width));
    }
    lines.push(fit("j/k move · g/G ends · Enter read · q quit", width));
    lines
}

fn detail_lines(entry: &Entry, scroll: usize, rows: usize, width: usize) -> Vec<String> {
    let mut body = Vec::new();
    for text in [entry.es.as_str(), entry.en.as_str()] {
        body.extend(wrap(&format!("  {text}"), width));
    }
    body.push(String::new());
    body.push(format!("  Category: {}", entry.category.as_str()));
    if !entry.vocabulary.is_empty() {
        body.push(String::new());
        body.push("  Vocabulary:".to_owned());
        for item in &entry.vocabulary {
            let mut line = format!("    {} ({})", item.term, item.meaning);
            let grammar = item.grammar();
            if !grammar.is_empty() {
                line.push_str("  ");
                line.push_str(&grammar.join(" · "));
            }
            body.extend(wrap(&line, width));
        }
    }
    body.push(String::new());
    body.push(format!("  Source: {}", entry.source));
    body.push(format!("  Tags: {}", entry.tags.join(", ")));

    let mut lines = vec![fit(&format!("dicho · {}", entry.id), width)];
    for line in body.iter().skip(scroll).take(rows) {
        lines.push(fit(line, width));
    }
    lines.push(fit("j/k scroll · b back · q quit", width));
    lines
}
