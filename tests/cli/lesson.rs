use super::*;

#[test]
fn choice_restarts_with_the_same_options_and_completes_on_a_nonmatching_choice() {
    let dir = temp_data_dir("choice-restart");
    let source = dir.join("collection.jsonl");
    let mut alternate = source_entry("second-entry");
    alternate["en"] = "Another translation.".into();
    fs::write(
        &source,
        format!("{}\n{alternate}\n", source_entry("first-entry")),
    )
    .unwrap();
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };
    let first = lesson()
        .args(["--mode", "choice"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Elige · Choose the translation"))
        .stdout(predicate::str::contains("Reference:").not());
    let state_path = dir.join("lessons.json");
    let pending = fs::read_to_string(&state_path).unwrap();
    let second = lesson().write_stdin("").assert().success();
    assert_eq!(
        lesson_prompt(second.get_output()),
        lesson_prompt(first.get_output())
    );
    assert_eq!(fs::read_to_string(&state_path).unwrap(), pending);
    let state: serde_json::Value = serde_json::from_str(&pending).unwrap();
    let day = state["days"].as_object().unwrap().values().next().unwrap();
    let record = day.as_object().unwrap().values().next().unwrap();
    let reference = match record["entry_id"].as_str().unwrap() {
        "first-entry" => "Custom translation.",
        "second-entry" => "Another translation.",
        id => panic!("unexpected entry {id}"),
    };
    let output = String::from_utf8_lossy(&first.get_output().stdout);
    let wrong_number = if output.contains(&format!("  1. {reference}")) {
        2
    } else {
        1
    };
    let right_number = if wrong_number == 1 { 2 } else { 1 };
    lesson()
        .write_stdin(format!("\nwords\n0\n3\n{wrong_number}\n{right_number}\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Choose 1-2").count(5))
        .stdout(predicate::str::contains("Review 1/1"))
        .stdout(predicate::str::contains(
            "Not quite. The matching option is",
        ))
        .stdout(predicate::str::contains(format!("Reference: {reference}")))
        .stdout(predicate::str::contains("Repaso"))
        .stdout(predicate::str::contains(
            "needs review, reviewed: needs review",
        ))
        .stdout(predicate::str::contains("Lesson complete."));
    lesson().assert().success().stdout(predicate::str::contains(
        "Today's lesson is already complete.",
    ));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn choice_without_distinct_alternatives_falls_back_to_read() {
    let dir = temp_data_dir("choice-fallback");
    let source = dir.join("collection.jsonl");
    let mut duplicate = source_entry("second-entry");
    duplicate["en"] = " CUSTOM   TRANSLATION. ".into();
    fs::write(
        &source,
        format!("{}\n{duplicate}\n", source_entry("first-entry")),
    )
    .unwrap();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["lesson", "--mode", "choice", "--source"])
        .arg(&source)
        .write_stdin("\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("No distinct translation choices"))
        .stdout(predicate::str::contains("Press Enter to finish"))
        .stdout(predicate::str::contains("Lesson complete."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn vocabulary_restarts_without_revealing_the_gloss_or_changing_personal_vocabulary() {
    let dir = temp_data_dir("lesson-vocabulary");
    let source = dir.join("collection.jsonl");
    write_source(&source, "vocabulary-entry");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };
    let gloss = predicate::str::contains("short group of words");
    lesson()
        .args(["--mode", "vocabulary"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Vocabulario · Recall the meaning"))
        .stdout(predicate::str::contains("Custom phrase."))
        .stdout(predicate::str::contains("Featured term: phrase"))
        .stdout(predicate::str::contains("Custom translation.").not())
        .stdout(gloss.clone().not());
    lesson()
        .write_stdin("\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("What does the term mean").count(2))
        .stdout(gloss.not())
        .stdout(predicate::str::contains("Lesson complete.").not());

    let answer = "short group of words";
    lesson()
        .write_stdin(format!("{answer}\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Your answer matches the reference.",
        ))
        .stdout(predicate::str::contains("Reference: short group of words"))
        .stdout(predicate::str::contains("Lesson complete."));
    let state = fs::read_to_string(dir.join("lessons.json")).expect("saved lesson");
    assert!(!state.contains(answer));
    assert!(!dir.join("vocabulary.json").exists());
    fs::remove_dir_all(dir).ok();
}

#[test]
fn recall_resumes_the_saved_mode_and_reveals_reference_only_after_an_answer() {
    let dir = temp_data_dir("recall-restart");
    let source = dir.join("collection.jsonl");
    write_source(&source, "recall-entry");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };
    let spanish = predicate::str::contains("Custom phrase.");
    lesson()
        .args(["--mode", "recall"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Custom translation."))
        .stdout(predicate::str::contains("Translation status: draft"))
        .stdout(spanish.clone().not());
    let path = dir.join("lessons.json");
    let pending = fs::read(&path).expect("saved recall lesson");
    lesson()
        .args(["--mode", "read"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already in recall mode"));
    lesson()
        .write_stdin("\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the Spanish entry").count(2))
        .stdout(spanish.not());
    assert_eq!(fs::read(&path).unwrap(), pending);

    let answer = "Different wording.";
    lesson()
        .write_stdin(format!("{answer}\nphrase\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Other wording may also be valid."))
        .stdout(predicate::str::contains("Reference: Custom phrase."))
        .stdout(predicate::str::contains("Repaso"))
        .stdout(predicate::str::contains("needs review, reviewed: correct"))
        .stdout(predicate::str::contains("Lesson complete."));
    assert!(!fs::read_to_string(path).unwrap().contains(answer));
    lesson().assert().success().stdout(predicate::str::contains(
        "Today's lesson is already complete.",
    ));
    fs::remove_dir_all(dir).ok();
}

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
    assert!(!dir.join("history.jsonl").exists());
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
fn cloze_hides_the_term_and_accepts_a_folded_answer() {
    let dir = temp_data_dir("lesson-cloze");
    let source = dir.join("collection.jsonl");
    let entry = serde_json::json!({
        "id": "cloze-entry",
        "es": "El día es largo.",
        "en": "The day is long.",
        "category": "useful_sentence",
        "source": "Test source",
        "license": "Public domain",
        "translation_status": "draft",
        "vocabulary": [{"term": "día", "meaning": "day"}]
    });
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };

    lesson()
        .args(["--mode", "cloze"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("El ____ es largo."))
        .stdout(predicate::str::contains("The day is long."))
        .stdout(predicate::str::contains("El día es largo.").not());
    lesson()
        .args(["--mode", "cloze"])
        .write_stdin("?\ndia\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Hint: Starts with 'd'"))
        .stdout(predicate::str::contains("Reference: día"))
        .stdout(predicate::str::contains("Lesson complete."));
    assert!(
        !fs::read_to_string(dir.join("lessons.json"))
            .unwrap()
            .contains("dia")
    );
    fs::remove_dir_all(dir).ok();
}

#[test]
fn matching_pairs_english_and_spanish_and_completes() {
    let dir = temp_data_dir("lesson-matching");
    let source = dir.join("collection.jsonl");
    let collection: Vec<String> = (1..=4)
        .map(|number| {
            serde_json::json!({
                "id": format!("entry-{number}"),
                "es": format!("Phrase {number}."),
                "en": format!("Translation {number}."),
                "category": "useful_sentence",
                "source": "Test source",
                "license": "Public domain",
                "translation_status": "draft",
                "vocabulary": [{"term": "phrase", "meaning": "phrase"}]
            })
            .to_string()
        })
        .collect();
    fs::write(&source, format!("{}\n", collection.join("\n"))).expect("source should be written");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };

    let first = lesson()
        .args(["--mode", "matching"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Empareja · Match the pairs"))
        .stdout(predicate::str::contains("Lesson complete.").not());
    let text = String::from_utf8_lossy(&first.get_output().stdout);
    let (mut spanish, mut english) = (Vec::new(), Vec::new());
    for line in text.lines().map(str::trim) {
        if let Some((number, value)) = line.split_once(". ")
            && number.chars().all(|character| character.is_ascii_digit())
        {
            if value.starts_with("Translation ") {
                english.push(value.to_owned());
            } else if value.starts_with("Phrase ") {
                spanish.push(value.to_owned());
            }
        }
    }
    assert_eq!((spanish.len(), english.len()), (4, 4));
    let answers: Vec<String> = spanish
        .iter()
        .map(|spanish| {
            let number = spanish
                .strip_prefix("Phrase ")
                .expect("phrase")
                .trim_end_matches('.');
            let translation = format!("Translation {number}.");
            (english
                .iter()
                .position(|english| *english == translation)
                .expect("translation")
                + 1)
            .to_string()
        })
        .collect();

    lesson()
        .write_stdin(format!("{}\n", answers.join("\n")))
        .assert()
        .success()
        .stdout(predicate::str::contains("All pairs matched. 0 mistakes."))
        .stdout(predicate::str::contains("Lesson complete."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn order_reprompts_and_completes_with_the_correct_sequence() {
    let dir = temp_data_dir("lesson-order");
    let source = dir.join("collection.jsonl");
    let entry = serde_json::json!({
        "id": "order-entry",
        "es": "Uno dos tres.",
        "en": "One two three.",
        "category": "useful_sentence",
        "source": "Test source",
        "license": "Public domain",
        "translation_status": "draft",
        "vocabulary": [{"term": "uno", "meaning": "one"}]
    });
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };

    let first = lesson()
        .args(["--mode", "order"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Ordena · Rebuild the sentence"))
        .stdout(predicate::str::contains("Reference:").not());
    let text = String::from_utf8_lossy(&first.get_output().stdout);
    let words = ["Uno", "dos", "tres"];
    let displayed: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            let (number, word) = line.split_once(". ")?;
            number
                .chars()
                .all(|character| character.is_ascii_digit())
                .then_some(word)
        })
        .collect();
    assert_eq!(displayed.len(), words.len());
    let answer: Vec<String> = words
        .iter()
        .map(|word| {
            (displayed
                .iter()
                .position(|shown| shown == word)
                .expect("word")
                + 1)
            .to_string()
        })
        .collect();

    lesson()
        .args(["--mode", "order"])
        .write_stdin(format!("1\n{}\n", answer.join(" ")))
        .assert()
        .success()
        .stdout(predicate::str::contains("Enter all 3 numbers; you gave 1."))
        .stdout(predicate::str::contains(
            "Your order matches the reference.",
        ))
        .stdout(predicate::str::contains("Lesson complete."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn guess_hides_the_word_and_completes_when_letters_are_found() {
    let dir = temp_data_dir("lesson-guess");
    let source = dir.join("collection.jsonl");
    let entry = serde_json::json!({
        "id": "guess-entry",
        "es": "La casa es grande.",
        "en": "The house is big.",
        "category": "useful_sentence",
        "source": "Test source",
        "license": "Public domain",
        "translation_status": "draft",
        "vocabulary": [{"term": "casa", "meaning": "house"}]
    });
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };

    lesson()
        .args(["--mode", "guess"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Adivina · Guess the word"))
        .stdout(predicate::str::contains("Clue: house"))
        .stdout(predicate::str::contains("_ _ _ _   mistakes 0/6"))
        .stdout(predicate::str::contains("You guessed it").not());
    lesson()
        .args(["--mode", "guess"])
        .write_stdin("c\na\ns\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("You guessed it: casa"))
        .stdout(predicate::str::contains("Lesson complete."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn recall_direction_chooses_the_prompt_language() {
    let dir = temp_data_dir("lesson-direction");
    let source = dir.join("collection.jsonl");
    write_source(&source, "direction-entry");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };

    lesson()
        .args(["--mode", "recall", "--direction", "es-en"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the English translation"))
        .stdout(predicate::str::contains("Custom phrase."));
    // A resume keeps the saved direction; an explicit flag still wins.
    lesson()
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the English translation"));
    lesson()
        .args(["--direction", "en-es"])
        .write_stdin("q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write the Spanish entry"));
    lesson()
        .args(["--direction", "es-en"])
        .write_stdin("custom TRANSLATION\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Reference: Custom translation."))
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
            "No saved entries. Save one with 'dicho save <id>'.",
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
            "Saved entries are not in this collection",
        ));
    command()
        .args(["lesson", "--from", "vocab"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("No vocabulary items are linked"));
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
        .stderr(predicate::str::contains("No saved entries."));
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

#[test]
fn hint_use_appears_in_the_summary() {
    let dir = temp_data_dir("lesson-hint-summary");
    let source = dir.join("collection.jsonl");
    write_source(&source, "hint-entry");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["lesson", "--source"])
        .arg(&source)
        .args(["--mode", "recall"])
        .write_stdin("?\nCustom phrase.\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Hint:"))
        .stdout(predicate::str::contains("Recuerda"))
        .stdout(predicate::str::contains("with hint"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn a_missed_recall_is_reviewed_with_cloze() {
    let dir = temp_data_dir("lesson-adaptive-repaso");
    let source = dir.join("collection.jsonl");
    write_source(&source, "adaptive-entry");
    let lesson = || {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(["lesson", "--source"])
            .arg(&source);
        command
    };

    lesson()
        .args(["--mode", "recall"])
        .write_stdin("wrong answer\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Repaso"))
        .stdout(predicate::str::contains("Review 1/1"))
        .stdout(predicate::str::contains("Lesson complete.").not());
    lesson()
        .write_stdin("phrase\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Review 1/1"))
        .stdout(predicate::str::contains("Lesson complete."));
    fs::remove_dir_all(dir).ok();
}

fn lesson_prompt(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout)
        .split("(q to quit):")
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn write_source(path: &std::path::Path, id: &str) {
    fs::write(path, format!("{}\n", source_entry(id))).expect("source should be written");
}

fn source_entry(id: &str) -> serde_json::Value {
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
