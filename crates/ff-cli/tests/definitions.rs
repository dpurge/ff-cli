use std::path::Path;
use std::process::{Command, Output};

/// Runs `ff <args> --path <dirs>` from the crate root so paths in the output are stable.
fn ff(args: &[&str], dirs: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command.current_dir(env!("CARGO_MANIFEST_DIR")).args(args);
    for dir in dirs {
        command.args(["--path", dir]);
    }
    command.output().expect("failed to run ff")
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .replace('\\', "/")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone())
        .unwrap()
        .replace('\\', "/")
}

const DATA: &str = "tests/fixtures/data";
const DEFS: &str = "tests/fixtures/defs";

#[test]
fn definition_fixtures_keep_their_line_endings() {
    let defs = Path::new(env!("CARGO_MANIFEST_DIR")).join(DEFS);
    let languages = std::fs::read(defs.join("languages.ff")).unwrap();
    let scripts = std::fs::read(defs.join("scripts.ff")).unwrap();
    assert!(languages.windows(2).any(|pair| pair == b"\r\n"));
    assert!(!scripts.contains(&b'\r'));
}

#[test]
fn data_with_its_definitions_checks_clean() {
    let output = ff(&["check"], &[DATA, DEFS]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr_of(&output), "");
    assert_eq!(
        stdout_of(&output),
        "\
tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: \"们 [-men]\" has no \" = translation\"
11 files, 0 errors, 1 warning
"
    );
}

#[test]
fn undeclared_codes_are_reported_at_the_header_line_of_each_field() {
    let output = ff(&["check"], &["tests/fixtures/undeclared", DEFS]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout_of(&output),
        "\
tests/fixtures/undeclared/undeclared-codes.ff:4: error[undefined-language]: language \"xxx\" is not defined in any language file
tests/fixtures/undeclared/undeclared-codes.ff:5: error[undefined-script]: script \"yyy\" is not defined in any script file
tests/fixtures/undeclared/undeclared-codes.ff:7: error[undefined-language]: language \"zzz\" is not defined in any language file
tests/fixtures/undeclared/undeclared-codes.ff:8: error[undefined-script]: script \"www\" is not defined in any script file
3 files, 4 errors, 0 warnings
"
    );
}

#[test]
fn duplicate_code_within_a_file_is_reported_at_the_second_definition() {
    let output = ff(&["check"], &["tests/fixtures/defs-bad/within"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout_of(&output),
        "\
tests/fixtures/defs-bad/within: warning[no-definition-files]: no script definition files found, so script codes were not checked
tests/fixtures/defs-bad/within/languages.ff:7: error[duplicate-code]: language code \"heb\" is already defined at tests/fixtures/defs-bad/within/languages.ff:3
1 file, 1 error, 1 warning
"
    );
}

#[test]
fn duplicate_code_across_files_is_reported_in_the_later_file() {
    let output = ff(&["check"], &["tests/fixtures/defs-bad/across"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout_of(&output),
        "\
tests/fixtures/defs-bad/across: warning[no-definition-files]: no script definition files found, so script codes were not checked
tests/fixtures/defs-bad/across/b-languages.ff:5: error[duplicate-code]: language code \"heb\" is already defined at tests/fixtures/defs-bad/across/a-languages.ff:3
2 files, 1 error, 1 warning
"
    );
}

#[test]
fn invalid_definition_files_are_reported_and_the_valid_items_still_count() {
    let output = ff(&["check"], &["tests/fixtures/defs-bad/invalid"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout_of(&output),
        "\
tests/fixtures/defs-bad/invalid: warning[no-definition-files]: no language definition files found, so language codes were not checked
tests/fixtures/defs-bad/invalid/broken-yaml.ff:3: error[definition-invalid]: did not find expected ',' or ']' at line 3 column 1, while parsing a flow sequence at line 2 column 8
tests/fixtures/defs-bad/invalid/items-not-list.ff:2: error[definition-invalid]: `items` must be a list of {code, name, description}
tests/fixtures/defs-bad/invalid/missing-name.ff:5: error[definition-invalid]: item has a missing or empty `name`
3 files, 3 errors, 1 warning
"
    );
}

#[test]
fn data_alone_warns_once_per_kind_on_the_first_directory() {
    let output = ff(&["check"], &[DATA]);

    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout_of(&output);
    let warnings: Vec<&str> = stdout
        .lines()
        .filter(|line| line.contains("[no-definition-files]"))
        .collect();
    assert_eq!(
        warnings,
        [
            "tests/fixtures/data: warning[no-definition-files]: no language definition files found, so language codes were not checked",
            "tests/fixtures/data: warning[no-definition-files]: no script definition files found, so script codes were not checked",
        ]
    );
}

#[test]
fn only_the_kind_without_definition_files_warns_and_the_other_is_checked() {
    let output = ff(&["check"], &[DATA, "tests/fixtures/defs-languages-only"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        "\
tests/fixtures/data: warning[no-definition-files]: no script definition files found, so script codes were not checked
tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: \"们 [-men]\" has no \" = translation\"
10 files, 0 errors, 2 warnings
"
    );
}

#[test]
fn only_the_declared_kind_is_checked_for_undefined_codes() {
    let output = ff(
        &["check"],
        &[
            "tests/fixtures/undeclared",
            "tests/fixtures/defs-languages-only",
        ],
    );

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout_of(&output),
        "\
tests/fixtures/undeclared: warning[no-definition-files]: no script definition files found, so script codes were not checked
tests/fixtures/undeclared/undeclared-codes.ff:4: error[undefined-language]: language \"xxx\" is not defined in any language file
tests/fixtures/undeclared/undeclared-codes.ff:7: error[undefined-language]: language \"zzz\" is not defined in any language file
2 files, 2 errors, 1 warning
"
    );
}

#[test]
fn list_languages_counts_documents_and_entries_per_declared_code() {
    let output = ff(&["list", "languages"], &[DATA, DEFS]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr_of(&output), "0 errors, 1 warning; run ff check\n");
    assert_eq!(
        stdout_of(&output),
        "\
CODE  NAME        DOCUMENTS  ENTRIES
cmn   Mandarin    4          6
eng   English     0          0
heb   Hebrew      2          5
ind   Indonesian  2          0
pol   Polish      0          0
yue   Cantonese   1          0
"
    );
}

#[test]
fn list_scripts_counts_documents_and_entries_per_declared_code() {
    let output = ff(&["list", "scripts"], &[DATA, DEFS]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        "\
CODE  NAME             DOCUMENTS  ENTRIES
hans  Simplified Han   3          6
hant  Traditional Han  2          0
hebr  Hebrew           2          5
latn  Latin            2          0
"
    );
}

#[test]
fn list_without_definition_files_prints_nothing_and_exits_0() {
    for kind in ["languages", "scripts"] {
        let output = ff(&["list", kind], &[DATA]);

        assert_eq!(output.status.code(), Some(0), "{kind}");
        assert_eq!(stdout_of(&output), "", "{kind}");
        assert_eq!(stderr_of(&output), "0 errors, 1 warning; run ff check\n");
    }
}

#[test]
fn list_shows_a_code_defined_twice_once() {
    let output = ff(&["list", "languages"], &["tests/fixtures/defs-bad/within"]);

    assert_eq!(
        stdout_of(&output),
        "\
CODE  NAME     DOCUMENTS  ENTRIES
eng   English  0          0
heb   Hebrew   0          0
"
    );
}

#[test]
fn definition_files_are_not_documents() {
    let output = ff(&["list", "documents"], &[DATA, DEFS]);

    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout_of(&output);
    assert_eq!(stdout.lines().count(), 10, "{stdout}");
    assert!(!stdout.contains("tests/fixtures/defs/"));
}
