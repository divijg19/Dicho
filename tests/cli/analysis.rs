use super::*;

#[test]
fn analyze_splits_text_into_syllables() {
    dicho()
        .args(["analyze", "Más", "vale", "tarde"])
        .assert()
        .success()
        .stdout(predicate::str::contains("MÁS"))
        .stdout(predicate::str::contains("VA-le"))
        .stdout(predicate::str::contains("TAR-de"))
        .stdout(predicate::str::contains("no accent needed"))
        .stdout(predicate::str::contains(
            "3 words, 5 syllables, 1.7 per word.",
        ));
}

#[test]
fn analyze_accepts_a_curated_entry() {
    dicho()
        .args(["analyze", "refran-001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Más vale tarde que nunca."))
        .stdout(predicate::str::contains(
            "5 words, 8 syllables, 1.6 per word.",
        ))
        .stdout(predicate::str::contains("Vocabulary:"))
        .stdout(predicate::str::contains("vale"))
        .stdout(predicate::str::contains("in text"));
}

#[test]
fn accent_practice_accepts_and_hints_answers() {
    let dir = temp_data_dir("accent-practice");
    let source = dir.join("collection.jsonl");
    let entry = serde_json::json!({
        "id": "accent-entry",
        "es": "La canción es larga.",
        "en": "The song is long.",
        "category": "useful_sentence",
        "source": "Test source",
        "license": "Public domain",
        "translation_status": "draft",
        "vocabulary": [{"term": "canción", "meaning": "song"}]
    });
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command
            .env("DICHO_DATA_DIR", &dir)
            .args(args)
            .arg("--source")
            .arg(&source);
        command
    };
    command(&["accent", "--limit", "1"])
        .write_stdin("?\ncanción\nq\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("It has 2 syllable(s)."))
        .stdout(predicate::str::contains(
            "Accent practice complete. 0/1 correct.",
        ))
        .stdout(predicate::str::contains("Hints used: 1."));
    command(&["accent", "--limit", "1"])
        .write_stdin("cancion\nq\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Not quite."))
        .stdout(predicate::str::contains(
            "Reference: canción · accent required: aguda ending in n",
        ));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn accent_practice_handles_uppercase_accents() {
    let dir = temp_data_dir("accent-uppercase");
    let source = dir.join("collection.jsonl");
    let entry = serde_json::json!({
        "id": "uppercase-accent-entry",
        "es": "Árbol alto.",
        "en": "Tall tree.",
        "category": "useful_sentence",
        "source": "Test source",
        "license": "Public domain",
        "translation_status": "draft",
        "vocabulary": [{"term": "árbol", "meaning": "tree"}]
    });
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["accent", "--limit", "1", "--source"])
        .arg(&source)
        .write_stdin("arbol\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Write \"Arbol\" with its accents"))
        .stdout(predicate::str::contains(
            "Reference: Árbol · accent required: llana ending in l",
        ));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn analyze_and_show_display_grammar() {
    let dir = temp_data_dir("analysis-grammar");
    let source = dir.join("collection.jsonl");
    let entry = serde_json::json!({
        "id": "grammar-entry",
        "es": "El valiente vale mucho.",
        "en": "The brave man is worth a lot.",
        "category": "useful_sentence",
        "source": "Test source",
        "license": "Public domain",
        "translation_status": "draft",
        "vocabulary": [
            {"term": "valiente", "meaning": "brave", "part_of_speech": "adjective"},
            {"term": "vale", "meaning": "it is worth", "lemma": "valer", "part_of_speech": "verb", "tense": "present", "person": "third", "number": "singular"}
        ]
    });
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    dicho()
        .args(["analyze", "grammar-entry", "--source"])
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("adjective"))
        .stdout(predicate::str::contains(
            "verb · present, 3rd singular · from valer",
        ))
        .stdout(predicate::str::contains(
            "Vocabulary: 2 (1 adjective, 1 verb)",
        ));
    dicho()
        .args(["show", "grammar-entry", "--source"])
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("Vocabulary:"))
        .stdout(predicate::str::contains("valiente"))
        .stdout(predicate::str::contains("adjective"))
        .stdout(predicate::str::contains("vale"))
        .stdout(predicate::str::contains("present, 3rd singular"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn analyze_ignores_words_without_letters() {
    dicho()
        .args(["analyze", "123", "¡Hola!"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "1 word, 2 syllables, 2.0 per word.",
        ));
}
