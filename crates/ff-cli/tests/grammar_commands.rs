//! `ff list grammar` and `ff describe grammar` on a grammar definition file.

mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::process::{Command, Output};

const GERMAN: &str = "\
type: grammar
language: deu
categories:
  - tag: g
    name: Gender
    description: Grammatical gender of a noun.
    tests:
      - \"Check the article: *der*, *die*, *das*\"
    values:
      - { tag: m, name: masculine, tests: [ \"Takes *der*\" ] }
      - tag: f
        name: feminine
        description: Takes *die*.
        tests: [ \"Takes *die*\", \"Plural is *die*\" ]
  - tag: irr
    name: Irregular
    tests: [ \"Forms are not regular\" ]
    values: [ { tag: irr_v, name: irregular } ]
classes:
  - tag: N
    name: Noun
    kind: word
    description: A word that names things.
    tests: [ \"Names a thing\", \"Takes an `article`\" ]
    categories: [g, irr]
  - tag: NP
    name: Noun phrase
    kind: phrase
    tests: [ \"Head is a noun\" ]
    categories: [irr, g]
";

const LIST_GERMAN: &str = "\
TAG  NAME         KIND    CATEGORIES
N    Noun         word    g irr
NP   Noun phrase  phrase  irr g

TAG  NAME       VALUES
g    Gender     m f
irr  Irregular  irr_v
";

const DESCRIBE_GERMAN: &str = "\
## Category g — Gender
Grammatical gender of a noun.

Tests:
- Check the article: *der*, *die*, *das*

### Value m — masculine
Tests:
- Takes *der*

### Value f — feminine
Takes *die*.

Tests:
- Takes *die*
- Plural is *die*

## Category irr — Irregular
Tests:
- Forms are not regular

### Value irr_v — irregular
Tests: none

## Class N — Noun (word)
Categories: g irr

A word that names things.

Tests:
- Names a thing
- Takes an `article`

## Class NP — Noun phrase (phrase)
Categories: irr g
Tests:
- Head is a noun
";

/// Runs `ff <args> --path <scratch>` on a directory holding `files`.
fn run(files: &[(&str, &str)], args: &[&str]) -> Output {
    let dir = TempDir::new("grammar-cmd");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    let home = TempDir::new("grammar-cmd-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .arg("--path")
        .arg(dir.path());
    isolate_environment(&mut command, home.path());
    command.output().expect("failed to run ff")
}

fn run_german(args: &[&str]) -> Output {
    run(&[("deu.ff", GERMAN)], args)
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn list_grammar_prints_the_classes_then_the_categories_without_tests_or_descriptions() {
    let output = run_german(&["list", "grammar", "-l", "deu"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output), LIST_GERMAN);
    assert!(!stdout_of(&output).contains("Takes"));
    assert!(!stdout_of(&output).contains("names things"));
}

#[test]
fn list_grammar_reads_a_crlf_file() {
    let output = run(
        &[("deu.ff", &GERMAN.replace('\n', "\r\n"))],
        &["list", "grammar", "--language", "deu"],
    );

    assert_eq!(stdout_of(&output), LIST_GERMAN);
}

#[test]
fn describe_grammar_prints_everything_as_markdown_in_file_order() {
    let output = run_german(&["describe", "grammar", "-l", "deu"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output), DESCRIBE_GERMAN);
}

#[test]
fn describe_grammar_with_a_category_tag_prints_the_category_and_its_values() {
    let output = run_german(&["describe", "grammar", "-l", "deu", "irr"]);

    assert_eq!(
        stdout_of(&output),
        "\
## Category irr — Irregular
Tests:
- Forms are not regular

### Value irr_v — irregular
Tests: none
"
    );
}

#[test]
fn describe_grammar_with_a_class_tag_prints_that_class() {
    let output = run_german(&["describe", "grammar", "-l", "deu", "NP"]);

    assert_eq!(
        stdout_of(&output),
        "\
## Class NP — Noun phrase (phrase)
Categories: irr g
Tests:
- Head is a noun
"
    );
}

#[test]
fn describe_grammar_with_a_value_tag_prints_only_that_value() {
    let output = run_german(&["describe", "grammar", "-l", "deu", "f"]);

    assert_eq!(
        stdout_of(&output),
        "\
### Value f — feminine
Takes *die*.

Tests:
- Takes *die*
- Plural is *die*
"
    );
}

#[test]
fn describe_grammar_tags_come_out_in_file_order_without_duplicates() {
    let output = run_german(&["describe", "grammar", "-l", "deu", "NP", "m", "N", "m"]);

    let text = stdout_of(&output);
    let headings: Vec<&str> = text.lines().filter(|line| line.starts_with('#')).collect();
    assert_eq!(
        headings,
        [
            "### Value m — masculine",
            "## Class N — Noun (word)",
            "## Class NP — Noun phrase (phrase)"
        ]
    );
}

#[test]
fn an_unknown_tag_is_a_usage_error_naming_the_tag() {
    let output = run_german(&["describe", "grammar", "-l", "deu", "m", "X"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
    assert!(
        stderr_of(&output).contains("\"X\""),
        "{}",
        stderr_of(&output)
    );
}

#[test]
fn tags_are_case_sensitive() {
    let output = run_german(&["describe", "grammar", "-l", "deu", "n"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
}

#[test]
fn a_language_without_a_grammar_file_is_silent_and_exit_0() {
    for args in [
        ["list", "grammar", "-l", "fra"],
        ["describe", "grammar", "-l", "fra"],
    ] {
        let output = run_german(&args);

        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(stdout_of(&output), "", "{args:?}");
        assert_eq!(
            stderr_of(&output),
            "0 errors, 1 warning; run ff check\n",
            "{args:?}"
        );
    }
}

#[test]
fn a_tag_of_a_language_without_a_grammar_file_is_a_usage_error() {
    let output = run_german(&["describe", "grammar", "-l", "fra", "N"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
    assert!(
        stderr_of(&output).contains("\"N\""),
        "{}",
        stderr_of(&output)
    );
}

#[test]
fn the_language_is_required() {
    for args in [["list", "grammar"], ["describe", "grammar"]] {
        let output = run_german(&args);

        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(stdout_of(&output), "");
        assert!(
            stderr_of(&output).contains("--language"),
            "{}",
            stderr_of(&output)
        );
    }
}
