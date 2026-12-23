//! Command dispatch and shared command helpers.

mod accent;
mod analyze;
mod chat;
mod converse;
mod doctor;
mod entries;
mod explore;
mod history;
mod lesson;
mod next;
#[cfg(unix)]
mod tui;
mod vocabulary;

use std::path::Path;

use anyhow::{Result, anyhow, bail};

use crate::cli::{Command, Deck, VocabCommand};
use crate::content::{self, Entry};
use crate::io::Terminal;
use crate::{saved, storage, vocab};

pub use lesson::Defaults;

#[allow(clippy::too_many_lines)]
pub fn run(
    command: Option<Command>,
    source: Option<&Path>,
    defaults: lesson::Defaults,
    terminal: &mut Terminal,
) -> Result<()> {
    let load = || match source {
        Some(path) => content::load_from(path),
        None => content::load(),
    };

    match command {
        None if Terminal::is_interactive() => {
            let collection = load()?;
            lesson::run(
                source,
                &collection,
                &collection,
                terminal,
                lesson::Options {
                    is_bare: true,
                    mode: None,
                    restart: false,
                    practice: false,
                    default_mode: defaults.mode,
                    default_theme: defaults.theme,
                    default_direction: defaults.direction,
                    direction: None,
                    explicit_pool: false,
                    theme: None,
                },
            )
        }
        None => entries::encounter(&load()?, source, terminal, false),
        Some(Command::Lesson { status: true, .. }) => lesson::status(source, terminal),
        Some(Command::Lesson {
            mode,
            restart,
            practice,
            entry,
            from,
            direction,
            theme,
            ..
        }) => {
            let collection = load()?;
            let pool = lesson_entries(&collection, entry.as_deref(), from)?;
            let explicit_pool = entry.is_some() || from.is_some();
            lesson::run(
                source,
                &collection,
                &pool,
                terminal,
                lesson::Options {
                    is_bare: false,
                    mode,
                    restart,
                    practice,
                    default_mode: defaults.mode,
                    default_theme: defaults.theme,
                    default_direction: defaults.direction,
                    direction,
                    explicit_pool,
                    theme,
                },
            )
        }
        Some(Command::Vocab { command }) => run_vocab(command, source, load, terminal),
        Some(Command::Review {
            days,
            limit,
            mode,
            list,
            cards,
            forget,
            from,
        }) => run_review(
            lesson::ReviewOptions {
                days,
                limit,
                mode: mode.map(Into::into),
                list,
                cards,
                forget,
                from,
                direction: defaults.direction,
            },
            source,
            load,
            terminal,
        ),
        Some(Command::Accent { entry, limit }) => {
            accent::run(&load()?, entry.as_deref(), limit, terminal)
        }
        Some(Command::Analyze { text }) => {
            // Only a single token can be an entry id; free text needs no collection.
            let collection = if text.len() == 1 { load()? } else { Vec::new() };
            analyze::run(&collection, &text.join(" "), terminal)
        }
        Some(Command::Next) => next::run(source, terminal),
        Some(Command::Completions { shell }) => {
            use clap::CommandFactory;
            use std::io::Write;
            // Buffer first so a closed pipe ends quietly, like every other command.
            let mut output = Vec::new();
            clap_complete::generate(shell, &mut crate::cli::Cli::command(), "dicho", &mut output);
            if let Err(error) = std::io::stdout().write_all(&output)
                && error.kind() != std::io::ErrorKind::BrokenPipe
            {
                return Err(error.into());
            }
            Ok(())
        }
        Some(Command::Tui) => {
            #[cfg(unix)]
            let result = tui::run(&load()?, source);
            #[cfg(not(unix))]
            let result = Err(anyhow!("the full-screen browser needs a Unix terminal"));
            result
        }
        Some(Command::Chat { entry }) => chat::run(entry.as_deref(), load, terminal),
        Some(Command::Converse { scenario, list }) => {
            converse::run(scenario.as_deref(), list, terminal)
        }
        Some(Command::Doctor) => doctor::run(source, load, terminal),
        Some(Command::Config) => show_config(terminal),
        Some(Command::History {
            limit,
            kind,
            entry,
            since,
            stats,
        }) => history::show_history(
            limit,
            kind,
            entry.as_deref(),
            since.as_deref(),
            source,
            stats,
            terminal,
        ),
        Some(Command::Unsave { id }) => entries::unsave(&id, source, terminal),
        Some(command) => entries::run(command, &load()?, source, terminal),
    }
}

/// Review missed lesson work or a personal deck.
fn run_review(
    options: lesson::ReviewOptions,
    source: Option<&Path>,
    load: impl Fn() -> Result<Vec<Entry>>,
    terminal: &mut Terminal,
) -> Result<()> {
    let collection = load()?;
    let pool = lesson_entries(&collection, None, options.from)?;
    lesson::review(options, &collection, &pool, source, terminal)
}

/// Load content only for vocabulary commands that look entries up.
fn run_vocab(
    command: VocabCommand,
    source: Option<&Path>,
    load: impl Fn() -> Result<Vec<Entry>>,
    terminal: &mut Terminal,
) -> Result<()> {
    let needs_collection = match &command {
        VocabCommand::Add {
            entry_ids,
            from_entry,
            ..
        } => !entry_ids.is_empty() || from_entry.is_some(),
        VocabCommand::Edit { add_entries, .. } => !add_entries.is_empty(),
        VocabCommand::Clean => true,
        VocabCommand::List { .. }
        | VocabCommand::Search { .. }
        | VocabCommand::Show { .. }
        | VocabCommand::Practice { .. }
        | VocabCommand::Remove { .. }
        | VocabCommand::Save { .. }
        | VocabCommand::Unsave { .. } => false,
    };
    let entries = if needs_collection {
        load()?
    } else {
        Vec::new()
    };
    vocabulary::run(command, &entries, source, terminal)
}

/// Restrict a new lesson to a chosen entry or personal deck.
fn lesson_entries(
    entries: &[Entry],
    entry: Option<&str>,
    from: Option<Deck>,
) -> Result<Vec<Entry>> {
    if let Some(id) = entry {
        return Ok(vec![find_entry(entries, id)?.clone()]);
    }
    let Some(deck) = from else {
        return Ok(entries.to_vec());
    };
    let ids: Vec<String> = match deck {
        Deck::Saved => saved::Store::new(saved::Store::default_path()?).load()?,
        Deck::Vocab => vocab::VocabStore::new(vocab::VocabStore::default_path()?)
            .load()?
            .into_iter()
            .flat_map(|item| item.linked_ids().map(str::to_owned).collect::<Vec<_>>())
            .collect(),
    };
    let found: Vec<Entry> = entries
        .iter()
        .filter(|entry| ids.contains(&entry.id))
        .cloned()
        .collect();
    if found.is_empty() {
        bail!(match deck {
            Deck::Saved if ids.is_empty() => {
                "no saved entries; save one with 'dicho save <id>'"
            }
            Deck::Saved => {
                "saved entries are not in this collection; check '--source' or save an entry from it"
            }
            Deck::Vocab if ids.is_empty() => {
                "no vocabulary items are linked to curated entries; link one with 'dicho vocab add <term> --meaning <text> --entry <id>', or practise your own terms with 'dicho vocab practice'"
            }
            Deck::Vocab => {
                "vocabulary links do not match this collection; check '--source' or link an entry with 'dicho vocab edit <id> --add-entry <entry>'"
            }
        });
    }
    Ok(found)
}

fn show_config(terminal: &mut Terminal) -> Result<()> {
    let path = crate::config::Config::path()?;
    let config = crate::config::Config::from_path(&path)?;
    let created = if path.exists() { "" } else { " (not created)" };
    let mut setting = |label: &str, value: String| -> Result<()> {
        terminal.line(&format!("{label:<14}{value}"))
    };
    setting("Config:", format!("{}{created}", path.display()))?;
    setting("Data:", storage::data_dir()?.display().to_string())?;
    setting("Color:", config.color.name().to_owned())?;
    setting("Display:", config.display.name().to_owned())?;
    setting(
        "Source:",
        config
            .source
            .as_ref()
            .map_or_else(|| "embedded".to_owned(), |path| path.display().to_string()),
    )?;
    setting(
        "Lesson mode:",
        config
            .lesson_mode
            .map_or("read (default)", crate::lesson_state::LessonMode::name)
            .to_owned(),
    )?;
    setting(
        "Lesson theme:",
        config
            .lesson_theme
            .map_or("daily (default)", crate::lesson_state::LessonTheme::name)
            .to_owned(),
    )?;
    setting(
        "Direction:",
        config
            .direction
            .map_or("en-es (default)", crate::lesson_state::Direction::name)
            .to_owned(),
    )
}

fn find_entry<'a>(entries: &'a [Entry], id: &str) -> Result<&'a Entry> {
    entries
        .iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| anyhow!("no entry with id '{id}'"))
}

fn print_lines(terminal: &mut Terminal, lines: impl IntoIterator<Item = String>) -> Result<()> {
    for line in lines {
        // Wraps only when output is a terminal of known width.
        terminal.paragraph(&line)?;
    }
    Ok(())
}
