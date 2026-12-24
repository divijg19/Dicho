use super::*;

#[test]
fn output_is_plain_text() {
    let dir = temp_data_dir("plain-output");
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .output()
        .expect("command should run");
    assert!(!output.stdout.contains(&0x1b));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn version_flag_reports_package_version() {
    let output = dicho()
        .arg("--version")
        .output()
        .expect("version flag should run");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).expect("version output should be UTF-8"),
        format!("dicho {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_flag_describes_the_project() {
    dicho()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Spanish language companion"))
        .stdout(predicate::str::contains("dicho lesson --mode recall"))
        .stdout(predicate::str::contains(
            "Show today's entry without a prompt",
        ))
        .stdout(predicate::str::contains("repeat").not())
        .stdout(predicate::str::contains(
            "Bare invocations with redirected input or output",
        ))
        .stdout(predicate::str::contains("Discovery:"))
        .stdout(predicate::str::contains("Saved entries:"))
        .stdout(predicate::str::contains("Personal vocabulary:"));
}

#[test]
fn tui_requires_a_terminal() {
    dicho()
        .arg("tui")
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "needs interactive input and output",
        ));
}

#[test]
fn unknown_flag_is_rejected() {
    dicho().arg("--bogus").assert().failure();
}

#[test]
fn completions_are_generated_for_each_shell() {
    for shell in ["bash", "zsh", "fish"] {
        let output = dicho()
            .args(["completions", shell])
            .output()
            .expect("command should run");
        assert!(output.status.success(), "{shell}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("dicho"),
            "{shell}"
        );
    }
}
