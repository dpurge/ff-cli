//! Whole-line `//` comments in vocabulary and model bodies; text and dialog bodies are unchanged.

mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::process::{Command, Output};

const HEADER: &str = "document: demo\ntype: vocabulary\ndata:\n  language: heb\n  script: hebr\ntranslation:\n  language: eng\n  script: latn\n";

const BODY: &str = "\
=== a01 ===
// between the fence and the first entry {
אוֹמֵר = says
  // indented comment [
//=== a02 ===
מֵבִין = understands // trailing
=== a02 ===
// comment between sections
מִצְטַעֵר = is sorry
see http://x.y = a
";

/// Writes `content` as the only document of a scratch data directory and runs `ff <args> --path`.
fn run_on(content: &str, args: &[&str]) -> Output {
    let dir = TempDir::new("comments");
    fs::write(dir.path().join("demo.ff"), content).unwrap();
    let home = TempDir::new("comments-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .arg("--path")
        .arg(dir.path());
    isolate_environment(&mut command, home.path());
    command.output().expect("failed to run ff")
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// The diagnostics of `ff check` that point into the document, as `:line: message`. The scratch
/// directory is a directory, so only its file diagnostics contain `demo.ff`.
fn check_lines(content: &str) -> Vec<String> {
    let output = run_on(content, &["check"]);
    stdout_of(&output)
        .lines()
        .filter_map(|line| line.split_once("demo.ff"))
        .map(|(_, rest)| rest.to_string())
        .collect()
}

#[test]
fn comments_are_not_listed_and_do_not_start_sections() {
    let output = run_on(&format!("{HEADER}\n{BODY}"), &["list", "vocabulary"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        "\
demo  a01  אוֹמֵר = says
demo  a01  מֵבִין = understands // trailing
demo  a02  מִצְטַעֵר = is sorry
demo  a02  see http://x.y = a
"
    );
    assert_eq!(stderr_of(&output), "");
}

#[test]
fn crlf_files_with_a_bom_skip_comments_too() {
    let content = format!("\u{feff}{HEADER}\n{BODY}").replace('\n', "\r\n");
    let output = run_on(&content, &["list", "vocabulary"]);

    assert_eq!(stdout_of(&output).lines().count(), 4);
    assert!(!stdout_of(&output).contains("comment"));
}

#[test]
fn comments_are_not_validated_and_later_diagnostics_keep_real_line_numbers() {
    let content = format!(
        "{HEADER}\n=== a01 ===\n// {{ [ unbalanced\n  // = x\nbroken {{ = x\nnoseparator\n"
    );

    // Header is 8 lines, the blank line is 9, the fence 10, the comments 11 and 12.
    assert_eq!(
        check_lines(&content),
        [
            ":13: error[unbalanced-bracket]: unbalanced {} in \"broken { = x\"",
            ":13: warning[vocab-no-translation]: \"broken { = x\" has no \" = translation\"",
            ":14: warning[vocab-no-translation]: \"noseparator\" has no \" = translation\"",
        ]
    );
}

#[test]
fn comments_are_absent_from_the_csv_export() {
    let output = run_on(
        &format!("{HEADER}\n{BODY}"),
        &["export", "vocabulary", "demo", "-t", "eng"],
    );

    let csv = stdout_of(&output);
    assert!(csv.contains("אוֹמֵר\t\t\tsays"));
    assert!(!csv.contains("comment"));
    assert!(
        !csv.contains("a02 ===\nמֵבִין"),
        "commented fence must not start a section"
    );
}

#[test]
fn model_bodies_skip_comments() {
    let content = "document: m\ntype: model\ndata:\n  language: cmn\n  script: hans\ntranslation:\n  language: eng\n  script: latn\n\n=== m01 ===\n// {\n你好 = hello\nbad\n";

    assert_eq!(
        check_lines(content),
        [":13: warning[vocab-no-translation]: model line \"bad\" has no \" = translation\"",]
    );
}

/// The ITEMS column of the only row `ff list documents` prints for `content`.
fn items_of_only_document(content: &str) -> String {
    let output = run_on(content, &["list", "documents"]);
    let text = stdout_of(&output);
    let row = text
        .lines()
        .nth(1)
        .unwrap_or_else(|| panic!("no row in {text:?}"));
    row.split_whitespace().nth(5).unwrap().to_string()
}

fn header_of(doc_type: &str) -> String {
    format!("document: d\ntype: {doc_type}\ndata:\n  language: cmn\n  script: hans\n\n")
}

#[test]
fn text_bodies_keep_lines_starting_with_double_slash() {
    let content = format!("{}=== t01 ===\n// kept\n你好\n", header_of("text"));

    assert_eq!(items_of_only_document(&content), "2");
}

#[test]
fn dialog_bodies_keep_lines_starting_with_double_slash() {
    let content = format!("{}=== d01 ===\n// kept\n@A:\n  你好\n", header_of("dialog"));

    assert_eq!(items_of_only_document(&content), "2");
}
