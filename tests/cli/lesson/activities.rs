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
        .stdout(predicate::str::contains("with a hint"));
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
