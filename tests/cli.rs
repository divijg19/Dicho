use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;

fn dicho() -> Command {
    let no_config =
        std::env::temp_dir().join(format!("dicho-cli-no-config-{}", std::process::id()));
    let mut command = Command::cargo_bin("dicho").expect("binary should build");
    command.env("DICHO_CONFIG_DIR", no_config);
    command
}

fn temp_data_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dicho-cli-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp directory should be created");
    dir
}

fn added_id(output: &[u8]) -> String {
    String::from_utf8_lossy(output)
        .lines()
        .next()
        .expect("add should print an identifier")
        .strip_prefix("Added ")
        .expect("add output should start with Added")
        .trim_end_matches('.')
        .to_owned()
}

#[path = "cli/analysis.rs"]
mod analysis;
#[path = "cli/basics.rs"]
mod basics;
#[path = "cli/configuration.rs"]
mod configuration;
#[path = "cli/conversation.rs"]
mod conversation;
#[path = "cli/daily.rs"]
mod daily;
#[path = "cli/discovery.rs"]
mod discovery;
#[path = "cli/lesson.rs"]
mod lesson;
#[path = "cli/saved_history.rs"]
mod saved_history;
#[path = "cli/vocabulary.rs"]
mod vocabulary;
