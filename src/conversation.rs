//! Conversational scenarios played from the terminal.

use std::sync::OnceLock;

use anyhow::{Result, anyhow, bail};
use serde::Deserialize;

const RAW: &str = include_str!("../data/scenarios/conversations.jsonl");

#[derive(Debug, Clone, Deserialize)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    pub setting: String,
    pub turns: Vec<Turn>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Turn {
    pub speaker: String,
    pub line: String,
    /// What the learner is asked to do in English.
    pub prompt: String,
    /// Replies that count: every word of one phrase must appear.
    pub accept: Vec<String>,
    pub hint: Option<String>,
    /// The other speaker's answer, shown after the attempt.
    pub reply: String,
}

/// Load and check the embedded scenarios.
pub fn load() -> Result<Vec<Scenario>> {
    static SCENARIOS: OnceLock<Vec<Scenario>> = OnceLock::new();
    if let Some(scenarios) = SCENARIOS.get() {
        return Ok(scenarios.clone());
    }
    let parsed = parse()?;
    Ok(SCENARIOS.get_or_init(|| parsed).clone())
}

fn parse() -> Result<Vec<Scenario>> {
    let mut scenarios = Vec::new();
    for (number, line) in RAW.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let scenario: Scenario = serde_json::from_str(line)
            .map_err(|error| anyhow!("invalid scenario on line {}: {error}", number + 1))?;
        check(&scenario)?;
        scenarios.push(scenario);
    }
    if scenarios.is_empty() {
        bail!("no conversation scenarios are embedded");
    }
    Ok(scenarios)
}

fn check(scenario: &Scenario) -> Result<()> {
    if scenario.id.trim().is_empty()
        || scenario.title.trim().is_empty()
        || scenario.setting.trim().is_empty()
    {
        bail!("a scenario needs an id, title and setting");
    }
    if scenario.turns.is_empty() {
        bail!("scenario {} has no turns", scenario.id);
    }
    for (index, turn) in scenario.turns.iter().enumerate() {
        let fields = [&turn.speaker, &turn.line, &turn.prompt, &turn.reply];
        if fields.iter().any(|field| field.trim().is_empty()) || turn.accept.is_empty() {
            bail!("scenario {} turn {} is incomplete", scenario.id, index + 1);
        }
    }
    Ok(())
}

/// Whether a reply contains every word of one accepted phrase.
pub fn accepts(answer: &str, accept: &[String]) -> bool {
    let said = words(answer);
    accept.iter().any(|phrase| {
        let wanted = words(phrase);
        !wanted.is_empty() && wanted.iter().all(|word| said.contains(word))
    })
}

fn words(text: &str) -> Vec<String> {
    crate::search::fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_scenarios_are_valid() {
        let scenarios = load().expect("scenarios should load");
        assert!(
            scenarios
                .iter()
                .any(|scenario| scenario.id == "restaurante")
        );
        assert!(scenarios.iter().all(|scenario| !scenario.turns.is_empty()));
    }

    #[test]
    fn replies_match_any_accepted_phrase() {
        let accept = vec!["una sopa y un café".to_owned()];
        assert!(accepts("Para mí, una sopa y un cafe.", &accept));
        assert!(accepts("SOUPA? no: una sopa y un café", &accept));
        assert!(!accepts("solo sopa", &accept));
        assert!(!accepts("una sopa", &[]));
    }
}
