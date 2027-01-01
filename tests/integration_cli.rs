use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn plain_mode_honors_explicit_utc_time() {
    let temp_dir = tempfile::tempdir().unwrap();
    // Zones without daylight saving, so the expected times hold all year.
    Command::cargo_bin("ztl")
        .unwrap()
        .arg("--config")
        .arg(temp_dir.path().join("config.toml"))
        .args([
            "--plain",
            "--zones",
            "Asia/Kolkata,Asia/Tokyo",
            "--time",
            "08:15",
            "--nhours",
            "8",
            "--width",
            "72",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Asia/Kolkata"))
        .stdout(predicate::str::contains("Asia/Tokyo"))
        .stdout(predicate::str::contains("13:45"))
        .stdout(predicate::str::contains("17:15"));
}

#[test]
fn invalid_startup_input_exits_before_entering_tui_mode() {
    Command::cargo_bin("ztl")
        .unwrap()
        .args(["--zone", "Mars/Olympus"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown place or timezone"));
}

#[test]
fn places_are_accepted_as_plain_arguments() {
    let temp_dir = tempfile::tempdir().unwrap();
    let ztl = |args: &[&str]| {
        Command::cargo_bin("ztl")
            .unwrap()
            .arg("--config")
            .arg(temp_dir.path().join("config.toml"))
            .args(args)
            .assert()
    };
    ztl(&["--plain", "--time", "08:15", "osaka", "Mum=Mumbai"])
        .success()
        .stdout(predicate::str::contains("Osaka:"))
        .stdout(predicate::str::contains("Mum:"))
        .stdout(predicate::str::contains("17:15"))
        .stdout(predicate::str::contains("13:45"));
    ztl(&["--plain", "San Fran"])
        .failure()
        .stderr(predicate::str::contains("Did you mean San Francisco?"));
    ztl(&["list"])
        .success()
        .stdout(predicate::str::contains("Europe/London"));
}
