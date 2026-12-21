use super::*;

#[test]
fn history_filters_and_summarises_events() {
    let dir = temp_data_dir("history-filters");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    command().arg("daily").assert().success();
    command().args(["save", "refran-001"]).assert().success();
    command().args(["unsave", "refran-001"]).assert().success();

    command()
        .args(["history", "--kind", "save"])
        .assert()
        .success()
        .stdout(predicate::str::contains("save  refran-001"))
        .stdout(predicate::str::contains("daily").not());
    let output = command()
        .args(["history", "--entry", "refran-001"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("save  refran-001"));
    assert!(text.contains("unsave  refran-001"));
    assert!(text.lines().all(|line| line.contains("refran-001")));
    command()
        .args(["history", "--since", "2999-01-01"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No matching history events."));
    for invalid in ["yesterday", "2026-13-99"] {
        command()
            .args(["history", "--since", invalid])
            .assert()
            .failure()
            .stderr(predicate::str::contains("UTC date"));
    }
    command()
        .args(["history", "--stats"])
        .assert()
        .success()
        .stdout(predicate::str::contains("daily: 1"))
        .stdout(predicate::str::contains("save: 1"))
        .stdout(predicate::str::contains("unsave: 1"))
        .stdout(predicate::str::contains("total: 3"));
    // The global source option restricts history to that collection.
    let source = dir.join("custom.jsonl");
    fs::write(
        &source,
        "{\"id\":\"custom-001\",\"es\":\"Hola.\",\"en\":\"Hello.\",\"category\":\"proverb\",\"source\":\"Test source\",\"license\":\"Public domain\",\"translation_status\":\"draft\",\"vocabulary\":[{\"term\":\"hola\",\"meaning\":\"hello\"}]}\n",
    )
    .expect("source should be written");
    command()
        .args(["save", "custom-001", "--source"])
        .arg(&source)
        .assert()
        .success();
    command()
        .args(["history", "--source"])
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("save  custom-001"))
        .stdout(predicate::str::contains("refran-001").not());
    fs::remove_dir_all(dir).ok();
}

#[test]
fn show_reports_saved_state_and_the_next_action() {
    let dir = temp_data_dir("show-saved");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    command()
        .args(["show", "refran-001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Saved: no"))
        .stdout(predicate::str::contains("Next: 'dicho save refran-001'."));
    command().args(["save", "refran-001"]).assert().success();
    command()
        .args(["show", "refran-001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Saved: yes"))
        .stdout(predicate::str::contains("dicho save").not());
    fs::remove_dir_all(dir).ok();
}

#[test]
fn search_can_restrict_itself_to_saved_entries() {
    let dir = temp_data_dir("search-saved");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    command()
        .args(["search", "e", "--substring", "--saved"])
        .assert()
        .success()
        .stdout("No saved entries.\n");
    command().args(["save", "refran-001"]).assert().success();
    let output = command()
        .args(["search", "e", "--substring", "--saved"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains("refran-001"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn saved_entries_round_trip() {
    let dir = temp_data_dir("saved");
    let data = dir.join("saved.json");

    assert!(!data.exists());
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "refran-001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Saved refran-001"));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("saved")
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-001"));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("saved")
        .assert()
        .success()
        .stdout(predicate::str::contains("No saved entries."));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn history_records_daily_once_per_date() {
    let dir = temp_data_dir("history-daily");
    for _ in 0..2 {
        dicho().env("DICHO_DATA_DIR", &dir).assert().success();
    }
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains("  daily  "));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn history_records_save_and_unsave() {
    let dir = temp_data_dir("history-save");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "refran-001"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .assert()
        .success();
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["history", "--limit", "5"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("  save  refran-001"));
    assert!(text.contains("  unsave  refran-001"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn history_is_empty_when_nothing_was_recorded() {
    let dir = temp_data_dir("history-empty");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .assert()
        .success()
        .stdout(predicate::str::contains("No history yet."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn cannot_save_an_unknown_id() {
    let dir = temp_data_dir("unknown");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "missing"])
        .assert()
        .failure();
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn unsave_missing_id_reports_and_records_nothing() {
    let dir = temp_data_dir("unsave-noop");
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "No saved entry with id 'refran-001'.\n"
    );
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .assert()
        .success()
        .stdout(predicate::str::contains("No history yet."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn repeated_unsave_records_one_event() {
    let dir = temp_data_dir("unsave-repeat");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "refran-001"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Removed refran-001"));
    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .output()
        .expect("command should run");
    assert!(second.status.success());
    assert_eq!(
        String::from_utf8_lossy(&second.stdout),
        "No saved entry with id 'refran-001'.\n"
    );

    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["history", "--limit", "5"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("  save  refran-001"));
    assert!(text.contains("  unsave  refran-001"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn browse_saved_replaces_the_saved_command() {
    let dir = temp_data_dir("saved-browse");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    command()
        .arg("saved")
        .assert()
        .success()
        .stdout("No saved entries.\n");
    command().args(["save", "refran-001"]).assert().success();
    command().args(["save", "refran-002"]).assert().success();

    let saved = command().arg("saved").output().expect("command should run");
    let browse = command()
        .args(["browse", "--saved"])
        .output()
        .expect("command should run");
    assert!(saved.status.success());
    assert_eq!(saved.stdout, browse.stdout);
    let text = String::from_utf8_lossy(&browse.stdout);
    assert!(text.contains("refran-001  "));
    assert!(text.contains("refran-002  "));
    assert!(!text.contains("refran-003  "));

    command()
        .args(["browse", "--saved", "--category", "useful_sentence"])
        .assert()
        .success()
        .stdout("No entries match. Try fewer filters or 'dicho browse'.\n");
    fs::remove_dir_all(dir).ok();
}

#[test]
fn help_hides_the_saved_command() {
    dicho()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("  saved ").not())
        .stdout(predicate::str::contains("dicho browse --saved"));
    dicho()
        .args(["browse", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--saved"))
        .stdout(predicate::str::contains(
            "'dicho saved' lists only saved entries",
        ));
    dicho()
        .args(["daily", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "'dicho repeat' shows today's entry again",
        ));
    dicho()
        .args(["vocab", "list", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "'dicho vocab search <query>' filters by text",
        ));
}

#[test]
fn history_can_filter_by_event_kind() {
    let dir = temp_data_dir("history-kind");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    command().args(["save", "refran-001"]).assert().success();
    command()
        .args(["lesson", "--mode", "read"])
        .write_stdin("\n")
        .assert()
        .success();

    command()
        .args(["history", "--kind", "save"])
        .assert()
        .success()
        .stdout(predicate::str::contains("  save  refran-001"))
        .stdout(predicate::str::contains("  lesson  ").not());
    command()
        .args(["history", "--kind", "lesson"])
        .assert()
        .success()
        .stdout(predicate::str::contains("  lesson  "))
        .stdout(predicate::str::contains("  save  ").not());
    command()
        .args(["history", "--kind", "unsave"])
        .assert()
        .success()
        .stdout("No matching history events.\n");
    fs::remove_dir_all(dir).ok();
}

#[test]
fn concurrent_daily_invocations_record_one_history_event() {
    let dir = temp_data_dir("history-concurrent");
    let config = dir.join("config");
    fs::create_dir_all(&config).expect("config directory should be created");
    let children: Vec<_> = (0..4)
        .map(|_| {
            std::process::Command::new(env!("CARGO_BIN_EXE_dicho"))
                .env("DICHO_DATA_DIR", &dir)
                .env("DICHO_CONFIG_DIR", &config)
                .arg("daily")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("process should start")
        })
        .collect();
    for mut child in children {
        assert!(child.wait().expect("process should finish").success());
    }

    let history = fs::read_to_string(dir.join("history.jsonl")).expect("history file");
    assert_eq!(history.lines().count(), 1);
    fs::remove_dir_all(dir).ok();
}
