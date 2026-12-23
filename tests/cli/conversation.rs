use super::*;

#[test]
fn conversations_run_and_record_history() {
    let dir = temp_data_dir("converse");
    let command = |args: &[&str]| {
        let mut command = dicho();
        command.env("DICHO_DATA_DIR", &dir).args(args);
        command
    };
    command(&["converse", "--list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("restaurante"));
    command(&["converse", "--scenario", "missing"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no scenario with id"));
    command(&["converse", "--scenario", "restaurante"])
        .write_stdin("Para mí, una sopa y un café.\nla cuenta, por favor\nmuchas gracias, adiós\n")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Conversation complete. 3/3 correct.",
        ));
    command(&["history", "--kind", "converse"])
        .assert()
        .success()
        .stdout(predicate::str::contains("converse  restaurante"))
        .stdout(predicate::str::contains("(3/3 correct)"));
    // A hint marks the turn as assisted, and q ends the session.
    command(&["converse", "--scenario", "restaurante"])
        .write_stdin("?\nuna sopa y un café\nq\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Hint:"))
        .stdout(predicate::str::contains("Conversation ended. 0/1 correct."))
        .stdout(predicate::str::contains("1 answered with a hint."));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn chat_uses_the_configured_command() {
    dicho()
        .arg("chat")
        .assert()
        .failure()
        .stderr(predicate::str::contains("DICHO_CHAT_COMMAND"));
    dicho()
        .env("DICHO_CHAT_COMMAND", "tail -n 1")
        .arg("chat")
        .write_stdin("Hola\nq\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Reply: User: Hola"));
    dicho()
        .env("DICHO_CHAT_COMMAND", "cat")
        .args(["chat", "--entry", "refran-001"])
        .write_stdin("Hola\nq\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Más vale tarde que nunca."));
    dicho()
        .env("DICHO_CHAT_COMMAND", "echo no >&2; exit 3")
        .arg("chat")
        .write_stdin("Hola\nq\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("The chat command failed: no"));
}
