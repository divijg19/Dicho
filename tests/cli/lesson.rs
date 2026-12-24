//! Lesson, practice and review command tests.

use super::*;

#[path = "lesson/activities.rs"]
mod activities;
#[path = "lesson/review.rs"]
mod review;
#[path = "lesson/session.rs"]
mod session;

pub(super) fn lesson_prompt(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout)
        .split("(q to quit):")
        .next()
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn write_source(path: &std::path::Path, id: &str) {
    fs::write(path, format!("{}\n", source_entry(id))).expect("source should be written");
}

pub(super) fn source_entry(id: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "es": "Custom phrase.",
        "en": "Custom translation.",
        "category": "useful_sentence",
        "source": "Test source",
        "license": "Public domain",
        "translation_status": "draft",
        "vocabulary": [{"term": "phrase", "meaning": "short group of words"}]
    })
}
