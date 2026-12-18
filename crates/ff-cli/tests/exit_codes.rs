//! One case per exit code of `ff`: 0 success, 1 data errors, 2 usage, 3 configuration, 4 runtime.

mod common;

use common::{TempDir, isolate_environment};
use std::process::Command;

const DATA: &str = "tests/fixtures/data";

/// Runs `ff <args>` from the crate root with an isolated environment (no data path configured).
fn exit_code(args: &[&str]) -> Option<i32> {
    let home = TempDir::new("exit-codes");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command.current_dir(env!("CARGO_MANIFEST_DIR")).args(args);
    isolate_environment(&mut command, home.path());
    command.output().expect("failed to run ff").status.code()
}

#[test]
fn exit_0_when_the_command_succeeds() {
    assert_eq!(exit_code(&["list", "documents", "-p", DATA]), Some(0));
}

#[test]
fn exit_1_when_check_finds_errors_in_the_data() {
    assert_eq!(exit_code(&["check", "-p", "tests/fixtures/bad"]), Some(1));
}

#[test]
fn exit_2_for_a_clap_usage_error() {
    assert_eq!(exit_code(&["no-such-command"]), Some(2));
    assert_eq!(exit_code(&["list", "documents", "--no-such-flag"]), Some(2));
}

#[test]
fn exit_2_for_a_selection_that_matches_nothing() {
    assert_eq!(
        exit_code(&["check", "no-such-document", "-p", DATA]),
        Some(2)
    );
}

#[test]
fn exit_3_when_no_data_path_is_configured() {
    assert_eq!(exit_code(&["list", "documents"]), Some(3));
}

#[test]
fn exit_4_when_the_data_directory_cannot_be_read() {
    assert_eq!(
        exit_code(&["list", "documents", "-p", "tests/fixtures/does-not-exist"]),
        Some(4)
    );
}
