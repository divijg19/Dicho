//! Play scripted conversations.

use anyhow::{Result, anyhow};

use crate::conversation::{self, Scenario};
use crate::io::Terminal;
use crate::{daily, history, id};

pub(super) fn run(scenario: Option<&str>, list: bool, terminal: &mut Terminal) -> Result<()> {
    let scenarios = conversation::load()?;
    if list {
        for scenario in &scenarios {
            terminal.line(&format!(
                "  {:<14} {}  ({} turns)",
                scenario.id,
                scenario.title,
                scenario.turns.len()
            ))?;
        }
        return Ok(());
    }
    let chosen = if let Some(wanted) = scenario {
        scenarios
            .iter()
            .find(|scenario| scenario.id == wanted)
            .ok_or_else(|| anyhow!("no scenario with id '{wanted}'"))?
    } else {
        let date = daily::today()?;
        &scenarios[id::index(id::fnv1a(&date), scenarios.len())]
    };
    play(chosen, terminal)
}

fn play(scenario: &Scenario, terminal: &mut Terminal) -> Result<()> {
    terminal.heading(&scenario.title)?;
    terminal.paragraph(&format!("  {}", scenario.setting))?;
    terminal.blank()?;
    let (mut done, mut correct, mut assisted) = (0, 0, 0);
    for turn in &scenario.turns {
        terminal.paragraph(&format!("{}: {}", turn.speaker, turn.line))?;
        terminal.line(&format!("  {}", turn.prompt))?;
        terminal.blank()?;
        let mut hints = 0;
        let answer = loop {
            let Some(answer) = terminal.prompt("Your reply (q to quit, ? for a hint):")? else {
                return finish(done, correct, assisted, false, terminal);
            };
            terminal.blank()?;
            if answer.is_empty() {
                continue;
            }
            if answer == "?" {
                hints += 1;
                terminal.line(&format!(
                    "Hint: {}",
                    turn.hint.as_deref().unwrap_or("Keep it short and simple.")
                ))?;
                continue;
            }
            break answer;
        };
        let matched = conversation::accepts(&answer, &turn.accept);
        if matched {
            terminal.line("Good reply.")?;
        } else {
            terminal.line(&format!("A possible reply: \"{}\"", turn.accept[0]))?;
        }
        terminal.paragraph(&format!("{}: {}", turn.speaker, turn.reply))?;
        terminal.blank()?;
        done += 1;
        if matched && hints > 0 {
            assisted += 1;
        } else if matched {
            correct += 1;
        }
    }
    let detail = format!("{correct}/{done} correct");
    if let Err(error) = history::append(
        history::EventKind::Converse,
        &scenario.id,
        None,
        Some(&detail),
    ) {
        terminal.line(&format!("History was not updated: {error}"))?;
    }
    finish(done, correct, assisted, true, terminal)
}

fn finish(
    done: usize,
    correct: usize,
    assisted: usize,
    complete: bool,
    terminal: &mut Terminal,
) -> Result<()> {
    let closing = if complete {
        "Conversation complete."
    } else {
        "Conversation ended."
    };
    terminal.line(&format!("{closing} {correct}/{done} correct."))?;
    if assisted > 0 {
        terminal.line(&format!("{assisted} answered with a hint."))?;
    }
    Ok(())
}
