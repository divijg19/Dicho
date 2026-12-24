use super::*;

#[test]
fn review_revisits_missed_activities() {
    let dir = temp_data_dir("lesson-review");
    let source = dir.join("collection.jsonl");
    write_source(&source, "review-entry");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source)
            .args(args);
        command
    };
    command(&["--mode", "recall"])
        .write_stdin("wrong answer\n")
        .assert()
        .success();

    let review = |args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["review", "--source"])
            .arg(&source)
            .args(args);
        command
    };
    // Listing shows what would run without prompting; a mode filter can exclude it.
    review(&["--list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("review-entry  recall  "))
        .stdout(predicate::str::contains("Activity 1/1").not());
    review(&["--mode", "choice"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Nothing to review in choice mode.",
        ));
    review(&[])
        .write_stdin("Custom phrase.\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Recuerda"))
        .stdout(predicate::str::contains("Next review:"))
        .stdout(predicate::str::contains("Review complete. 1/1 correct."));
    // The reviewed item is scheduled ahead instead of repeating immediately.
    review(&["--list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing due. Next review:"));
    let status = |dir: &std::path::Path, source: &std::path::Path| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", dir)
            .args(["lesson", "--status", "--source"])
            .arg(source);
        command
    };
    status(&dir, &source)
        .assert()
        .success()
        .stdout(predicate::str::contains("Review: 1 card, next "))
        .stdout(predicate::str::contains("1 due").not());
    // A card that came due is counted and offered again.
    let path = dir.join("review.json");
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("review state")).expect("state");
    for card in value["items"].as_object_mut().expect("items").values_mut() {
        card["due"] = serde_json::json!("2000-01-01");
    }
    fs::write(&path, serde_json::to_string(&value).expect("state")).expect("write");
    status(&dir, &source)
        .assert()
        .success()
        .stdout(predicate::str::contains("Review: 1 card, 1 due."));
    review(&["--list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("due 2000-01-01  level"));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["history", "--kind", "review"])
        .assert()
        .success()
        .stdout(predicate::str::contains("review  review-entry"))
        .stdout(predicate::str::contains("(recall correct)"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn unreadable_review_state_does_not_break_status_or_the_recap() {
    let dir = temp_data_dir("lesson-review-corrupt");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    command()
        .arg("lesson")
        .write_stdin("\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n")
        .assert()
        .success();
    fs::write(dir.join("review.json"), "{\"version\":9}").expect("corrupt state");
    command()
        .args(["lesson", "--status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Review unavailable:"))
        .stdout(predicate::str::contains("Streak: 1 day."));
    command()
        .arg("lesson")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Today's lesson is already complete.",
        ));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn deck_review_uses_the_configured_direction() {
    let dir = temp_data_dir("review-direction-config");
    fs::write(dir.join("config.json"), "{\"direction\":\"es-en\"}").expect("config");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_CONFIG_DIR", &dir)
            .env("DICHO_DATA_DIR", &dir)
            .args(args);
        command
    };
    command(&["save", "refran-001"]).assert().success();
    command(&["review", "--from", "saved", "--mode", "recall"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the English translation"));
    fs::remove_file(dir.join("config.json")).ok();
    command(&["review", "--from", "saved", "--mode", "recall"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the Spanish entry"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn review_can_draw_from_personal_decks() {
    let dir = temp_data_dir("review-decks");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir).args(args);
        command
    };
    command(&["review", "--from", "saved"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no saved entries"));
    command(&["save", "refran-001"]).assert().success();
    command(&["review", "--from", "saved", "--list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-001"));
    command(&["review", "--from", "saved"])
        .write_stdin("x\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Review complete."));
    command(&["review", "--cards"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-001"));

    command(&[
        "vocab",
        "add",
        "vale",
        "--meaning",
        "it is worth",
        "--entry",
        "refran-002",
    ])
    .assert()
    .success();
    command(&["review", "--from", "vocab", "--list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-002"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn review_skips_cards_whose_entry_is_gone() {
    let dir = temp_data_dir("review-missing");
    let source = dir.join("collection.jsonl");
    write_source(&source, "gone-entry");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(args)
            .arg("--source")
            .arg(&source);
        command
    };
    command(&["save", "gone-entry"]).assert().success();
    command(&["review", "--from", "saved"])
        .write_stdin("x\n")
        .assert()
        .success();
    let path = dir.join("review.json");
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("review state")).expect("state");
    for card in value["items"].as_object_mut().expect("items").values_mut() {
        card["due"] = serde_json::json!("2000-01-01");
    }
    fs::write(&path, serde_json::to_string(&value).expect("state")).expect("write");
    write_source(&source, "other-entry");
    command(&["review"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Skipped gone-entry: not in this collection.",
        ))
        .stdout(predicate::str::contains("--forget gone-entry"))
        .stdout(predicate::str::contains("Nothing due").not());
    fs::remove_dir_all(dir).ok();
}

#[test]
fn review_list_reports_the_full_queue() {
    let dir = temp_data_dir("lesson-review-queue");
    let source = dir.join("collection.jsonl");
    write_source(&source, "queue-entry");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source)
            .args(args);
        command
    };
    command(&["--theme", "writing"])
        .write_stdin("x\nx\n1 2 3\n")
        .assert()
        .success();
    let mut list = dicho();
    list.env("DICHO_DATA_DIR", &dir)
        .args(["review", "--source"])
        .arg(&source)
        .args(["--limit", "1", "--list"]);
    list.assert()
        .success()
        .stdout(predicate::str::contains("activities available."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn due_cards_keep_their_direction() {
    let dir = temp_data_dir("lesson-review-direction");
    let source = dir.join("collection.jsonl");
    write_source(&source, "direction-review");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source)
            .args(args);
        command
    };
    command(&["--mode", "recall", "--direction", "es-en"])
        .write_stdin("wrong\n")
        .assert()
        .success();

    let mut review = dicho();
    review
        .env("DICHO_DATA_DIR", &dir)
        .args(["review", "--source"])
        .arg(&source);
    review
        .write_stdin("Custom translation.\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the English translation"))
        .stdout(predicate::str::contains("Review complete. 1/1 correct."));

    // Without the lesson history, the card alone must still know its direction.
    fs::remove_file(dir.join("lessons.json")).ok();
    let path = dir.join("review.json");
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("review state")).expect("state");
    for card in value["items"].as_object_mut().expect("items").values_mut() {
        card["due"] = serde_json::json!("2000-01-01");
    }
    fs::write(&path, serde_json::to_string(&value).expect("state")).expect("write");
    let mut again = dicho();
    again
        .env("DICHO_DATA_DIR", &dir)
        .args(["review", "--source"])
        .arg(&source);
    again
        .write_stdin("Custom translation.\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the English translation"))
        .stdout(predicate::str::contains("Review complete. 1/1 correct."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn review_without_missed_work_says_so() {
    let dir = temp_data_dir("lesson-review-empty");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("review")
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing to review"));
    fs::remove_dir_all(dir).ok();
}
