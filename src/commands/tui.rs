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

fn read_byte(input: &mut impl Read) -> std::io::Result<u8> {
    let mut byte = [0_u8; 1];
    input.read_exact(&mut byte)?;
    Ok(byte[0])
}

/// Decode one typed UTF-8 character, keeping incomplete bytes for later.
fn decode(pending: &mut Vec<u8>, byte: u8) -> Option<char> {
    pending.push(byte);
    match std::str::from_utf8(pending) {
        Ok(text) => {
            let character = text.chars().next();
            pending.clear();
            character
        }
        Err(_) if pending.len() < 4 => None,
        Err(_) => {
            pending.clear();
            None
        }
    }
}

/// Entry positions matching a filter, in collection order.
fn matching(entries: &[Entry], query: Option<&str>) -> Vec<usize> {
    let Some(query) = query else {
        return (0..entries.len()).collect();
    };
    let parsed = crate::search::Query::parse(query, false);
    if parsed.is_empty() {
        return (0..entries.len()).collect();
    }
    let index = crate::search::SearchIndex::new(entries);
    (0..entries.len())
        .filter(|position| index.matches(*position, &parsed))
        .collect()
}

#[allow(clippy::too_many_lines)]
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
    let mut query: Option<String> = None;
    let mut typing: Option<String> = None;
    let mut pending: Vec<u8> = Vec::new();
    let mut visible: Vec<usize> = (0..entries.len()).collect();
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
            None => list_lines(
                entries,
                &visible,
                selected,
                offset,
                rows,
                width,
                query.as_deref(),
                typing.as_deref(),
            ),
        };
        draw(&mut output, &lines, width)?;
        let byte = read_byte(&mut input)?;
        if let Some(buffer) = &mut typing {
            match byte {
                b'\r' | b'\n' => {
                    let text = typing.take().unwrap_or_default();
                    query = (!text.trim().is_empty()).then_some(text);
                    visible = matching(entries, query.as_deref());
                    selected = 0;
                    offset = 0;
                }
                0x1b => typing = None,
                0x7f | 0x08 => {
                    buffer.pop();
                }
                other if other >= 0x20 => {
                    if let Some(character) = decode(&mut pending, other) {
                        buffer.push(character);
                    }
                }
                _ => {}
            }
            continue;
        }
        match byte {
            b'q' => break,
            b'/' => {
                typing = Some(query.clone().unwrap_or_default());
                pending.clear();
            }
            b'b' | 0x7f | 0x08 => {
                if detail.is_some() {
                    detail = None;
                } else if query.is_some() {
                    query = None;
                    visible = (0..entries.len()).collect();
                    selected = 0;
                    offset = 0;
                } else {
                    break;
                }
            }
            b'\r' | b'\n' => {
                if detail.is_none() && !visible.is_empty() {
                    detail = Some((visible[selected], 0));
                }
            }
            b'j' => {
                if let Some((_, scroll)) = &mut detail {
                    *scroll += 1;
                } else if selected + 1 < visible.len() {
                    selected += 1;
                    if selected >= offset + rows {
                        offset += 1;
                    }
                }
            }
            b'k' => {
                if let Some((_, scroll)) = &mut detail {
                    *scroll = scroll.saturating_sub(1);
                } else {
                    selected = selected.saturating_sub(1);
                    offset = offset.min(selected);
                }
            }
            b'g' => {
                selected = 0;
                offset = 0;
            }
            b'G' => {
                selected = visible.len().saturating_sub(1);
                offset = visible.len().saturating_sub(rows);
            }
            _ => {}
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

#[allow(clippy::too_many_arguments)]
fn list_lines(
    entries: &[Entry],
    visible: &[usize],
    selected: usize,
    offset: usize,
    rows: usize,
    width: usize,
    query: Option<&str>,
    typing: Option<&str>,
) -> Vec<String> {
    let filter = match (typing, query) {
        (Some(text), _) => format!(" · filter: /{text}"),
        (None, Some(text)) => format!(" · filter: {text}"),
        (None, None) => String::new(),
    };
    let position = if visible.is_empty() { 0 } else { selected + 1 };
    let mut lines = vec![fit(
        &format!(
            "dicho · {} entries{filter} · {position}/{}",
            entries.len(),
            visible.len()
        ),
        width,
    )];
    if visible.is_empty() {
        lines.push(fit("No matches. / edits, b clears.", width));
    }
    for (index, position) in visible.iter().enumerate().skip(offset).take(rows) {
        let entry = &entries[*position];
        let marker = if index == selected { ">" } else { " " };
        lines.push(fit(&format!("{marker} {}  {}", entry.id, entry.es), width));
    }
    lines.push(fit(
        if typing.is_some() {
            "Enter apply · Esc cancel"
        } else {
            "j/k move · / search · Enter read · q quit"
        },
        width,
    ));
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
