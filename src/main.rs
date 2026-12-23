//! `dicho`: a local-first Spanish companion for the terminal.
//!
//! [`commands`] owns every command, [`cli`] defines the command surface and
//! [`io`] owns terminal interaction. See `docs/ARCHITECTURE.md` for the map.

#![warn(missing_docs)]
mod browse;
mod cli;
mod commands;
mod config;
mod content;
mod conversation;
mod daily;
mod daily_state;
mod display;
mod filter;
mod history;
mod id;
mod io;
mod lesson_state;
mod review;
mod saved;
mod search;
mod spanish;
mod storage;
mod vocab;

use anyhow::Result;
use clap::Parser;
use cli::Cli;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = config::Config::load()?;
    let color = config.color;
    let source = cli.source.or(config.source);
    let mut terminal = io::Terminal::system(color, config.display);

    commands::run(
        cli.command,
        source.as_deref(),
        commands::Defaults {
            mode: config.lesson_mode,
            theme: config.lesson_theme,
            direction: config.direction,
        },
        &mut terminal,
    )
}
