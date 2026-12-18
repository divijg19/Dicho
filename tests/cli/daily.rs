use super::*;

#[test]
fn redirected_root_shows_a_daily_entry_without_starting_a_lesson() {
    let dir = temp_data_dir("root-first");
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Daily Spanish"));
    assert!(text.contains("Category:"));
    assert!(text.contains("Featured vocabulary:"));
    assert!(text.contains("Translation status: draft"));
    assert!(!text.contains("Source:"));
    assert!(!text.contains("License:"));
    assert!(!text.contains("Tags:"));
    assert!(!text.contains("Press Enter"));
    assert!(text.contains("Entry: "));
    // Save and practice hints are for interactive terminals only.
    assert!(!text.contains("Next:"));
    assert!(!dir.join("lessons.json").exists());
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn daily_selection_is_stable_across_runs() {
    let dir = temp_data_dir("stable-daily");
    let first = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("daily")
        .output()
        .expect("command should run");
    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("daily")
        .output()
        .expect("command should run");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    fs::remove_dir_all(dir).ok();
}

#[test]
fn hidden_repeat_alias_shows_todays_entry() {
    let dir = temp_data_dir("repeat-alias");
    let daily = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("daily")
        .output()
        .expect("command should run");
    let repeat = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("repeat")
        .output()
        .expect("command should run");
    assert!(daily.status.success());
    assert!(repeat.status.success());
    assert_eq!(daily.stdout, repeat.stdout);
    fs::remove_dir_all(dir).ok();
}

#[test]
fn random_command_shows_an_entry() {
    dicho()
        .arg("random")
        .assert()
        .success()
        .stdout(predicate::str::contains("Random Spanish"))
        .stdout(predicate::str::contains("Category:"));
}

#[test]
fn random_does_not_repeat_todays_entry() {
    let dir = temp_data_dir("random-versus-daily");
    let daily = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("daily")
        .output()
        .expect("command should run");
    let random = dicho().arg("random").output().expect("command should run");
    assert!(daily.status.success());
    assert!(random.status.success());
    assert_ne!(spanish_line(&daily.stdout), spanish_line(&random.stdout));
    fs::remove_dir_all(dir).ok();
}

fn spanish_line(output: &[u8]) -> String {
    String::from_utf8_lossy(output)
        .lines()
        .find(|line| line.starts_with("  ") && !line.contains(':'))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn encounters_in_one_source_do_not_skew_another() {
    let isolated = temp_data_dir("rotation-isolated");
    let mixed = temp_data_dir("rotation-mixed");
    let source = mixed.join("custom.jsonl");
    let entry = r#"{"id":"custom-001","es":"Custom phrase.","en":"Custom translation.","category":"useful_sentence","source":"Test source (2026)","license":"Public domain","translation_status":"draft","vocabulary":[{"term":"phrase","meaning":"phrase"}]}"#;
    fs::write(&source, format!("{entry}\n")).expect("source should be written");

    let run = |dir: &std::path::Path, args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", dir)
            .args(args)
            .output()
            .expect("command should run")
    };

    let first_isolated = run(&isolated, &[]);
    let first_mixed = run(&mixed, &[]);
    assert_eq!(first_isolated.stdout, first_mixed.stdout);

    let custom = run(&mixed, &["--source", source.to_str().expect("path")]);
    assert!(custom.status.success());
    assert!(String::from_utf8_lossy(&custom.stdout).contains("Custom phrase."));

    let second_isolated = run(&isolated, &[]);
    let second_mixed = run(&mixed, &[]);
    assert_eq!(second_isolated.stdout, second_mixed.stdout);
    assert!(String::from_utf8_lossy(&second_mixed.stdout).contains("Spanish encounter"));
    fs::remove_dir_all(isolated).ok();
    fs::remove_dir_all(mixed).ok();
}

#[test]
fn overlapping_invocations_keep_every_count() {
    let dir = temp_data_dir("rotation-concurrent");
    let config = dir.join("config");
    fs::create_dir_all(&config).expect("config directory should be created");
    let children: Vec<_> = (0..4)
        .map(|_| {
            std::process::Command::new(env!("CARGO_BIN_EXE_dicho"))
                .env("DICHO_DATA_DIR", &dir)
                .env("DICHO_CONFIG_DIR", &config)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("process should start")
        })
        .collect();
    for mut child in children {
        assert!(child.wait().expect("process should finish").success());
    }

    let state: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.join("daily-state.json")).expect("rotation state"),
    )
    .expect("rotation state should be JSON");
    assert_eq!(state["count"], 4);
    assert_eq!(state["recent"].as_array().expect("recent list").len(), 4);
    fs::remove_dir_all(dir).ok();
}

#[test]
fn root_switches_to_rotating_entry_on_repeated_invocation() {
    let dir = temp_data_dir("hybrid-root");
    let first = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .output()
        .expect("command should run");
    assert!(first.status.success());
    let first_text = String::from_utf8_lossy(&first.stdout);
    assert!(first_text.contains("Daily Spanish"));
    assert!(!first_text.contains("Spanish encounter"));

    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .output()
        .expect("command should run");
    assert!(second.status.success());
    let second_text = String::from_utf8_lossy(&second.stdout);
    assert!(second_text.contains("Spanish encounter"));
    assert!(!second_text.contains("Daily Spanish"));
    assert_eq!(second_text.matches("Category:").count(), 1);

    let history = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .output()
        .expect("command should run");
    assert_eq!(String::from_utf8_lossy(&history.stdout).lines().count(), 1);
    fs::remove_dir_all(&dir).ok();
}
