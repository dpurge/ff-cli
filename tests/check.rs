mod common;

use common::{TempDir, isolate_environment};
use std::collections::BTreeSet;
use std::process::{Command, Output};

const REAL_DATA_DIR: &str = "/Users/jprusaczyk/Documents/Sources/DPurge/phraseforge-data/dat";

/// Runs `ff check --path <dirs>` from the crate root so paths in the output are stable.
fn check(dirs: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command.current_dir(env!("CARGO_MANIFEST_DIR")).arg("check");
    for dir in dirs {
        command.args(["--path", dir]);
    }
    command.output().expect("failed to run ff")
}

/// Runs `ff check <args>` from the crate root.
fn check_with(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ff"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("check")
        .args(args)
        .output()
        .expect("failed to run ff")
}

fn text_with_slashes(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .replace('\\', "/")
}

#[test]
fn warnings_alone_print_the_warning_and_exit_0() {
    let output = check(&["tests/fixtures/data"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text_with_slashes(&output.stderr), "");
    assert_eq!(
        text_with_slashes(&output.stdout),
        "\
tests/fixtures/data: warning[no-definition-files]: no language definition files found, so language codes were not checked
tests/fixtures/data: warning[no-definition-files]: no script definition files found, so script codes were not checked
tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: \"们 [-men]\" has no \" = translation\"
9 files, 0 errors, 3 warnings
"
    );
}

#[test]
fn bad_fixtures_report_every_problem_on_stdout_and_exit_1() {
    let output = check(&["tests/fixtures/bad"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text_with_slashes(&output.stderr), "");
    assert_eq!(
        text_with_slashes(&output.stdout),
        "\
tests/fixtures/bad: warning[no-definition-files]: no language definition files found, so language codes were not checked
tests/fixtures/bad: warning[no-definition-files]: no script definition files found, so script codes were not checked
tests/fixtures/bad/crlf-bad-header.ff:6: error[header-invalid]: did not find expected ',' or ']' at line 6 column 1, while parsing a flow sequence at line 5 column 11
tests/fixtures/bad/duplicate-section.ff:11: error[duplicate-section]: section \"a01\" appears more than once
tests/fixtures/bad/invalid-utf8.ff:3: error[invalid-utf8]: file is not valid UTF-8: invalid utf-8 sequence of 1 bytes from index 50
tests/fixtures/bad/invalid-yaml.ff:4: error[header-invalid]: did not find expected ',' or ']' at line 4 column 11, while parsing a flow sequence at line 3 column 7
tests/fixtures/bad/missing-data-language.ff:4: error[header-invalid]: data: missing field `language` at line 4 column 3
tests/fixtures/bad/missing-type.ff:1: error[header-invalid]: missing field `type`
tests/fixtures/bad/model-lines.ff:11: warning[model-grammar-tag]: model line \"你好 {interj} = hello\" has a {grammar} tag, which models do not take
tests/fixtures/bad/model-lines.ff:12: warning[vocab-no-translation]: model line \"再见\" has no \" = translation\"
tests/fixtures/bad/unbalanced-bracket.ff:11: error[unbalanced-bracket]: unbalanced {} in \"你好 {interj = hello\"
tests/fixtures/bad/unbalanced-bracket.ff:11: warning[vocab-no-translation]: \"你好 {interj = hello\" has no \" = translation\"
tests/fixtures/bad/unbalanced-bracket.ff:12: error[unbalanced-bracket]: unbalanced [] in \"的 [de = of\"
tests/fixtures/bad/unbalanced-bracket.ff:12: warning[vocab-no-translation]: \"的 [de = of\" has no \" = translation\"
tests/fixtures/bad/unbalanced-bracket.ff:14: warning[vocab-no-translation]: \"giả : to pay [=trả]\" has no \" = translation\"
tests/fixtures/bad/unbalanced-bracket.ff:15: error[unbalanced-bracket]: unbalanced [] in \"hiệu : store, shop [ = sklep\"
tests/fixtures/bad/unbalanced-bracket.ff:15: warning[vocab-no-translation]: \"hiệu : store, shop [ = sklep\" has no \" = translation\"
tests/fixtures/bad/unknown-type.ff: error[unknown-type]: unknown document type \"poem\"
9 files, 10 errors, 8 warnings
"
    );
}

#[test]
fn diagnostics_are_ordered_by_path_across_directories() {
    let output = check(&["tests/fixtures/data", "tests/fixtures/bad"]);

    assert_eq!(output.status.code(), Some(1));
    let stdout = text_with_slashes(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 20, "{stdout}");
    assert!(lines[0].starts_with("tests/fixtures/bad/crlf-bad-header.ff:6:"));
    assert_eq!(lines[19], "18 files, 10 errors, 9 warnings");
}

#[test]
fn bad_fixtures_keep_their_exact_bytes() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bad");
    let crlf = std::fs::read(fixtures.join("crlf-bad-header.ff")).unwrap();
    assert!(crlf.starts_with(b"\xef\xbb\xbf"), "BOM expected");
    assert!(crlf.windows(2).any(|pair| pair == b"\r\n"));
    let invalid = std::fs::read(fixtures.join("invalid-utf8.ff")).unwrap();
    assert!(std::str::from_utf8(&invalid).is_err());
}

#[test]
fn nonexistent_path_fails_with_exit_code_2() {
    let output = check(&["tests/fixtures/does-not-exist"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text_with_slashes(&output.stdout), "");
    assert!(text_with_slashes(&output.stderr).contains("tests/fixtures/does-not-exist"));
}

#[test]
fn missing_path_fails_with_exit_code_2() {
    let home = TempDir::new("check-no-path");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command.arg("check");
    isolate_environment(&mut command, home.path());
    let output = command.output().expect("failed to run ff");

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text_with_slashes(&output.stdout), "");
    assert_eq!(
        text_with_slashes(&output.stderr),
        "ff: error: no data path configured (use --path, PHRASEFORGE_PATH or the config file)\n"
    );
}

const DEMO_WARNING: &str = "tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: \"们 [-men]\" has no \" = translation\"\n";

#[test]
fn positional_id_prints_only_its_documents_and_counts_them() {
    let output = check_with(&[
        "demo-hsk",
        "-p",
        "tests/fixtures/data",
        "-p",
        "tests/fixtures/defs",
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text_with_slashes(&output.stderr), "");
    assert_eq!(
        text_with_slashes(&output.stdout),
        format!("{DEMO_WARNING}2 of 11 files, 0 errors, 1 warning\n")
    );
}

#[test]
fn translation_filter_narrows_to_one_file() {
    let output = check_with(&[
        "demo-hsk",
        "-t",
        "eng",
        "-p",
        "tests/fixtures/data",
        "-p",
        "tests/fixtures/defs",
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text_with_slashes(&output.stdout),
        format!("{DEMO_WARNING}1 of 11 files, 0 errors, 1 warning\n")
    );
}

#[test]
fn language_and_translation_filters_select_without_an_id() {
    let output = check_with(&[
        "-l",
        "cmn",
        "-t",
        "pol",
        "-p",
        "tests/fixtures/data",
        "-p",
        "tests/fixtures/defs",
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text_with_slashes(&output.stdout),
        "1 of 11 files, 0 errors, 0 warnings\n"
    );
}

#[test]
fn single_file_summary_uses_the_singular() {
    let output = check_with(&["-d", "demo-undeclared", "-p", "tests/fixtures/undeclared"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text_with_slashes(&output.stdout),
        "\
tests/fixtures/undeclared: warning[no-definition-files]: no language definition files found, so language codes were not checked
tests/fixtures/undeclared: warning[no-definition-files]: no script definition files found, so script codes were not checked
1 of 1 file, 0 errors, 2 warnings
"
    );
}

#[test]
fn errors_in_other_documents_are_not_printed_and_do_not_set_the_exit_code() {
    let output = check_with(&[
        "demo-hsk",
        "-t",
        "eng",
        "-p",
        "tests/fixtures/data",
        "-p",
        "tests/fixtures/defs",
        "-p",
        "tests/fixtures/bad",
        "-p",
        "tests/fixtures/undeclared",
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text_with_slashes(&output.stdout),
        format!("{DEMO_WARNING}1 of 21 files, 0 errors, 1 warning\n")
    );
}

#[test]
fn errors_in_the_selected_document_are_printed_and_exit_1() {
    let output = check_with(&[
        "demo-undeclared",
        "-p",
        "tests/fixtures/undeclared",
        "-p",
        "tests/fixtures/defs",
    ]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text_with_slashes(&output.stdout),
        "\
tests/fixtures/undeclared/undeclared-codes.ff:4: error[undefined-language]: language \"xxx\" is not defined in any language file
tests/fixtures/undeclared/undeclared-codes.ff:5: error[undefined-script]: script \"yyy\" is not defined in any script file
tests/fixtures/undeclared/undeclared-codes.ff:7: error[undefined-language]: language \"zzz\" is not defined in any language file
tests/fixtures/undeclared/undeclared-codes.ff:8: error[undefined-script]: script \"www\" is not defined in any script file
1 of 3 files, 4 errors, 0 warnings
"
    );
}

#[test]
fn definition_file_diagnostics_are_dropped_with_a_selection() {
    let all = check_with(&["-p", "tests/fixtures/defs", "-p", "tests/fixtures/defs-bad"]);
    assert_eq!(all.status.code(), Some(1));
    assert!(text_with_slashes(&all.stdout).contains("error[duplicate-code]"));

    let output = check_with(&[
        "demo-hsk",
        "-t",
        "eng",
        "-p",
        "tests/fixtures/data",
        "-p",
        "tests/fixtures/defs",
        "-p",
        "tests/fixtures/defs-bad",
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text_with_slashes(&output.stdout),
        format!("{DEMO_WARNING}1 of 17 files, 0 errors, 1 warning\n")
    );
}

#[test]
fn files_with_an_unparsable_header_are_dropped_with_a_selection() {
    let output = check_with(&[
        "dup",
        "-p",
        "tests/fixtures/bad",
        "-p",
        "tests/fixtures/defs",
    ]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text_with_slashes(&output.stdout),
        "\
tests/fixtures/bad/duplicate-section.ff:11: error[duplicate-section]: section \"a01\" appears more than once
1 of 11 files, 1 error, 0 warnings
"
    );
}

#[test]
fn no_definition_files_warnings_are_kept_with_a_selection() {
    let output = check_with(&["-d", "demo-hsk", "-t", "eng", "-p", "tests/fixtures/data"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text_with_slashes(&output.stdout),
        format!(
            "\
tests/fixtures/data: warning[no-definition-files]: no language definition files found, so language codes were not checked
tests/fixtures/data: warning[no-definition-files]: no script definition files found, so script codes were not checked
{DEMO_WARNING}1 of 9 files, 0 errors, 3 warnings
"
        )
    );
}

#[test]
fn a_selection_matching_no_document_fails_with_exit_code_2() {
    let output = check_with(&[
        "nosuch",
        "-l",
        "heb",
        "-t",
        "pol",
        "-p",
        "tests/fixtures/data",
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text_with_slashes(&output.stdout), "");
    assert_eq!(
        text_with_slashes(&output.stderr),
        "ff: error: no document matches 'nosuch' with --language heb --translation pol; run `ff list documents` to see what is available\n"
    );
}

#[test]
fn a_document_id_together_with_the_document_option_is_a_usage_error() {
    let output = check_with(&["a", "-d", "a", "-p", "tests/fixtures/data"]);

    assert_eq!(output.status.code(), Some(2));
}

// Pins the known defects of the real data directory (not the warning count). Update this test
// when the data is fixed.
#[test]
#[ignore = "needs the real data directory"]
fn real_data_directory_only_has_known_errors() {
    let output = check(&[REAL_DATA_DIR]);
    let stdout = text_with_slashes(&output.stdout);

    assert_eq!(output.status.code(), Some(1));

    let mut duplicate_files = BTreeSet::new();
    let mut unbalanced_files = BTreeSet::new();
    let (mut duplicates, mut unbalanced) = (0, 0);
    for line in stdout.lines().filter(|line| line.contains(": error[")) {
        let path = line.split(':').next().unwrap();
        let file = path
            .strip_prefix(REAL_DATA_DIR)
            .unwrap()
            .trim_start_matches('/');
        if line.contains(": error[duplicate-section]: ") {
            duplicates += 1;
            duplicate_files.insert(file);
        } else if line.contains(": error[unbalanced-bracket]: ") {
            unbalanced += 1;
            unbalanced_files.insert(file);
        } else {
            panic!("unexpected error: {line}");
        }
    }
    assert_eq!(duplicates, 13);
    assert_eq!(
        duplicate_files.into_iter().collect::<Vec<_>>(),
        [
            "cmn-hans/hsk-2025-vocabulary-eng-latn.ff",
            "cmn-hans/yuedu-2009-vocabulary-pol-latn.ff",
            "cmn-hant/hsk-2025-vocabulary-eng-latn.ff",
            "heb-hebr/frequency-vocabulary-pol-latn.ff",
        ]
    );
    assert_eq!(unbalanced, 21);
    assert_eq!(
        unbalanced_files.into_iter().collect::<Vec<_>>(),
        [
            "heb-hebr/frequency-vocabulary-pol-latn.ff",
            "spa-latn/top5000-vocabulary-eng-latn.ff",
            "spa-latn/top5000-vocabulary-pol-latn.ff",
            "vie-latn/read-vocabulary-pol-latn.ff",
        ]
    );
}
