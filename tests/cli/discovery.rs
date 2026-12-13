use super::*;

#[test]
fn browse_lists_all_entries() {
    let output = dicho().arg("browse").output().expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 52);
    assert!(text.contains("expr-001  "));
    assert!(text.contains("refran-001  "));
    assert!(text.contains("refran-040  "));
}

#[test]
fn show_finds_a_known_entry() {
    dicho()
        .args(["show", "refran-021"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Entry: refran-021"))
        .stdout(predicate::str::contains("A buen hambre no hay pan duro."))
        .stdout(predicate::str::contains("Difficulty: 0.25"));
}

#[test]
fn show_rejects_an_unknown_id() {
    dicho().args(["show", "missing"]).assert().failure();
}

#[test]
fn search_matches_accented_text_from_an_unaccented_query() {
    dicho()
        .args(["search", "abarca"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-010"));
}

#[test]
fn search_matches_translation_and_source() {
    dicho()
        .args(["search", "cobbler"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-035"));
    dicho()
        .args(["search", "sbarbi"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-021"));
}

#[test]
fn whole_word_search_excludes_substrings_unless_requested() {
    dicho()
        .args(["search", "clav"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No entries match."));
    dicho()
        .args(["search", "clav", "--substring"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-028"));
}

#[test]
fn category_filter_ignores_case() {
    let output = dicho()
        .args(["browse", "--category", "SAYING"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 5);
    assert!(text.lines().all(|line| line.contains("[saying]")));
}

#[test]
fn search_with_no_matches_says_so() {
    dicho()
        .args(["search", "notpresent"])
        .assert()
        .success()
        .stdout("No entries match.\n");
}

#[test]
fn categories_and_tags_show_counts() {
    dicho()
        .arg("categories")
        .assert()
        .success()
        .stdout(predicate::str::contains("proverb"))
        .stdout(predicate::str::contains("saying"));
    dicho()
        .arg("tags")
        .assert()
        .success()
        .stdout(predicate::str::contains("optimism  2"));
}

#[test]
fn browse_filters_by_category_and_tag() {
    let output = dicho()
        .args(["browse", "--category", "saying"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 5);
    assert!(text.lines().all(|line| line.contains("[saying]")));

    let output = dicho()
        .args(["browse", "--tag", "optimism"])
        .output()
        .expect("command should run");
    assert_eq!(String::from_utf8_lossy(&output.stdout).lines().count(), 2);
}

#[test]
fn browse_filters_by_difficulty() {
    let output = dicho()
        .args(["browse", "--min-difficulty", "0.5"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 7);
    assert!(text.contains("refran-039"));
}

#[test]
fn filters_with_no_matches_say_so() {
    dicho()
        .args(["browse", "--tag", "zzzz"])
        .assert()
        .success()
        .stdout("No entries match.\n");
}

#[test]
fn invalid_filter_is_rejected() {
    dicho()
        .args(["browse", "--category", "unknown"])
        .assert()
        .failure();
    dicho()
        .args([
            "browse",
            "--min-difficulty",
            "0.9",
            "--max-difficulty",
            "0.1",
        ])
        .assert()
        .failure();
}

#[test]
fn search_accepts_filters() {
    dicho()
        .args(["search", "abarca", "--category", "proverb"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-010"));
    dicho()
        .args(["search", "abarca", "--category", "saying"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No entries match."));
}

#[test]
fn search_ignores_punctuation_in_queries() {
    dicho()
        .args(["search", "Zapatero, a tus zapatos."])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-035"));
}
