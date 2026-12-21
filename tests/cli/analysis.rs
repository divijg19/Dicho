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
fn analyze_ignores_words_without_letters() {
    dicho()
        .args(["analyze", "123", "¡Hola!"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "1 word, 2 syllables, 2.0 per word.",
        ));
}
