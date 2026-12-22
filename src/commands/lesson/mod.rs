//! Lesson entry point, options and activity dispatch.

// Activity modules deliberately share their parent's imports.
#![allow(clippy::wildcard_imports)]

use std::{collections::HashSet, path::Path};

use anyhow::{Result, bail};

#[cfg(test)]
use crate::content;
use crate::content::{Entry, TranslationStatus};
use crate::display::draft_notice;
use crate::io::Terminal;
use crate::lesson_state::Direction;
use crate::lesson_state::{
    Lesson, LessonMode, LessonStore, LessonTheme, Outcome, WeakActivity, session_plan,
};
use crate::{daily, display, history, id, search, storage};

use super::entries;

/// Lesson preferences from configuration, below explicit flags and saved lessons.
#[derive(Clone, Copy, Default)]
pub struct Defaults {
    pub mode: Option<LessonMode>,
    pub theme: Option<LessonTheme>,
    pub direction: Option<Direction>,
}

/// How a review invocation should behave.
#[derive(Clone, Default)]
pub(super) struct ReviewOptions {
    pub days: u32,
    pub limit: usize,
    pub mode: Option<LessonMode>,
    pub list: bool,
    pub cards: bool,
    pub forget: Option<String>,
    pub from: Option<crate::cli::Deck>,
    pub direction: Option<Direction>,
}

/// How a lesson invocation should behave.
#[derive(Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Options {
    /// Bare `dicho` invocation without an explicit command.
    pub is_bare: bool,
    pub mode: Option<LessonMode>,
    pub restart: bool,
    pub practice: bool,
    /// Mode from configuration for new lessons.
    pub default_mode: Option<LessonMode>,
    /// Theme from configuration for new lessons.
    pub default_theme: Option<LessonTheme>,
    /// Direction from configuration for new lessons.
    pub default_direction: Option<Direction>,
    /// Prompt language for recall and cloze, if requested explicitly.
    pub direction: Option<Direction>,
    /// Whether an entry or deck was requested explicitly.
    pub explicit_pool: bool,
    /// Activity mix for a mixed session.
    pub theme: Option<LessonTheme>,
}

mod choice;
mod cloze;
mod coach;
mod guess;
mod matching;
mod order;
mod presentation;
mod read;
mod recall;
mod session;
mod vocabulary;

use coach::*;
use session::*;

pub(super) use presentation::activity_label;
pub(super) use session::{review, status};
pub(super) use vocabulary::hinted_gloss;

pub(super) fn run(
    source: Option<&Path>,
    entries: &[Entry],
    pool: &[Entry],
    terminal: &mut Terminal,
    options: Options,
) -> Result<()> {
    // Interactive sessions replace the screen on each prompt; piped output
    // keeps appending exactly as before.
    let paged = terminal.can_redraw();
    if paged {
        terminal.begin_page();
    }
    let result = run_session(source, entries, pool, terminal, options);
    let ended = if paged { terminal.end_page() } else { Ok(()) };
    // Keep the session's own error if both failed.
    result.and(ended)
}
