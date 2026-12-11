mod common;

use common::{TempDir, isolate_environment};
use std::path::Path;
use std::process::{Command, Output};

const REAL_DATA_DIR: &str = "/Users/jprusaczyk/Documents/Sources/DPurge/phraseforge-data/dat";

/// Runs `ff list documents --path <dirs>` from the crate root so paths in the output are stable.
fn list_documents(dirs: &[&str]) -> Output {
    list_documents_with(dirs, &[])
}

fn list_documents_with(dirs: &[&str], filters: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["list", "documents"])
        .args(filters);
    for dir in dirs {
        command.args(["--path", dir]);
    }
    command.output().expect("failed to run ff")
}

fn stdout_with_slashes(output: &Output) -> String {
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .replace('\\', "/")
}

fn stderr_with_slashes(output: &Output) -> String {
    String::from_utf8(output.stderr.clone())
        .unwrap()
        .replace('\\', "/")
}

#[test]
fn lists_fixture_documents_sorted_by_path() {
    let output = list_documents(&["tests/fixtures/data"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stderr_with_slashes(&output),
        "0 errors, 1 warning; run ff check\n"
    );
    assert_eq!(
        stdout_with_slashes(&output),
        "\
DOCUMENT         TYPE        DATA      TRANSLATION  SECTIONS  ITEMS  PATH
demo-cmn         text        cmn-hans  eng-latn     2         3      tests/fixtures/data/cmn-hans/demo-text-eng-latn.ff
demo-hsk         vocabulary  cmn-hans  eng-latn     2         5      tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
demo-hsk         vocabulary  cmn-hans  pol-latn     1         1      tests/fixtures/data/cmn-hans/demo-vocabulary-pol-latn.ff
demo-isaenko     dialog      cmn-hant  -            1         3      tests/fixtures/data/cmn-hant/demo-dialog-speakerless.ff
demo-model       model       heb-hebr  eng-latn     1         2      tests/fixtures/data/heb-hebr/demo-model-eng-latn.ff
demo-heb         vocabulary  heb-hebr  eng-latn     2         3      tests/fixtures/data/heb-hebr/demo-vocabulary-eng-latn.ff
demo-ind         dialog      ind-latn  -            1         2      tests/fixtures/data/ind-latn/demo-dialog.ff
demo-soravia     text        ind-latn  -            2         3      tests/fixtures/data/ind-latn/demo-soravia-text.ff
demo-colloquial  dialog      yue-hant  -            2         4      tests/fixtures/data/yue-hant/demo-colloquial-dialog.ff
"
    );
}

#[test]
fn crlf_fixture_stays_crlf() {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/data/heb-hebr/demo-vocabulary-eng-latn.ff"),
    )
    .unwrap();
    assert!(bytes.windows(2).any(|pair| pair == b"\r\n"));
}

#[test]
fn bad_files_are_counted_on_stderr_and_listing_continues() {
    let output = list_documents(&["tests/fixtures/data", "tests/fixtures/bad"]);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout_with_slashes(&output).contains("demo-heb"));
    assert_eq!(
        stderr_with_slashes(&output),
        "10 errors, 7 warnings; run ff check\n"
    );
}

/// The `DOCUMENT`/`DATA`/`TRANSLATION`/`PATH` cells of each row, to keep filter tests short.
fn rows_of(output: &Output) -> Vec<String> {
    stdout_with_slashes(output)
        .lines()
        .skip(1)
        .map(|line| {
            let cells: Vec<&str> = line.split_whitespace().collect();
            format!("{} {} {}", cells[0], cells[2], cells[3])
        })
        .collect()
}

#[test]
fn each_filter_alone_narrows_the_rows() {
    let cases: [(&[&str], &[&str]); 4] = [
        (
            &["--language", "heb"],
            &["demo-model heb-hebr eng-latn", "demo-heb heb-hebr eng-latn"],
        ),
        (
            &["--script", "latn"],
            &["demo-ind ind-latn -", "demo-soravia ind-latn -"],
        ),
        (&["--translation", "pol"], &["demo-hsk cmn-hans pol-latn"]),
        (
            &["--document", "demo-hsk"],
            &["demo-hsk cmn-hans eng-latn", "demo-hsk cmn-hans pol-latn"],
        ),
    ];
    for (filters, expected) in cases {
        let output = list_documents_with(&["tests/fixtures/data"], filters);
        assert_eq!(output.status.code(), Some(0), "{filters:?}");
        assert_eq!(rows_of(&output), expected, "{filters:?}");
    }
}

#[test]
fn short_options_and_the_positional_id_select_like_the_long_options() {
    let cases: [(&[&str], &[&str]); 5] = [
        (
            &["demo-hsk"],
            &["demo-hsk cmn-hans eng-latn", "demo-hsk cmn-hans pol-latn"],
        ),
        (
            &["-d", "demo-hsk"],
            &["demo-hsk cmn-hans eng-latn", "demo-hsk cmn-hans pol-latn"],
        ),
        (
            &["-l", "heb"],
            &["demo-model heb-hebr eng-latn", "demo-heb heb-hebr eng-latn"],
        ),
        (&["-t", "pol"], &["demo-hsk cmn-hans pol-latn"]),
        (&["demo-hsk", "-t", "eng"], &["demo-hsk cmn-hans eng-latn"]),
    ];
    for (selection, expected) in cases {
        let output = list_documents_with(&["tests/fixtures/data"], selection);
        assert_eq!(output.status.code(), Some(0), "{selection:?}");
        assert_eq!(rows_of(&output), expected, "{selection:?}");
    }
}

#[test]
fn short_path_works_before_and_after_the_subcommand() {
    let after = list_documents_with(&[], &["-p", "tests/fixtures/data"]);
    let before = Command::new(env!("CARGO_BIN_EXE_ff"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["-p", "tests/fixtures/data", "list", "documents"])
        .output()
        .expect("failed to run ff");

    assert_eq!(after.status.code(), Some(0));
    assert_eq!(rows_of(&after).len(), 9);
    assert_eq!(stdout_with_slashes(&before), stdout_with_slashes(&after));
}

#[test]
fn positional_id_together_with_document_option_is_a_usage_error_even_when_equal() {
    let output = list_documents_with(&["tests/fixtures/data"], &["demo-hsk", "-d", "demo-hsk"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_with_slashes(&output), "");
    assert!(
        stderr_with_slashes(&output)
            .contains("the argument '[DOCUMENT]' cannot be used with '--document <DOCUMENT>'")
    );
}

#[test]
fn unknown_positional_id_prints_nothing_and_exits_0() {
    let output = list_documents_with(&["tests/fixtures/data"], &["demo"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_with_slashes(&output), "");
}

#[test]
fn filters_combine_with_and() {
    let output = list_documents_with(
        &["tests/fixtures/data"],
        &[
            "--language",
            "cmn",
            "--translation",
            "eng",
            "--document",
            "demo-hsk",
        ],
    );

    assert_eq!(rows_of(&output), ["demo-hsk cmn-hans eng-latn"]);
}

#[test]
fn translation_filter_skips_documents_without_translation() {
    let output = list_documents_with(&["tests/fixtures/data"], &["--translation", "ind"]);

    assert_eq!(stdout_with_slashes(&output), "");
}

#[test]
fn no_match_prints_nothing_and_exits_0() {
    let output = list_documents_with(&["tests/fixtures/data"], &["--language", "xxx"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_with_slashes(&output), "");
    assert_eq!(
        stderr_with_slashes(&output),
        "0 errors, 1 warning; run ff check\n"
    );
}

#[test]
fn missing_path_fails_with_exit_code_2() {
    let home = TempDir::new("list-no-path");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command.args(["list", "documents"]);
    isolate_environment(&mut command, home.path());
    let output = command.output().expect("failed to run ff");

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "ff: error: no data path configured (use --path, PHRASEFORGE_PATH or the config file)\n"
    );
}

#[test]
fn nonexistent_path_fails_with_exit_code_2() {
    let output = list_documents(&["tests/fixtures/does-not-exist"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr_with_slashes(&output).contains("tests/fixtures/does-not-exist"));
}

#[test]
#[ignore = "needs the real data directory"]
fn lists_157_documents_from_the_real_data_directory() {
    let output = list_documents(&[REAL_DATA_DIR]);

    assert_eq!(output.status.code(), Some(0));
    let rows = stdout_with_slashes(&output).lines().count() - 1;
    assert_eq!(rows, 157);
}

#[test]
#[ignore = "needs the real data directory"]
fn real_text_and_dialog_documents_have_known_item_counts() {
    let output = list_documents(&[REAL_DATA_DIR]);

    let cells = |line: &str| -> Vec<String> {
        let cells: Vec<&str> = line.split_whitespace().collect();
        let path = Path::new(cells[cells.len() - 1]);
        let file = path.file_name().unwrap().to_string_lossy();
        vec![
            file.to_string(),
            cells[1].into(),
            cells[4].into(),
            cells[5].into(),
        ]
    };
    let rows: Vec<Vec<String>> = stdout_with_slashes(&output)
        .lines()
        .skip(1)
        .filter(|line| line.contains(" text ") || line.contains(" dialog "))
        .map(cells)
        .collect();
    // file, type, sections, items
    let expected = [
        ["isaenko-1954-dialog.ff", "dialog", "1", "16"],
        ["isaenko-1954-text.ff", "text", "1", "0"],
        ["soravia-2002-dialog.ff", "dialog", "4", "52"],
        ["soravia-2002-text.ff", "text", "3", "46"],
        ["colloquial-2010-dialog.ff", "dialog", "5", "27"],
        ["colloquial-2010-text.ff", "text", "1", "0"],
    ];
    assert_eq!(rows, expected);
}
