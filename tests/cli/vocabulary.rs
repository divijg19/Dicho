use super::*;

#[test]
fn vocab_practice_runs_personal_terms() {
    let dir = temp_data_dir("vocab-practice");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    command()
        .args(["vocab", "practice"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("No personal vocabulary."));
    for (term, meaning) in [("uno", "one"), ("dos", "two")] {
        command()
            .args(["vocab", "add", term, "--meaning", meaning])
            .assert()
            .success();
    }
    // The order rotates by date, so only completion and the count are fixed.
    command()
        .args(["vocab", "practice"])
        .write_stdin("one\ntwo\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Vocabulario · Recall the meaning").count(2))
        .stdout(predicate::str::contains("Practice complete."));
    command()
        .args(["vocab", "practice", "--limit", "1"])
        .write_stdin("one\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Practice complete."))
        .stdout(predicate::str::contains("Vocabulario · Recall the meaning").count(1));
    command()
        .args(["vocab", "practice", "--saved"])
        .assert()
        .failure();
    fs::remove_dir_all(dir).ok();
}

#[test]
fn vocab_captures_a_curated_term() {
    let dir = temp_data_dir("vocab-from-entry");
    let command = || {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir);
        command
    };
    let added = command()
        .args(["vocab", "add", "--from-entry", "refran-001"])
        .output()
        .expect("command should run");
    assert!(added.status.success());
    let id = added_id(&added.stdout);
    let shown = command()
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&shown.stdout);
    assert!(text.contains("Term: vale"));
    assert!(text.contains("Meaning: it is worth"));
    assert!(text.contains("Entry: refran-001 (embedded)"));

    command()
        .args([
            "vocab",
            "add",
            "--from-entry",
            "refran-001",
            "--term",
            "vale",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!("Already have {id}.")));
    command()
        .args([
            "vocab",
            "add",
            "--from-entry",
            "refran-001",
            "--term",
            "nope",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("available: vale"));
    command()
        .args(["vocab", "add", "hola", "--from-entry", "refran-001"])
        .assert()
        .failure();
    fs::remove_dir_all(dir).ok();
}

#[test]
fn vocab_list_pages_results() {
    let dir = temp_data_dir("vocab-paging");
    for (term, meaning) in [("uno", "one"), ("dos", "two"), ("tres", "three")] {
        dicho()
            .env("DICHO_DATA_DIR", &dir)
            .args(["vocab", "add", term, "--meaning", meaning])
            .assert()
            .success();
    }
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--limit", "2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Showing 1-2 of 3 items."));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--offset", "2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Showing 3-3 of 3 items."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn vocab_add_list_search_show_and_remove() {
    let dir = temp_data_dir("vocab-round-trip");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "Ábarca",
            "--meaning",
            "grasps",
            "--example",
            "Quien mucho abarca, poco aprieta.",
            "--notes",
            "Useful for describing overreach.",
            "--entry",
            "refran-010",
        ])
        .output()
        .expect("command should run");
    assert!(added.status.success());
    let id = added_id(&added.stdout);

    let listed = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&listed.stdout);
    assert!(text.contains(&id));
    assert!(text.contains("Ábarca"));

    let searched = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "search", "abarca"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&searched.stdout).contains(&id));

    let shown = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    let detail = String::from_utf8_lossy(&shown.stdout);
    assert!(detail.contains("Useful for describing overreach."));
    assert!(detail.contains("refran-010"));

    let associated = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--entry", "refran-010"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&associated.stdout).contains(&id));
    let unrelated = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--entry", "refran-011"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&unrelated.stdout).contains("No vocabulary items."));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "remove", &id])
        .assert()
        .success();
    let empty = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&empty.stdout).contains("No vocabulary items."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_saved_flag_filters_items() {
    let dir = temp_data_dir("vocab-saved");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "lejos", "--meaning", "far"])
        .output()
        .expect("command should run");
    let id = added_id(&added.stdout);

    let empty = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--saved"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&empty.stdout).contains("No vocabulary items."));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "save", &id])
        .assert()
        .success()
        .stdout(predicate::str::contains("Saved"));
    let saved = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--saved"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&saved.stdout).contains(&id));

    let repeated = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "save", &id])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&repeated.stdout).contains("Already saved"));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "unsave", &id])
        .assert()
        .success()
        .stdout(predicate::str::contains("Unsaved"));
    let empty_again = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--saved"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&empty_again.stdout).contains("No vocabulary items."));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "unsave", &id])
        .assert()
        .success()
        .stdout(predicate::str::contains("Not saved"));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "remove", &id])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "remove", &id])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no vocabulary item"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_search_matches_list_search() {
    let dir = temp_data_dir("vocab-search-equivalence");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "hola", "--meaning", "hello"])
        .assert()
        .success();
    let search = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "search", "hol"])
        .output()
        .expect("command should run");
    let list = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--search", "hol"])
        .output()
        .expect("command should run");
    assert!(search.status.success());
    assert_eq!(search.stdout, list.stdout);
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_add_rejects_an_unknown_entry() {
    let dir = temp_data_dir("vocab-unknown-entry");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "hola",
            "--meaning",
            "hello",
            "--entry",
            "missing",
        ])
        .assert()
        .failure();
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn repeated_vocab_add_merges_associations_and_notes() {
    let dir = temp_data_dir("vocab-merge");
    let first = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "ábarca",
            "--meaning",
            "grasps",
            "--entry",
            "refran-010",
        ])
        .output()
        .expect("command should run");
    let id = added_id(&first.stdout);

    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "abarca",
            "--meaning",
            "grasps",
            "--notes",
            "Also appears elsewhere.",
            "--entry",
            "refran-011",
        ])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&second.stdout).contains("Updated"));
    let id_after = String::from_utf8_lossy(&second.stdout)
        .lines()
        .next()
        .expect("update should print an identifier")
        .strip_prefix("Updated ")
        .expect("update output should start with Updated")
        .trim_end_matches('.')
        .to_owned();
    assert_eq!(id_after, id);

    for entry in ["refran-010", "refran-011"] {
        let output = dicho()
            .env("DICHO_DATA_DIR", &dir)
            .args(["vocab", "list", "--entry", entry])
            .output()
            .expect("command should run");
        assert!(String::from_utf8_lossy(&output.stdout).contains(&id));
    }
    let shown = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&shown.stdout).contains("Also appears elsewhere."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn same_term_with_different_meaning_creates_distinct_items() {
    let dir = temp_data_dir("vocab-senses");
    let bank = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "banco", "--meaning", "bank"])
        .output()
        .expect("command should run");
    let bench = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "banco", "--meaning", "bench"])
        .output()
        .expect("command should run");
    assert_ne!(added_id(&bank.stdout), added_id(&bench.stdout));

    let listed = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    assert_eq!(String::from_utf8_lossy(&listed.stdout).lines().count(), 2);
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_edit_updates_fields_and_keeps_id() {
    let dir = temp_data_dir("vocab-edit");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "lejos",
            "--meaning",
            "far",
            "--notes",
            "draft note",
        ])
        .output()
        .expect("command should run");
    let id = added_id(&added.stdout);

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "edit",
            &id,
            "--meaning",
            "distant",
            "--example",
            "Poco a poco se va lejos.",
            "--add-entry",
            "refran-007",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Updated"));

    let shown = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    let detail = String::from_utf8_lossy(&shown.stdout);
    assert!(detail.contains(&id));
    assert!(detail.contains("distant"));
    assert!(detail.contains("Poco a poco se va lejos."));
    assert!(detail.contains("refran-007"));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "edit", &id, "--clear-notes"])
        .assert()
        .success();
    let after = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    assert!(!String::from_utf8_lossy(&after.stdout).contains("draft note"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_list_sorts_by_term() {
    let dir = temp_data_dir("vocab-sort");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "zapato", "--meaning", "shoe"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "ábaco", "--meaning", "abacus"])
        .assert()
        .success();
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("ábaco"));
    assert!(lines[1].contains("zapato"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn entry_show_includes_linked_vocabulary() {
    let dir = temp_data_dir("show-vocab");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "lejos",
            "--meaning",
            "far",
            "--entry",
            "refran-007",
        ])
        .output()
        .expect("command should run");
    let id = added_id(&added.stdout);
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["show", "refran-007"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Personal vocabulary:"));
    assert!(text.contains(&id));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_clean_removes_stale_references() {
    let dir = temp_data_dir("vocab-clean");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "lejos",
            "--meaning",
            "far",
            "--entry",
            "refran-001",
        ])
        .assert()
        .success();

    let path = dir.join("vocabulary.json");
    let text = fs::read_to_string(&path).expect("state should exist");
    let mut value: serde_json::Value = serde_json::from_str(&text).expect("state should parse");
    value["items"][0]["entry_ids"] = serde_json::json!([]);
    value["items"][0]["entry_links"] = serde_json::json!([{"source": "embedded", "id": "missing"}]);
    fs::write(
        &path,
        serde_json::to_string_pretty(&value).expect("state should serialise"),
    )
    .expect("state should be written");

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "clean"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Cleaned 1 stale references."));
    let filtered = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--entry", "missing"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&filtered.stdout).contains("No vocabulary items."));
    fs::remove_dir_all(&dir).ok();
}
