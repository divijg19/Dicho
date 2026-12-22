use super::*;

#[test]
fn browse_lists_all_entries() {
    let output = dicho().arg("browse").output().expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 100);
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
fn browse_pages_results_with_a_footer() {
    let text = |args: &[&str]| {
        let output = dicho().args(args).output().expect("command should run");
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let all = text(&["browse"]);
    assert_eq!(all.lines().count(), 100);
    let page = text(&["browse", "--limit", "5", "--offset", "2"]);
    assert_eq!(page.lines().count(), 6);
    assert_eq!(page.lines().next(), all.lines().nth(2));
    assert!(page.ends_with("Showing 3-7 of 100 entries.\n"));
    assert!(
        text(&["browse", "--offset", "200"]).contains("No entries at offset 200 (100 available).")
    );
}

#[test]
fn search_with_no_matches_says_so() {
    dicho()
        .args(["search", "notpresent"])
        .assert()
        .success()
        .stdout("No entries match. Try fewer filters or 'dicho browse'.\n");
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
        .stdout(predicate::str::contains("optimism "));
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
        .stdout("No entries match. Try fewer filters or 'dicho browse'.\n");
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

#[test]
fn related_ranks_other_entries() {
    let output = dicho()
        .args(["related", "refran-001", "--limit", "3"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Related to refran-001:"));
    let results: Vec<&str> = text
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().next().expect("id"))
        .collect();
    assert!(!results.is_empty() && results.len() <= 3);
    assert!(!results.contains(&"refran-001"));
}

#[test]
fn browse_can_sort_by_difficulty_or_length() {
    let text = |args: &[&str]| {
        let output = dicho().args(args).output().expect("command should run");
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let difficulties: Vec<f32> = text(&["browse", "--sort", "difficulty", "--limit", "5"])
        .lines()
        .filter(|line| line.contains("difficulty "))
        .map(|line| line.rsplit("difficulty ").next().unwrap().parse().unwrap())
        .collect();
    assert!(difficulties.windows(2).all(|pair| pair[0] <= pair[1]));
    let lengths: Vec<usize> = text(&["browse", "--sort", "length", "--limit", "5"])
        .lines()
        .filter(|line| line.contains("difficulty "))
        .map(|line| line.split("  ").nth(1).unwrap().chars().count())
        .collect();
    assert!(lengths.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn show_suggests_related_entries() {
    let output = dicho()
        .args(["show", "refran-001"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    let related = text
        .lines()
        .find(|line| line.trim_start().starts_with("Related: "))
        .expect("related line");
    assert!(!related.contains("refran-001"));
}

#[test]
fn interactive_browse_reads_and_pages() {
    let output = dicho()
        .args(["browse", "--interactive"])
        .write_stdin("1\n\nn\n999\n/nunca\nq\n")
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Browse 1-10 of 100"));
    assert!(text.contains("Spanish entry"));
    assert!(text.contains("Browse 11-20 of 100"));
    assert!(text.contains("Enter a listed number, n, p, s, /text or q."));
    assert!(text.contains("Browse 1-2 of 2"));
}
