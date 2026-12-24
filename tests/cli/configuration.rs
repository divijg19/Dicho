use super::*;

#[test]
fn local_commands_only_require_content_when_they_use_it() {
    let dir = temp_data_dir("config-missing-source");
    let missing = dir.join("missing.jsonl");
    fs::write(
        dir.join("config.json"),
        serde_json::json!({"source": missing}).to_string(),
    )
    .expect("config should be written");
    let command = || {
        let mut command = dicho();
        command
            .env("DICHO_CONFIG_DIR", &dir)
            .env("DICHO_DATA_DIR", &dir);
        command
    };

    command()
        .arg("history")
        .assert()
        .success()
        .stdout("No history yet.\n");
    command()
        .args(["unsave", "missing"])
        .assert()
        .success()
        .stdout("No saved entry with id 'missing'.\n");
    let add = command()
        .args(["vocab", "add", "hola", "--meaning", "hello"])
        .assert()
        .success();
    let id = added_id(&add.get_output().stdout);
    command()
        .args(["vocab", "edit", &id, "--notes", "my note"])
        .assert()
        .success();
    command()
        .args(["vocab", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("hola"));

    for args in [
        vec!["daily"],
        vec!["vocab", "clean"],
        vec!["vocab", "edit", &id, "--add-entry", "missing"],
        vec![
            "vocab",
            "add",
            "adiós",
            "--meaning",
            "goodbye",
            "--entry",
            "missing",
        ],
    ] {
        command()
            .args(args)
            .assert()
            .failure()
            .stderr(predicate::str::contains("missing.jsonl"));
    }
    fs::remove_dir_all(dir).ok();
}

#[test]
fn config_lesson_mode_is_used_for_new_lessons() {
    let dir = temp_data_dir("config-lesson-mode");
    let command = || {
        let mut command = dicho();
        command
            .env("DICHO_CONFIG_DIR", &dir)
            .env("DICHO_DATA_DIR", &dir);
        command
    };
    fs::write(dir.join("config.json"), "{\"lesson_mode\":\"recall\"}")
        .expect("config should be written");
    command()
        .arg("lesson")
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Recuerda · Translate"));
    for flag in ["--practice", "--restart"] {
        command()
            .args(["lesson", flag, "--theme", "words"])
            .write_stdin("q\n")
            .assert()
            .success()
            .stdout(predicate::str::contains(
                "Activity 1/3: Vocabulario · Recall the meaning",
            ));
    }
    command()
        .args(["lesson", "--restart"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Recuerda · Translate"));
    command()
        .args(["lesson", "--theme", "words"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "dicho lesson --restart --theme words",
        ));

    fs::write(dir.join("config.json"), "{\"lesson_mode\":\"choice\"}")
        .expect("config should be written");
    command()
        .arg("lesson")
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Recuerda · Translate"));

    command()
        .args(["lesson", "--restart", "--mode", "read"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Lectura · Read"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn vocabulary_input_is_validated() {
    let dir = temp_data_dir("vocab-validation");
    for args in [
        vec!["vocab", "add", "  ", "--meaning", "hello"],
        vec!["vocab", "add", "hola", "--meaning", "  "],
        vec!["vocab", "search", " "],
        vec!["vocab", "edit", "missing"],
    ] {
        dicho()
            .env("DICHO_DATA_DIR", &dir)
            .args(args)
            .assert()
            .failure();
    }
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "hola", "--meaning", "hello"])
        .assert()
        .success();
    let listing = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    let id = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .next()
        .expect("one item")
        .split_whitespace()
        .next()
        .expect("identifier")
        .to_owned();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "edit", &id, "--meaning", " "])
        .assert()
        .failure();
    fs::remove_dir_all(dir).ok();
}

#[test]
fn history_limit_must_be_positive() {
    dicho()
        .args(["history", "--limit", "0"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("history limit must be at least 1"));
}

#[test]
fn config_command_shows_resolved_paths_and_settings() {
    let dir = temp_data_dir("config-show");
    let config_dir = dir.join("config");
    fs::create_dir_all(&config_dir).expect("config directory should be created");
    let command = || {
        let mut command = dicho();
        command
            .env("DICHO_CONFIG_DIR", &config_dir)
            .env("DICHO_DATA_DIR", &dir);
        command
    };

    let output = command()
        .arg("config")
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains(&format!(
        "Config:       {}/config.json (not created)",
        config_dir.display()
    )));
    assert!(text.contains(&format!("Data:         {}", dir.display())));
    assert!(text.contains("Color:        auto"));
    assert!(text.contains("Display:      pages"));
    assert!(text.contains("Source:       embedded"));
    assert!(text.contains("Lesson mode:  read (default)"));
    assert!(text.contains("Lesson theme: daily (default)"));
    assert!(text.contains("Direction:    en-es (default)"));

    fs::write(
        config_dir.join("config.json"),
        "{\"color\":\"never\",\"lesson_theme\":\"words\",\"direction\":\"mixed\",\"display\":\"scroll\"}",
    )
    .expect("config should be written");
    let output = command()
        .arg("config")
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Color:        never"));
    assert!(text.contains("Display:      scroll"));
    assert!(text.contains("Lesson theme: words"));
    assert!(text.contains("Direction:    mixed"));
    assert!(!text.contains("(not created)"));
    command()
        .arg("lesson")
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Activity 1/"));
    fs::write(
        config_dir.join("config.json"),
        "{\"lesson_mode\":\"recall\",\"lesson_theme\":\"words\"}",
    )
    .expect("config should be written");
    command()
        .arg("config")
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot both be set"));
    fs::write(config_dir.join("config.json"), "{\"colour\":\"never\"}")
        .expect("config should be written");
    command()
        .arg("config")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown field"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn external_content_source_is_used() {
    let dir = temp_data_dir("source");
    let path = dir.join("custom.jsonl");
    let entry = r#"{"id":"custom-001","es":"Custom phrase.","en":"Custom translation.","category":"useful_sentence","source":"Test source (2026)","license":"Public domain","translation_status":"draft","vocabulary":[{"term":"phrase","meaning":"phrase"}]}"#;
    fs::write(&path, format!("{entry}\n")).expect("source should be written");

    let output = dicho()
        .args(["--source", path.to_str().expect("path"), "daily"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Custom phrase."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn config_source_is_used_without_a_flag() {
    let dir = temp_data_dir("config-source");
    let config_dir = dir.join("config");
    fs::create_dir_all(&config_dir).expect("config directory should be created");

    let source = dir.join("custom.jsonl");
    let entry = r#"{"id":"config-001","es":"Configured phrase.","en":"Configured translation.","category":"useful_sentence","source":"Test source (2026)","license":"Public domain","translation_status":"draft","vocabulary":[{"term":"phrase","meaning":"phrase"}]}"#;
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    let config = format!(
        "{{\"color\":\"never\",\"source\":\"{}\"}}\n",
        source.to_str().expect("path")
    );
    fs::write(config_dir.join("config.json"), config).expect("config should be written");

    let output = dicho()
        .env("DICHO_CONFIG_DIR", &config_dir)
        .arg("daily")
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Configured phrase."));
    assert!(!text.contains('\u{1b}'));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn doctor_reports_state_problems() {
    let dir = temp_data_dir("doctor");
    let command = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .env("DICHO_CONFIG_DIR", &dir)
            .arg("doctor");
        command
    };
    command()
        .assert()
        .success()
        .stdout(predicate::str::contains("Everything looks fine."))
        .stdout(predicate::str::contains("Content      ok"));
    fs::write(dir.join("review.json"), "{\"version\":9,\"items\":{}}")
        .expect("state should be written");
    command()
        .assert()
        .failure()
        .stdout(predicate::str::contains("Review       error:"))
        .stdout(predicate::str::contains("History      ok"))
        .stderr(predicate::str::contains("need attention"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn doctor_reports_malformed_history() {
    let dir = temp_data_dir("doctor-history");
    fs::write(dir.join("events.jsonl"), "{not json}\n").expect("history should be written");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .env("DICHO_CONFIG_DIR", &dir)
        .arg("doctor")
        .assert()
        .failure()
        .stdout(predicate::str::contains(
            "History      error: invalid history event on line 1",
        ));
    fs::remove_dir_all(dir).ok();
}
