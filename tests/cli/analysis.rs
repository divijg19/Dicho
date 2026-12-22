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
            {"term": "vale", "meaning": "it is worth", "lemma": "valer", "part_of_speech": "verb"}
        ]
    });
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    dicho()
        .args(["analyze", "grammar-entry", "--source"])
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("adjective"))
        .stdout(predicate::str::contains("verb · from valer"));
    dicho()
        .args(["show", "grammar-entry", "--source"])
        .arg(&source)
        .assert()
        .success()
        .stdout(predicate::str::contains("Grammar: adjective"));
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
