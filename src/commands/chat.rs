//! Free conversation through a user-configured model command.

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::content::Entry;
use crate::io::Terminal;

/// Environment variable holding the command that answers.
const COMMAND: &str = "DICHO_CHAT_COMMAND";

const PREAMBLE: &str = "\
You are a Spanish conversation partner for a learner.
Reply in Spanish in one or two short sentences.
If the learner makes a serious mistake, repeat their sentence correctly before answering.
";

pub(super) fn run(
    entry: Option<&str>,
    load: impl Fn() -> Result<Vec<Entry>>,
    terminal: &mut Terminal,
) -> Result<()> {
    let Ok(command) = std::env::var(COMMAND) else {
        bail!("set {COMMAND} to a model command, for example: export {COMMAND}=\"llm -m gpt-4o\"");
    };
    if command.trim().is_empty() {
        bail!("{COMMAND} is empty");
    }
    let context = if let Some(id) = entry {
        let entries = load()?;
        let entry = super::find_entry(&entries, id)?;
        let vocabulary: Vec<String> = entry
            .vocabulary
            .iter()
            .map(|item| format!("{} ({})", item.term, item.meaning))
            .collect();
        format!(
            "\nEntry under study: \"{}\" ({})\nVocabulary: {}\n",
            entry.es,
            entry.en,
            vocabulary.join(", ")
        )
    } else {
        String::new()
    };

    terminal.paragraph("Chat in Spanish. Replies come from your configured command; q quits.")?;
    terminal.blank()?;
    let mut history: Vec<String> = Vec::new();
    while let Some(line) = terminal.prompt("You:")? {
        if line.is_empty() {
            continue;
        }
        history.push(format!("User: {line}"));
        let prompt = format!("{PREAMBLE}{context}\n{}", history.join("\n"));
        match ask(&command, &prompt) {
            Ok(reply) => {
                let reply = reply.trim();
                terminal.paragraph(&format!("Reply: {reply}"))?;
                history.push(format!("Assistant: {reply}"));
            }
            Err(error) => terminal.line(&format!("The chat command failed: {error:#}"))?,
        }
        // Keep the prompt bounded.
        if history.len() > 12 {
            history.drain(..2);
        }
        terminal.blank()?;
    }
    Ok(())
}

/// Run the configured command with the prompt on stdin.
fn ask(command: &str, prompt: &str) -> Result<String> {
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot start {command}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        if let Err(error) = stdin.write_all(prompt.as_bytes())
            && error.kind() != std::io::ErrorKind::BrokenPipe
        {
            return Err(error).context("writing to chat command");
        }
    }
    let output = child.wait_with_output()?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
