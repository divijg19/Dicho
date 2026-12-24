use super::*;

#[test]
fn interrupted_lesson_restarts_until_completed() {
    let dir = temp_data_dir("lesson-restart");
    let first = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Lectura · Read"))
        .stdout(predicate::str::contains("Lesson complete.").not());
    let pending = fs::read(dir.join("lessons.json")).expect("lesson state");
    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .write_stdin("")
        .assert()
        .success()
        .stdout(predicate::str::contains("Lesson complete.").not());
    assert_eq!(
        lesson_prompt(second.get_output()),
        lesson_prompt(first.get_output())
    );
    assert_eq!(fs::read(dir.join("lessons.json")).unwrap(), pending);

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .write_stdin("\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Lesson complete."));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Today's lesson is already complete.",
        ));
    assert!(!dir.join("daily-state.json").exists());
    let history = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .output()
        .expect("command should run");
    let history = String::from_utf8_lossy(&history.stdout);
    assert_eq!(history.lines().count(), 1);
    assert!(history.contains("  lesson  "));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn lesson_state_is_separate_for_each_content_source() {
    let dir = temp_data_dir("lesson-sources");
    let first = dir.join("first.jsonl");
    let second = dir.join("second.jsonl");
    write_source(&first, "first-entry");
    write_source(&second, "first-entry");

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .write_stdin("\n")
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .arg("--source")
        .arg(&first)
        .args(["--mode", "read"])
        .write_stdin("\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Custom phrase."))
        .stdout(predicate::str::contains("Lesson complete."));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .arg("--source")
        .arg(&second)
        .write_stdin("")
        .assert()
        .success()
        .stdout(predicate::str::contains("Custom phrase."))
        .stdout(predicate::str::contains("Lesson complete.").not());
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_removed_entry_is_replaced_without_inheriting_completion() {
    let dir = temp_data_dir("lesson-replace");
    let source = dir.join("collection.jsonl");
    write_source(&source, "first-entry");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .arg("--source")
        .arg(&source)
        .args(["--mode", "read"])
        .write_stdin("\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Lesson complete."));

    write_source(&source, "replacement-entry");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .arg("--source")
        .arg(&source)
        .write_stdin("")
        .assert()
        .success()
        .stdout(predicate::str::contains("Press Enter to finish"))
        .stdout(predicate::str::contains("Lesson complete.").not());
    let state = fs::read_to_string(dir.join("lessons.json")).expect("lesson state");
    assert!(state.contains("replacement-entry"));
    assert!(!state.contains("first-entry"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn status_is_read_only_and_restart_changes_the_mode() {
    let dir = temp_data_dir("lesson-status");
    let status = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--status"]);
        command
    };
    status()
        .assert()
        .success()
        .stdout("Content source: embedded\nToday's lesson: not started. Run 'dicho lesson' to begin.\nStreak: 0 days.\n");
    assert!(!dir.join("lessons.json").exists());

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Lesson left incomplete"));
    status()
        .assert()
        .success()
        .stdout(predicate::str::contains("in progress, 0/"))
        .stdout(predicate::str::contains("--restart"));
    let pending = fs::read(dir.join("lessons.json")).unwrap();
    status().assert().success();
    assert_eq!(fs::read(dir.join("lessons.json")).unwrap(), pending);

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["lesson", "--restart", "--mode", "recall"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Recuerda · Translate"));
    status().assert().success().stdout(predicate::str::contains(
        "in progress, 0/1 activities finished (recall mode)",
    ));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("lesson")
        .write_stdin("Una respuesta.\nOtra respuesta.\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Lesson complete."));
    status()
        .assert()
        .success()
        .stdout(predicate::str::contains("complete in recall mode"))
        .stdout(predicate::str::contains("Streak: 1 day."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn practice_never_changes_daily_state_and_can_repeat() {
    let dir = temp_data_dir("lesson-practice");
    for _ in 0..2 {
        dicho()
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--practice"])
            .write_stdin("\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n")
            .assert()
            .success()
            .stdout(predicate::str::contains("Practice complete."));
    }
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["lesson", "--practice"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Practice ended after"));
    assert!(!dir.join("lessons.json").exists());
    assert!(!dir.join("daily-state.json").exists());
    assert!(!dir.join("events.jsonl").exists());
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["lesson", "--status"])
        .assert()
        .success()
        .stdout("Content source: embedded\nToday's lesson: not started. Run 'dicho lesson' to begin.\nStreak: 0 days.\n");
    fs::remove_dir_all(dir).ok();
}

#[test]
fn interrupted_session_resumes_at_the_next_activity() {
    let dir = temp_data_dir("lesson-resume");
    let lesson = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir).arg("lesson");
        command
    };
    lesson()
        .write_stdin("\nq\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Activity 1/"))
        .stdout(predicate::str::contains("Activity 2/"))
        .stdout(predicate::str::contains("Lesson left incomplete. 1/"))
        .stdout(predicate::str::contains(
            "activities finished. Run 'dicho lesson' to resume.",
        ));
    lesson()
        .arg("--status")
        .assert()
        .success()
        .stdout(predicate::str::contains("in progress, 1/"))
        .stdout(predicate::str::contains("1: read (done)"))
        .stdout(predicate::str::contains("(next)"));
    lesson()
        .write_stdin("\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n1\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Activity 2/"))
        .stdout(predicate::str::contains("Lesson complete."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn lesson_decks_and_explicit_entries_choose_new_lessons() {
    let dir = temp_data_dir("lesson-decks");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };

    command()
        .args(["lesson", "--from", "saved"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "no saved entries; save one with 'dicho save <id>'",
        ));
    command().args(["save", "refran-001"]).assert().success();
    command()
        .args(["lesson", "--from", "saved"])
        .write_stdin("q\n")
        .assert()
        .success();
    let state = fs::read_to_string(dir.join("lessons.json")).expect("lesson state");
    assert!(state.contains("refran-001"));

    command()
        .args(["lesson", "--restart", "--entry", "refran-002"])
        .write_stdin("q\n")
        .assert()
        .success();
    let state = fs::read_to_string(dir.join("lessons.json")).expect("lesson state");
    assert!(state.contains("refran-002"));
    command()
        .args(["lesson", "--entry", "refran-003"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "already in progress with entry refran-002",
        ));

    // Saved or linked ids that the loaded collection lacks are named distinctly.
    let other = dir.join("other.jsonl");
    write_source(&other, "other-entry");
    command()
        .args(["lesson", "--from", "saved", "--source"])
        .arg(&other)
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "saved entries are not in this collection",
        ));
    command()
        .args(["lesson", "--from", "vocab"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no vocabulary items are linked"));
    command()
        .args([
            "vocab",
            "add",
            "hola",
            "--meaning",
            "hello",
            "--entry",
            "refran-004",
        ])
        .assert()
        .success();
    command()
        .args(["lesson", "--restart", "--from", "vocab"])
        .write_stdin("q\n")
        .assert()
        .success();
    let state = fs::read_to_string(dir.join("lessons.json")).expect("lesson state");
    assert!(state.contains("refran-004"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn themes_choose_the_activity_mix_and_status_names_them() {
    let dir = temp_data_dir("lesson-themes");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };

    command()
        .args(["lesson", "--theme", "words"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Activity 1/"));
    command()
        .args(["lesson", "--status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("(words theme)"));
    command()
        .args([
            "lesson",
            "--restart",
            "--theme",
            "reading",
            "--mode",
            "recall",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be used with"));
    command()
        .args(["lesson", "--restart", "--mode", "recall"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Recuerda · Translate"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn next_suggests_the_lesson_first() {
    let dir = temp_data_dir("next-suggestion");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("next")
        .assert()
        .success()
        .stdout(predicate::str::contains("Next: 'dicho lesson'"))
        .stdout(predicate::str::contains("has not started"));
    let source = dir.join("collection.jsonl");
    write_source(&source, "next-entry");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["lesson", "--source"])
        .arg(&source)
        .args(["--mode", "recall"])
        .write_stdin("wrong\nx\n")
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["next", "--source"])
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "dicho lesson --practice --entry next-entry --mode recall",
        ))
        .stdout(predicate::str::contains("was not answered independently"));
    fs::remove_dir_all(dir).ok();
}
